//! Original fixed serial startup sender; allocation grants no spending authority.
use super::*;
use crate::node::host_admission::data_control::{with_cleanup, PipeEnd};
use pool::{SerialProducers, SerialPublishers, SerialSourcePool, MAX_SERIAL_SLOTS};
use rustix::fs::{fcntl_getfl, OFlags};
use rustix::net::{sendmsg, SendAncillaryBuffer, SendAncillaryMessage, SendFlags};
use std::io::IoSlice;
use std::mem::MaybeUninit;
use std::net::Shutdown;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const PREFIX: &[u8] = b"RB-SERIAL-PIPES-1\n";
const MAX_RIGHTS: usize = 2 + 2 * MAX_SERIAL_SLOTS;

/// Original allocation before a fixed broker builder exists. The later worker
/// must retain its actual root/child and enforce all admission/sequence state.
pub(in crate::node::host_admission) struct SerialChannels {
    reader: PipeEnd<PipeReader>,
    writer: Mutex<Option<PipeEnd<PipeWriter>>>,
    producers: SerialProducers,
    bootstrap: SerialBootstrap,
    open: AtomicBool,
}

struct SerialBootstrap {
    channel: UnixStream,
    child: Option<UnixStream>,
    input: Option<PipeEnd<PipeReader>>,
    output: Option<PipeEnd<PipeWriter>>,
    publishers: Mutex<Option<SerialPublishers>>,
    capacity: usize,
    attempted: bool,
    write_stop_attempted: AtomicBool,
    published: bool,
}

fn remaining(cut: Instant) -> io::Result<Duration> {
    cut.checked_duration_since(Instant::now())
        .filter(|left| !left.is_zero() && *left <= Duration::from_secs(5))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "original serial startup cut required",
            )
        })
}

impl SerialChannels {
    /// Inspect the actual untouched creator allocation before any stdio handoff.
    /// This is resource custody only, never receiver adoption or call admission.
    pub(in crate::node::host_admission) fn check_preparation(&self) -> io::Result<()> {
        self.check_preparation_resources()?;
        let child = self.bootstrap.child.as_ref().ok_or_else(refused)?;
        if !fcntl_getfd(child)?.contains(FdFlags::CLOEXEC) {
            return Err(refused());
        }
        Ok(())
    }

    /// Still-held unpublished resources only. A separate actual builder owner
    /// must retain any moved stdin; absence of the creator copy proves no handoff.
    pub(in crate::node::host_admission) fn check_preparation_resources(&self) -> io::Result<()> {
        self.check_open()?;
        if self.bootstrap.attempted || self.bootstrap.published {
            return Err(refused());
        }
        self.reader.check()?;
        self.writer
            .lock()
            .map_err(|_| refused())?
            .as_ref()
            .ok_or_else(refused)?
            .check()?;
        self.bootstrap.input.as_ref().ok_or_else(refused)?.check()?;
        self.bootstrap
            .output
            .as_ref()
            .ok_or_else(refused)?
            .check()?;
        self.bootstrap
            .publishers
            .lock()
            .map_err(|_| refused())?
            .as_ref()
            .ok_or_else(refused)?
            .check()?;
        if !fcntl_getfd(&self.bootstrap.channel)?.contains(FdFlags::CLOEXEC) {
            return Err(refused());
        }
        if !fcntl_getfl(&self.bootstrap.channel)?.contains(OFlags::NONBLOCK) {
            return Err(refused());
        }
        self.producers.check()
    }

    /// Still-held resources after actual local publication. This predicate
    /// proves no receiver adoption, exact clock, source origin or permission.
    pub(in crate::node::host_admission) fn check_published_resources(&self) -> io::Result<()> {
        self.check_live()?;
        if !self.bootstrap.attempted
            || self.bootstrap.child.is_some()
            || self.bootstrap.input.is_some()
            || self.bootstrap.output.is_some()
        {
            return Err(refused());
        }
        self.reader.check()?;
        self.writer
            .lock()
            .map_err(|_| refused())?
            .as_ref()
            .ok_or_else(refused)?
            .check()?;
        if let Some(publishers) = self
            .bootstrap
            .publishers
            .lock()
            .map_err(|_| refused())?
            .as_ref()
        {
            publishers.check()?;
        }
        if !fcntl_getfd(&self.bootstrap.channel)?.contains(FdFlags::CLOEXEC)
            || !fcntl_getfl(&self.bootstrap.channel)?.contains(OFlags::NONBLOCK)
        {
            return Err(refused());
        }
        self.producers.check()
    }

    #[cfg(test)]
    pub(in crate::node::host_admission) fn inject_bad_mailbox_clock_for_test(&self) {
        let wrong = b"RB-MAILBOX-CLOCK-2\n";
        let output = &self.bootstrap.output.as_ref().unwrap().fd;
        assert_eq!(rustix::io::write(output, wrong).unwrap(), wrong.len());
    }

    #[cfg(test)]
    pub(in crate::node::host_admission) fn assert_control_read_retired_publishers_for_test(&self) {
        assert!(self.bootstrap.published);
        assert!(self.bootstrap.child.is_none());
        assert!(self.bootstrap.input.is_none() && self.bootstrap.output.is_none());
        assert!(self.bootstrap.publishers.lock().unwrap().is_none());
        self.check_published_resources().unwrap();
    }

    #[cfg(test)]
    pub(in crate::node::host_admission) fn assert_stdin_peer_for_test(&self, held: bool) {
        use std::io::Read;
        let mut peer = &self.bootstrap.channel;
        if held {
            assert_eq!(
                peer.read(&mut [0]).unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            return;
        }

        // Builder cleanup can finish before the last native socket close is observable.
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            assert!(
                Instant::now() < deadline,
                "original stdin peer did not reach EOF after cleanup within one second"
            );
            match peer.read(&mut [0]) {
                Ok(received) => {
                    assert_eq!(received, 0, "unexpected data after original stdin cleanup");
                    return;
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => {
                    panic!("original stdin peer did not reach EOF after cleanup: {error}")
                }
            }
        }
    }

    #[cfg(test)]
    pub(in crate::node::host_admission) fn set_preparation_inheritable_for_test(
        &self,
        inheritable: bool,
    ) {
        let fd = &self.reader.fd;
        let flags = fcntl_getfd(fd).unwrap();
        rustix::io::fcntl_setfd(
            fd,
            if inheritable {
                flags & !FdFlags::CLOEXEC
            } else {
                flags | FdFlags::CLOEXEC
            },
        )
        .unwrap();
    }

    pub(in crate::node::host_admission) fn create(
        original_maximum: Option<u64>,
    ) -> io::Result<Self> {
        if !cfg!(any(target_os = "macos", target_os = "linux")) {
            return Err(io::Error::from(io::ErrorKind::Unsupported));
        }
        let (publishers, producers) = SerialSourcePool::create(original_maximum)?.into_parts();
        let capacity = publishers.capacity();
        let (child_read, node_write) = std::io::pipe()?;
        let (node_read, child_write) = std::io::pipe()?;
        let (channel, child) = UnixStream::pair()?;
        for socket in [&channel, &child] {
            if !fcntl_getfd(socket)?.contains(FdFlags::CLOEXEC) {
                return Err(refused());
            }
        }
        channel.set_nonblocking(true)?;
        #[cfg(target_os = "macos")]
        rustix::net::sockopt::set_socket_nosigpipe(&channel, true)?;
        Ok(Self {
            reader: PipeEnd::new(node_read, OFlags::RDONLY)?,
            writer: Mutex::new(Some(PipeEnd::new(node_write, OFlags::WRONLY)?)),
            producers,
            bootstrap: SerialBootstrap {
                channel,
                child: Some(child),
                input: Some(PipeEnd::new(child_read, OFlags::RDONLY)?),
                output: Some(PipeEnd::new(child_write, OFlags::WRONLY)?),
                publishers: Mutex::new(Some(publishers)),
                capacity,
                attempted: false,
                write_stop_attempted: AtomicBool::new(false),
                published: false,
            },
            open: AtomicBool::new(true),
        })
    }

    pub(in crate::node::host_admission) fn has_stdin(&self) -> bool {
        self.bootstrap.child.is_some()
    }

    /// Original pool metadata only; even a fully held pool grants no next call.
    pub(in crate::node::host_admission) fn check_sources(&self) -> io::Result<()> {
        self.producers.check()
    }

    pub(in crate::node::host_admission) fn capacity(&self) -> usize {
        self.producers.capacity()
    }

    #[cfg(test)]
    pub(in crate::node::host_admission) fn claim_physical_source_for_test(
        &self,
        sequence: u64,
    ) -> io::Result<GuestSourceProducer> {
        // Physical pool fixture only, without pretending bootstrap was published.
        self.producers.take_producer(sequence)
    }

    #[cfg(test)]
    pub(in crate::node::host_admission) fn attach_first_publisher_for_test(
        &self,
        command: &mut std::process::Command,
    ) -> io::Result<()> {
        use std::os::fd::OwnedFd;
        let publishers = self.bootstrap.publishers.lock().map_err(|_| refused())?;
        let publisher = &publishers.as_ref().ok_or_else(refused)?.borrowed_slots()[0];
        command.stdin(std::process::Stdio::from(OwnedFd::from(
            publisher.input.try_clone()?,
        )));
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::node::host_admission) fn assert_source_pair_for_test(
        &self,
        sequence: u64,
        producer: &GuestSourceProducer,
    ) {
        use std::io::{Read, Write};
        let publishers = self.bootstrap.publishers.lock().unwrap();
        let publisher = &publishers.as_ref().unwrap().borrowed_slots()[sequence as usize - 1];
        let request = [b's', b'r', b'c', sequence as u8];
        let response = [b'r', b'e', b'p', sequence as u8];
        let mut input = &publisher.input;
        let mut received = &producer.input;
        input.write_all(&request).unwrap();
        let mut actual = [0; 4];
        received.read_exact(&mut actual).unwrap();
        assert_eq!(actual, request);
        let mut output = &producer.reply;
        let mut reply = &publisher.reply;
        output.write_all(&response).unwrap();
        reply.read_exact(&mut actual).unwrap();
        assert_eq!(actual, response);
    }

    pub(in crate::node::host_admission) fn take_producer(
        &self,
        sequence: u64,
    ) -> io::Result<GuestSourceProducer> {
        self.check_live()?;
        self.producers.take_producer(sequence)
    }

    pub(in crate::node::host_admission) fn take_stdin(&mut self) -> io::Result<Stdio> {
        self.check_open()?;
        if self.bootstrap.attempted {
            return Err(refused());
        }
        self.bootstrap
            .child
            .take()
            .map(OwnedFd::from)
            .map(Stdio::from)
            .ok_or_else(refused)
    }

    pub(in crate::node::host_admission) fn publish(&mut self, cut: Instant) -> io::Result<()> {
        if std::mem::replace(&mut self.bootstrap.attempted, true) {
            return Err(refused()); // Never signal or replay an earlier attempt.
        }
        let result = self.check_open().and_then(|()| self.publish_once(cut));
        if let Err(primary) = result {
            return Err(with_cleanup(primary, self.bootstrap.stop_write().err()));
        }
        // Local publication is not receiver adoption. Keep original socket
        // publisher copies until actual child control bytes arrive; the fixed
        // main sends its clock only after importing the complete source pool.
        self.bootstrap.input.take();
        self.bootstrap.output.take();
        self.bootstrap.published = true;
        Ok(())
    }

    fn publish_once(&mut self, cut: Instant) -> io::Result<()> {
        remaining(cut)?;
        if self.bootstrap.child.is_some() {
            return Err(refused());
        }
        self.reader.check()?;
        self.writer
            .lock()
            .map_err(|_| refused())?
            .as_ref()
            .ok_or_else(refused)?
            .check()?;
        {
            let input = self.bootstrap.input.as_ref().ok_or_else(refused)?;
            let output = self.bootstrap.output.as_ref().ok_or_else(refused)?;
            let held_publishers = self.bootstrap.publishers.lock().map_err(|_| refused())?;
            let publishers = held_publishers.as_ref().ok_or_else(refused)?;
            input.check()?;
            output.check()?;
            publishers.check()?;
            let slots = publishers.borrowed_slots();
            if slots.len() != self.bootstrap.capacity
                || slots.is_empty()
                || slots.len() > MAX_SERIAL_SLOTS
            {
                return Err(refused());
            }
            let mut rights = vec![input.fd.as_fd(), output.fd.as_fd()];
            for slot in slots {
                rights.extend([slot.input.as_fd(), slot.reply.as_fd()]);
            }
            let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(MAX_RIGHTS))];
            let mut ancillary = SendAncillaryBuffer::new(&mut space);
            if !ancillary.push(SendAncillaryMessage::ScmRights(&rights)) {
                return Err(refused());
            }
            let mut frame = PREFIX.to_vec();
            frame.push(u8::try_from(self.bootstrap.capacity).map_err(|_| refused())?);
            let mut bytes = frame.as_slice();
            while !bytes.is_empty() {
                remaining(cut)?;
                input.check()?;
                output.check()?;
                publishers.check()?;
                #[cfg(target_os = "linux")]
                let flags = SendFlags::NOSIGNAL;
                #[cfg(not(target_os = "linux"))]
                let flags = SendFlags::empty();
                match sendmsg(
                    &self.bootstrap.channel,
                    &[IoSlice::new(bytes)],
                    &mut ancillary,
                    flags,
                ) {
                    Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                    Ok(count) => {
                        ancillary.clear(); // Actual rights on first successful byte only.
                        bytes = &bytes[count..];
                    }
                    Err(rustix::io::Errno::INTR) => continue,
                    Err(rustix::io::Errno::AGAIN) => {
                        std::thread::sleep(remaining(cut)?.min(Duration::from_millis(1)))
                    }
                    Err(error) => return Err(error.into()),
                }
            }
        }
        remaining(cut)?;
        self.bootstrap.stop_write()?;
        remaining(cut).map(|_| ())
    }
}

impl SerialBootstrap {
    fn stop_write(&self) -> io::Result<()> {
        if !self.write_stop_attempted.swap(true, Ordering::SeqCst) {
            self.channel.shutdown(Shutdown::Write)?;
        }
        Ok(())
    }
}

mod transport;

#[cfg(test)]
mod tests;
