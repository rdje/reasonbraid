//! Original Node-created endpoints only; Node never receives descriptor rights.
use super::*;
use rustix::io::{fcntl_getfd, FdFlags};

pub(super) struct GuestSourceBridge {
    publisher: Option<UnixStream>,
    producer: UnixStream,
}

impl GuestSourceBridge {
    pub(super) fn create() -> io::Result<Self> {
        let (publisher, producer) = UnixStream::pair()?;
        publisher.set_nonblocking(true)?;
        producer.set_nonblocking(true)?;
        let bridge = Self {
            publisher: Some(publisher),
            producer,
        };
        bridge.check()?;
        Ok(bridge)
    }

    pub(super) fn check(&self) -> io::Result<()> {
        // Check held descriptor flags, not peer addresses as a liveness proxy:
        // a shutdown/closed peer does not invalidate our retained endpoint.
        for stream in std::iter::once(&self.producer).chain(self.publisher.as_ref()) {
            if !fcntl_getfd(stream)?.contains(FdFlags::CLOEXEC) {
                return Err(refused());
            }
        }
        Ok(())
    }

    pub(super) fn take_publisher(&mut self) -> io::Result<UnixStream> {
        self.check()?;
        self.publisher.take().ok_or_else(refused)
    }
}
