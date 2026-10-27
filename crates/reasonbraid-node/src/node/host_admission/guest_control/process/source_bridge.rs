//! Original Node-created endpoints only; Node never receives descriptor rights.
use super::*;
use rustix::io::{fcntl_getfd, FdFlags};
use std::sync::Mutex;

mod reply;
use reply::GuestReplyPipe;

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

    pub(super) fn take_producer(&self) -> io::Result<UnixStream> {
        let mut producer = self.producer.lock().map_err(|_| refused())?;
        let stream = producer.as_ref().ok_or_else(refused)?;
        if !fcntl_getfd(stream)?.contains(FdFlags::CLOEXEC) {
            return Err(refused());
        }
        producer.take().ok_or_else(refused)
    }

    pub(super) fn take_publisher(&mut self) -> io::Result<UnixStream> {
        self.check()?;
        self.publisher.take().ok_or_else(refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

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
        for stream in [&publisher, &producer] {
            assert!(fcntl_getfd(stream).unwrap().contains(FdFlags::CLOEXEC));
        }
        publisher.write_all(b"original endpoint").unwrap();
        let mut received = [0; 17];
        producer.read_exact(&mut received).unwrap();
        assert_eq!(&received, b"original endpoint");
        drop(publisher);
        assert_eq!(producer.read(&mut [0; 1]).unwrap(), 0);
    }
}
