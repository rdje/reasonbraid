use super::*;
use rustix::io::fcntl_setfd;
use std::io::{Read, Write};
use std::net::Shutdown;

#[test]
fn serial_source_pool_bounds_claims_and_retains_the_original_failed_slot() {
    assert!(SerialSourcePool::create(Some(0)).is_err());
    for (maximum, expected) in [(Some(1), 1), (Some(2), 2), (None, 8), (Some(u64::MAX), 8)] {
        let (publishers, producers) = SerialSourcePool::create(maximum).unwrap().into_parts();
        assert_eq!(publishers.capacity(), expected);
        assert_eq!(producers.capacity(), expected);
        publishers.check().unwrap();
    }

    let (publishers, producers) = SerialSourcePool::create(Some(2)).unwrap().into_parts();
    for sequence in [0, 3, u64::MAX] {
        assert!(producers.take_producer(sequence).is_err());
    }
    let flags = {
        let slots = producers.slots.lock().unwrap();
        let original = slots[0].as_ref().unwrap();
        let flags = fcntl_getfd(&original.input).unwrap();
        fcntl_setfd(&original.input, flags & !FdFlags::CLOEXEC).unwrap();
        flags
    };
    assert!(producers.take_producer(1).is_err());
    {
        let slots = producers.slots.lock().unwrap();
        let original = slots[0]
            .as_ref()
            .expect("failed claim retains original owner");
        fcntl_setfd(&original.input, flags).unwrap();
    }
    let mut publisher = publishers.into_slots().remove(0);
    publisher.input.write_all(b"same original").unwrap();
    let mut original = producers.take_producer(1).unwrap();
    let mut bytes = [0; 13];
    original.input.read_exact(&mut bytes).unwrap();
    assert_eq!(&bytes, b"same original");
    assert!(producers.take_producer(1).is_err());
    assert!(producers.take_producer(2).is_ok());
}

#[test]
fn serial_source_pool_keeps_fresh_second_pair_and_failed_builder_custody() {
    let (mut publishers, producers) = SerialSourcePool::create(Some(2)).unwrap().into_parts();
    let mut first = producers.take_producer(1).unwrap();
    publishers.slots[0].input.write_all(b"one").unwrap();
    let mut input = [0; 3];
    first.input.read_exact(&mut input).unwrap();
    assert_eq!(&input, b"one");
    first.reply.write_all(b"reply one").unwrap();
    let mut reply = [0; 9];
    publishers.slots[0].reply.read_exact(&mut reply).unwrap();
    assert_eq!(&reply, b"reply one");
    first.input.shutdown(Shutdown::Both).unwrap();
    drop(first);
    assert_eq!(publishers.slots[0].input.read(&mut [0; 1]).unwrap(), 0);
    assert_eq!(publishers.slots[0].reply.read(&mut [0; 1]).unwrap(), 0);
    publishers.check().unwrap(); // Local custody checks, no live-peer requirement.

    let mut second = producers.take_producer(2).unwrap();
    publishers.slots[1].input.write_all(b"two").unwrap();
    second.input.read_exact(&mut input).unwrap();
    assert_eq!(
        &input, b"two",
        "slot one shutdown cannot affect fresh slot two"
    );
    assert!(producers.take_producer(2).is_err());

    // A real failed spawn must not silently discard the original moved stdio.
    // This is a test-owned absent program, no arbitrary external command.
    let fixture =
        reasonbraid_core::fixture::Fixture::create("serial-source-pool", "builder").unwrap();
    let missing = fixture.join("missing-program");
    assert!(!missing.exists());
    let (input, reply) = second.into_stdio();
    let mut builder = std::process::Command::new(missing);
    builder.stdin(Stdio::null()).stdout(input).stderr(reply);
    let error = builder.spawn().err().expect("absent program refuses spawn");
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert_eq!(
        publishers.slots[1]
            .reply
            .read(&mut [0; 1])
            .unwrap_err()
            .kind(),
        io::ErrorKind::WouldBlock,
        "same failed builder retains actual writer custody"
    );
    drop(builder);
    // A native ENOENT spawn may return before EOF becomes visible even after
    // exact parent descriptors close. Observe cleanup, do not infer it from
    // Drop or a counter. This is a test cut, never renewed work/admission time.
    let cut = std::time::Instant::now() + std::time::Duration::from_secs(1);
    loop {
        let socket = publishers.slots[1].input.read(&mut [0; 1]);
        let pipe = publishers.slots[1].reply.read(&mut [0; 1]);
        if matches!(socket, Ok(0)) && matches!(pipe, Ok(0)) {
            break;
        }
        for observation in [socket, pipe] {
            match observation {
                Ok(0) => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                value => panic!("unexpected failed-builder EOF observation: {value:?}"),
            }
        }
        assert!(
            std::time::Instant::now() < cut,
            "failed-builder EOF remains unresolved"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(producers.take_producer(1).is_err());
    assert!(producers.take_producer(2).is_err());
}
