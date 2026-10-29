use super::*;
use serde_json::{json, Value};
use std::io::{Read, Write};

// Stream/framing controls only. Actual task pipes/source custody are exercised
// by the original Node/native test; this is not raw compatibility qualification.
struct TestStream(UnixStream);
impl TestStream {
    fn shutdown(&self, how: std::net::Shutdown) -> io::Result<()> {
        self.0.shutdown(how)
    }
}
impl ControlIo for TestStream {
    fn set_nonblocking(&self, value: bool) -> io::Result<()> {
        self.0.set_nonblocking(value)
    }
    fn read_shared(&self, mut bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        self.0.set_nonblocking(true)?;
        while !bytes.is_empty() {
            if Instant::now() >= cut {
                return Err(io::ErrorKind::TimedOut.into());
            }
            match (&self.0).read(bytes) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(count) => bytes = &mut bytes[count..],
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(1))
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => (),
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
    fn read_startup(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        self.read_shared(bytes, cut)
    }
    fn write_startup(&self, _bytes: &[u8], _cut: Instant) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn write_shared(&self, _bytes: &[u8], _cut: Instant) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

fn stream() -> (TestStream, UnixStream) {
    let (reader, peer) = UnixStream::pair().unwrap();
    (TestStream(reader), peer)
}

#[test]
fn bounded_stream_assembles_empty_split_utf8_and_maximum_before_lifecycle() {
    for data in [
        Vec::new(),
        ("a".repeat(1499) + "雪\0").into_bytes(),
        vec![b'x'; 32768],
    ] {
        let frames = GuestTaskAnswer::from_bytes(&data)
            .unwrap()
            .frames("original", 7)
            .unwrap();
        let (reader, mut peer) = stream();
        let cut = Instant::now() + Duration::from_secs(2);
        std::thread::scope(|threads| {
            let writer = threads.spawn(|| -> io::Result<()> {
                for frame in &frames[1..] {
                    peer.write_all(frame)?;
                }
                peer.write_all(b"next")
            });
            let answer = read_answer(&reader, "original", 7, cut, &frames[0][4..]);
            let mut next = [0; 4];
            let next_read = if answer.is_ok() {
                reader.read_shared(&mut next, cut)
            } else {
                Ok(())
            };
            // Unblock this exact writer on every read failure before scoped join.
            let shutdown = reader.shutdown(std::net::Shutdown::Both);
            let written = writer.join().unwrap();
            shutdown.unwrap();
            let answer = answer.unwrap();
            written.unwrap();
            next_read.unwrap();
            assert_eq!(answer.bytes(), data);
            assert_eq!(&next, b"next");
        });
    }
}

#[test]
fn truncated_changed_source_total_family_and_invalid_utf8_never_return_answer() {
    let original = GuestTaskAnswer::from_bytes(&vec![b'x'; 1501])
        .unwrap()
        .frames("original", 7)
        .unwrap();
    for case in ["truncated", "source", "total", "family", "utf8"] {
        let (reader, mut peer) = stream();
        let mut row: Value = serde_json::from_slice(&original[1][4..]).unwrap();
        match case {
            "source" => row["source_sequence"] = json!(8),
            "total" => row["total_bytes"] = json!(1502),
            "family" => row["kind"] = json!("guest_execution_observed"),
            "utf8" => row["data_hex"] = json!("ff"),
            _ => (),
        }
        let payload = serde_json::to_vec(&row).unwrap();
        peer.write_all(&(payload.len() as u32).to_be_bytes())
            .unwrap();
        peer.write_all(if case == "truncated" {
            &payload[..3]
        } else {
            &payload
        })
        .unwrap();
        drop(peer);
        assert!(
            read_answer(
                &reader,
                "original",
                7,
                Instant::now() + Duration::from_secs(1),
                &original[0][4..]
            )
            .is_err(),
            "{case}"
        );
    }
}

#[test]
fn original_cut_expiry_and_shutdown_refuse_with_exact_stream_still_held() {
    let frames = GuestTaskAnswer::from_bytes(&vec![b'x'; 1501])
        .unwrap()
        .frames("original", 7)
        .unwrap();
    let (reader, peer) = stream();
    let pin = rustix::fs::fstat(&peer).unwrap();
    let started = Instant::now();
    assert!(read_answer(
        &reader,
        "original",
        7,
        started + Duration::from_millis(20),
        &frames[0][4..]
    )
    .is_err());
    assert!(started.elapsed() < Duration::from_secs(1));
    let held = rustix::fs::fstat(&peer).unwrap();
    assert_eq!((pin.st_dev, pin.st_ino), (held.st_dev, held.st_ino));
    assert_eq!(
        read_answer(&reader, "original", 7, Instant::now(), &frames[0][4..])
            .unwrap_err()
            .kind(),
        io::ErrorKind::TimedOut
    );
    reader.shutdown(std::net::Shutdown::Both).unwrap();
    assert!(read_answer(
        &reader,
        "original",
        7,
        Instant::now() + Duration::from_secs(1),
        &frames[0][4..]
    )
    .is_err());
}
