//! Shared references retain the original controller; raw reads use isolation.
use super::*;

/// This exact data preface establishes causal ordering, not a timestamp or grant.
pub(super) fn receive_guest_clock(stream: &impl ControlIo, deadline: Instant) -> io::Result<()> {
    const STARTED: &[u8] = b"RB-GUEST-CLOCK-1\n";
    let mut bytes = [0; STARTED.len()];
    stream.read_startup(&mut bytes, deadline)?;
    if bytes.as_slice() != STARTED {
        return Err(refused());
    }
    Ok(())
}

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
    use std::io::Write;

    #[test]
    fn guest_clock_preface_keeps_exact_data_next_frame_and_original_cut() {
        // Native local streams qualify framing only, not original Node origin.
        const STARTED: &[u8] = b"RB-GUEST-CLOCK-1\n";
        let (reader, mut peer) = UnixStream::pair().unwrap();
        let reader = ControlChannel::legacy(reader);
        peer.write_all(STARTED).unwrap();
        peer.write_all(b"next").unwrap();
        receive_guest_clock(&reader, Instant::now() + Duration::from_secs(1)).unwrap();
        reader.set_nonblocking(true).unwrap();
        let mut next = [0; 4];
        read_piece(&reader, &mut next, Instant::now() + Duration::from_secs(1)).unwrap();
        assert_eq!(&next, b"next");

        let (reader, mut peer) = UnixStream::pair().unwrap();
        let reader = ControlChannel::legacy(reader);
        peer.write_all(b"XX-GUEST-CLOCK-1\n").unwrap();
        assert_eq!(
            receive_guest_clock(&reader, Instant::now() + Duration::from_secs(1))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );

        let (reader, mut peer) = UnixStream::pair().unwrap();
        let reader = ControlChannel::legacy(reader);
        peer.write_all(STARTED).unwrap();
        assert_eq!(
            receive_guest_clock(&reader, Instant::now())
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
        reader.set_nonblocking(true).unwrap();
        let mut untouched = [0; 1];
        read_piece(
            &reader,
            &mut untouched,
            Instant::now() + Duration::from_secs(1),
        )
        .unwrap();
        assert_eq!(&untouched, b"R");

        let (reader, mut peer) = UnixStream::pair().unwrap();
        let reader = ControlChannel::legacy(reader);
        peer.write_all(b"RB").unwrap();
        let started = Instant::now();
        assert!(receive_guest_clock(&reader, started + Duration::from_millis(30)).is_err());
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn guest_broker_shared_stream_shutdown_keeps_original_endpoint_held() {
        let (original, peer) = UnixStream::pair().unwrap();
        let original_pin = rustix::fs::fstat(&original).unwrap();
        let peer_pin = rustix::fs::fstat(&peer).unwrap();
        original.set_nonblocking(true).unwrap();
        let channel = ControlChannel::legacy(original.try_clone().unwrap());
        let started = Instant::now();
        std::thread::scope(|scope| {
            let reader =
                scope.spawn(|| read_piece(&channel, &mut [0; 1], started + Duration::from_secs(5)));
            std::thread::sleep(Duration::from_millis(10));
            channel.shutdown(std::net::Shutdown::Both).unwrap();
            assert_eq!(
                reader.join().unwrap().unwrap_err().kind(),
                io::ErrorKind::InvalidData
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
