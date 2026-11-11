//! Publish only original child pipe ends; never receive ancillary data in Node.
use super::*;
use rustix::net::{sendmsg, SendAncillaryBuffer, SendAncillaryMessage, SendFlags};
use std::io::IoSlice;
use std::mem::MaybeUninit;
use std::net::Shutdown;
use std::os::fd::BorrowedFd;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;

const PREFIX: &[u8] = b"RB-CONTROL-PIPES-1\n";

pub(super) struct Bootstrap {
    channel: Arc<UnixStream>,
    child: Option<UnixStream>,
    input: Option<PipeEnd<PipeReader>>,
    output: Option<PipeEnd<PipeWriter>>,
    attempted: bool,
    write_stop_attempted: Arc<AtomicBool>,
}

#[derive(Clone)]
pub(super) struct BootstrapStop {
    channel: Arc<UnixStream>,
    attempted: Arc<AtomicBool>,
}
impl BootstrapStop {
    pub(super) fn stop_write(&self) -> io::Result<()> {
        if !self.attempted.swap(true, Ordering::SeqCst) {
            self.channel.shutdown(Shutdown::Write)?;
        }
        Ok(())
    }
}
impl Bootstrap {
    pub(super) fn new(input: PipeEnd<PipeReader>, output: PipeEnd<PipeWriter>) -> io::Result<Self> {
        let (channel, child) = UnixStream::pair()?;
        for stream in [&channel, &child] {
            if !fcntl_getfd(stream)?.contains(FdFlags::CLOEXEC) {
                return Err(refused("private bootstrap endpoint required"));
            }
        }
        channel.set_nonblocking(true)?;
        #[cfg(target_os = "macos")]
        rustix::net::sockopt::set_socket_nosigpipe(&channel, true)?;
        Ok(Self {
            channel: Arc::new(channel),
            child: Some(child),
            input: Some(input),
            output: Some(output),
            attempted: false,
            write_stop_attempted: Arc::new(AtomicBool::new(false)),
        })
    }

    pub(super) fn take_stdin(&mut self) -> io::Result<Stdio> {
        if self.attempted {
            return Err(refused("bootstrap publication already attempted"));
        }
        self.child
            .take()
            .map(OwnedFd::from)
            .map(Stdio::from)
            .ok_or_else(|| refused("bootstrap stdin already transferred"))
    }

    pub(super) fn has_stdin(&self) -> bool {
        self.child.is_some() && !self.attempted
    }

    pub(super) fn publish(&mut self, cut: Instant) -> io::Result<()> {
        self.claim(cut)?;
        let input = self
            .input
            .as_ref()
            .ok_or_else(|| refused("original bootstrap input missing"))?;
        let output = self
            .output
            .as_ref()
            .ok_or_else(|| refused("original bootstrap output missing"))?;
        input.check()?;
        output.check()?;
        self.send_roles(PREFIX, &[input.fd.as_fd(), output.fd.as_fd()], cut)
    }

    pub(super) fn publish_mailbox_source(
        &mut self,
        header: &PipeReader,
        cut: Instant,
    ) -> io::Result<()> {
        self.claim(cut)?;
        let input = self
            .input
            .as_ref()
            .ok_or_else(|| refused("original source input missing"))?;
        let output = self
            .output
            .as_ref()
            .ok_or_else(|| refused("original source output missing"))?;
        input.check()?;
        output.check()?;
        let pin = fstat(header)?;
        if FileType::from_raw_mode(pin.st_mode) != FileType::Fifo
            || pin.st_uid != rustix::process::geteuid().as_raw()
            || fcntl_getfl(header)? & OFlags::ACCMODE != OFlags::RDONLY
            || !fcntl_getfd(header)?.contains(FdFlags::CLOEXEC)
        {
            return Err(refused("actual private source header reader required"));
        }
        self.send_roles(
            b"RB-MAILBOX-SOURCE-PIPES-1\n",
            &[input.fd.as_fd(), output.fd.as_fd(), header.as_fd()],
            cut,
        )
    }

    fn claim(&mut self, cut: Instant) -> io::Result<()> {
        let prior = std::mem::replace(&mut self.attempted, true);
        if prior || self.child.is_some() || remaining(cut)? > MAX_WAIT {
            return Err(refused("one original bounded pipe bootstrap required"));
        }
        Ok(())
    }

    fn send_roles<const N: usize>(
        &self,
        prefix: &'static [u8],
        rights: &[BorrowedFd<'_>; N],
        cut: Instant,
    ) -> io::Result<()> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(3))];
        let mut ancillary = SendAncillaryBuffer::new(&mut space);
        if !ancillary.push(SendAncillaryMessage::ScmRights(rights)) {
            return Err(refused("complete original bootstrap rights required"));
        }
        let mut bytes = prefix;
        while !bytes.is_empty() {
            remaining(cut)?;
            #[cfg(target_os = "linux")]
            let flags = SendFlags::NOSIGNAL;
            #[cfg(not(target_os = "linux"))]
            let flags = SendFlags::empty();
            match sendmsg(
                self.channel.as_ref(),
                &[IoSlice::new(bytes)],
                &mut ancillary,
                flags,
            ) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(count) => {
                    ancillary.clear(); // Rights accompany only first successful byte.
                    bytes = &bytes[count..];
                }
                Err(rustix::io::Errno::INTR) => continue,
                Err(rustix::io::Errno::AGAIN) => wait_piece(cut)?,
                Err(error) => return Err(error.into()),
            }
        }
        remaining(cut)?;
        self.stop_write()?; // Required peer EOF for the exact Python adoption.
        remaining(cut).map(|_| ())
    }

    pub(super) fn release_published_ends(&mut self) {
        self.input.take();
        self.output.take();
        // Keep the original socket physically held. Python's startup shape
        // and explicit write retirement require that original peer to exist;
        // Node never receives on it, and its write direction is already ended.
    }

    pub(super) fn stop_write(&self) -> io::Result<()> {
        self.stop_handle().stop_write()
    }
    pub(super) fn stop_handle(&self) -> BootstrapStop {
        BootstrapStop {
            channel: self.channel.clone(),
            attempted: self.write_stop_attempted.clone(),
        }
    }
}
