//! Original Node-created source socket and reply pipe endpoints only.
use super::*;
use rustix::io::{fcntl_getfd, FdFlags};
use std::io::{PipeReader, PipeWriter};
use std::sync::Mutex;

mod reply;
use reply::GuestReplyPipe;

// Original serial resource allocation is separate from execution and each
// source's fresh admission/controller transition; allocation grants no work.
mod pool;
mod serial_bootstrap;
pub(in crate::node::host_admission) use serial_bootstrap::SerialChannels;

pub(super) struct GuestSourcePublisher {
    input: UnixStream,
    reply: PipeReader,
}
impl GuestSourcePublisher {
    pub(super) fn into_stdio(self) -> (Stdio, Stdio) {
        (
            Stdio::from(OwnedFd::from(self.input)),
            Stdio::from(self.reply),
        )
    }
}

pub(in crate::node::host_admission) struct GuestSourceProducer {
    input: UnixStream,
    reply: PipeWriter,
}
/// Retained original input guard after its sole reply writer moves to stdio.
/// Keeping this guard cannot keep the private response pipe open.
pub(in crate::node::host_admission) struct GuestSourceInputGuard {
    input: UnixStream,
}
impl GuestSourceInputGuard {
    pub(in crate::node::host_admission) fn check(&self) -> io::Result<()> {
        if !fcntl_getfd(&self.input)?.contains(FdFlags::CLOEXEC) {
            return Err(refused());
        }
        Ok(())
    }
}
impl GuestSourceProducer {
    pub(in crate::node::host_admission) fn attach_source_stdio(
        self,
        command: &mut std::process::Command,
    ) -> io::Result<GuestSourceInputGuard> {
        self.check()?;
        let input = self.input.try_clone()?;
        if !fcntl_getfd(&input)?.contains(FdFlags::CLOEXEC) {
            return Err(refused());
        }
        // The retained command owns the sole writer until spawn transfers it
        // to the actual child. A parent copy would withhold EOF after exit0.
        command
            .stdout(Stdio::from(OwnedFd::from(input)))
            .stderr(Stdio::from(self.reply));
        Ok(GuestSourceInputGuard { input: self.input })
    }
    pub(in crate::node::host_admission) fn check(&self) -> io::Result<()> {
        if !fcntl_getfd(&self.input)?.contains(FdFlags::CLOEXEC) {
            return Err(refused());
        }
        reply::check_writer(&self.reply)
    }
    pub(in crate::node::host_admission) fn into_stdio(self) -> (Stdio, Stdio) {
        (
            Stdio::from(OwnedFd::from(self.input)),
            Stdio::from(self.reply),
        )
    }
}

pub(super) struct GuestSourceBridge {
    publisher: Option<UnixStream>,
    producer: Mutex<Option<UnixStream>>,
    // Held with this exact original bridge before startup admission/spawn.
    // Fixed stdio transfer is deliberately separate from allocation.
    reply: GuestReplyPipe,
}

impl GuestSourceBridge {
    pub(super) fn create() -> io::Result<Self> {
        let (publisher, producer) = UnixStream::pair()?;
        publisher.set_nonblocking(true)?;
        producer.set_nonblocking(true)?;
        let reply = GuestReplyPipe::create()?;
        let bridge = Self {
            publisher: Some(publisher),
            producer: Mutex::new(Some(producer)),
            reply,
        };
        bridge.check()?;
        Ok(bridge)
    }

    pub(super) fn check(&self) -> io::Result<()> {
        // Check held descriptor flags, not peer addresses as a liveness proxy:
        // a shutdown/closed peer does not invalidate our retained endpoint.
        let producer = self.producer.lock().map_err(|_| refused())?;
        for stream in producer.as_ref().into_iter().chain(self.publisher.as_ref()) {
            if !fcntl_getfd(stream)?.contains(FdFlags::CLOEXEC) {
                return Err(refused());
            }
        }
        self.reply.check()
    }

    pub(super) fn take_producer(&self) -> io::Result<GuestSourceProducer> {
        let mut producer = self.producer.lock().map_err(|_| refused())?;
        let stream = producer.as_ref().ok_or_else(refused)?;
        if !fcntl_getfd(stream)?.contains(FdFlags::CLOEXEC) {
            return Err(refused());
        }
        let reply = self.reply.take_writer()?;
        Ok(GuestSourceProducer {
            input: producer.take().expect("original producer slot locked"),
            reply,
        })
    }

    pub(super) fn take_publisher(&mut self) -> io::Result<GuestSourcePublisher> {
        self.check()?;
        if self.publisher.is_none() {
            return Err(refused());
        }
        let reply = self.reply.take_reader()?;
        Ok(GuestSourcePublisher {
            input: self.publisher.take().expect("original publisher checked"),
            reply,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn mailbox_worker_terminal_custody_source_stdio_retires_parent_reply_writer() {
        let mut original = GuestSourceBridge::create().unwrap();
        let mut publisher = original.take_publisher().unwrap();
        let producer = original.take_producer().unwrap();
        let mut builder = Command::new("/bin/sh");
        builder
            .args(["-c", "printf reply >&2"])
            .env_clear()
            .stdin(Stdio::null());
        let retained = producer.attach_source_stdio(&mut builder).unwrap();
        let mut command = Some(builder);
        let mut child = None;
        spawn_command(&mut command, &mut child).unwrap();
        assert!(child.as_mut().unwrap().wait().unwrap().success());
        assert!(command.is_none());
        let mut body = [0; 5];
        publisher.reply.read_exact(&mut body).unwrap();
        assert_eq!(&body, b"reply");
        // Keep the reply pipe nonblocking while allowing the EOF observation
        // to finish under concurrent child startup and cleanup.
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            match publisher.reply.read(&mut [0; 1]) {
                Ok(received) => {
                    assert_eq!(received, 0, "unexpected data after the child's reply");
                    break;
                }
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => {
                    panic!("reply pipe did not reach EOF after the child exited: {error}")
                }
            }
        }
        retained.check().unwrap();
        original.check().unwrap();
    }

    #[test]
    fn guest_source_bridge_moves_original_producer_once_and_keeps_endpoint_checks_local() {
        let mut original = GuestSourceBridge::create().unwrap();
        let mut publisher = original.take_publisher().unwrap();
        let mut producer = original.take_producer().unwrap();
        assert!(original.take_publisher().is_err());
        assert!(original.take_producer().is_err());
        // Absence is only a consumed slot, not origin/cleanup/usage proof. The
        // actual moved owners remain usable and noninheritable until dropped.
        original.check().unwrap();
        for stream in [&publisher.input, &producer.input] {
            assert!(fcntl_getfd(stream).unwrap().contains(FdFlags::CLOEXEC));
        }
        publisher.input.write_all(b"original endpoint").unwrap();
        let mut received = [0; 17];
        producer.input.read_exact(&mut received).unwrap();
        assert_eq!(&received, b"original endpoint");
        producer.check().unwrap();
        producer.reply.write_all(b"reply").unwrap();
        let mut response = [0; 5];
        publisher.reply.read_exact(&mut response).unwrap();
        assert_eq!(&response, b"reply");
        drop(producer);
        assert_eq!(publisher.input.read(&mut [0; 1]).unwrap(), 0);
        assert_eq!(publisher.reply.read(&mut [0; 1]).unwrap(), 0);
    }
}
