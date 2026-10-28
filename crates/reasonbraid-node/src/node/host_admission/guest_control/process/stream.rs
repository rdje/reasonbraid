//! Shared references use the original endpoint; no duplicate descriptor exists.
use super::*;

pub(super) fn read_piece(
    stream: &impl ControlIo,
    bytes: &mut [u8],
    deadline: Instant,
) -> io::Result<()> {
    stream.read_shared(bytes, deadline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_broker_shared_stream_shutdown_keeps_original_endpoint_held() {
        let (original, peer) = UnixStream::pair().unwrap();
        let original_pin = rustix::fs::fstat(&original).unwrap();
        let peer_pin = rustix::fs::fstat(&peer).unwrap();
        original.set_nonblocking(true).unwrap();
        let started = Instant::now();
        std::thread::scope(|scope| {
            let reader = scope
                .spawn(|| read_piece(&original, &mut [0; 1], started + Duration::from_secs(5)));
            std::thread::sleep(Duration::from_millis(10));
            original.shutdown(std::net::Shutdown::Both).unwrap();
            assert_eq!(
                reader.join().unwrap().unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        });
        assert!(started.elapsed() < Duration::from_secs(1));
        // Address association can disappear on shutdown while the exact
        // descriptor remains held. Inspect the descriptor itself instead.
        let original_held = rustix::fs::fstat(&original).unwrap();
        let peer_held = rustix::fs::fstat(&peer).unwrap();
        assert_eq!(
            (original_held.st_dev, original_held.st_ino),
            (original_pin.st_dev, original_pin.st_ino)
        );
        assert_eq!(
            (peer_held.st_dev, peer_held.st_ino),
            (peer_pin.st_dev, peer_pin.st_ino)
        );
    }
}
