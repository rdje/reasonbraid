use super::*;
use rustix::io::fcntl_setfd;
use std::io::{Read, Write};
use std::process::{Child, Command, ExitStatus};

struct Probe {
    child: Option<Child>,
    status: Option<ExitStatus>,
    lost: bool,
}
impl Probe {
    fn wait(&mut self) -> io::Result<ExitStatus> {
        if self.lost {
            return Err(refused());
        }
        if let Some(status) = self.status {
            return Ok(status);
        }
        loop {
            match self
                .child
                .as_mut()
                .expect("actual probe child retained")
                .wait()
            {
                Ok(status) => {
                    self.status = Some(status);
                    self.child.take();
                    return Ok(status);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    self.lost = true;
                    return Err(error);
                }
            }
        }
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        if !self.lost && self.status.is_none() {
            let _ = self.wait(); // Fixed probe keeps its own bounded I/O cut.
        }
    }
}

fn read_report(original: &SerialChannels, cut: Instant) -> [u8; 5] {
    let mut result = [0; 5];
    original.read_exact_until(&mut result, cut).unwrap();
    result
}

#[test]
fn stdin_peer_observation_waits_for_the_last_owner_to_close() {
    let mut channels = SerialChannels::create(Some(1)).unwrap();
    let original = channels.bootstrap.child.take().unwrap();
    let transient = original.try_clone().unwrap();
    drop(original);
    channels.assert_stdin_peer_for_test(true);

    let observe = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            observe.wait();
            std::thread::sleep(Duration::from_millis(50));
            drop(transient);
        });
        observe.wait();
        channels.assert_stdin_peer_for_test(false);
    });
}

#[test]
#[should_panic(expected = "original stdin peer did not reach EOF after cleanup")]
fn stdin_peer_observation_refuses_an_open_peer_after_the_deadline() {
    let channels = SerialChannels::create(Some(1)).unwrap();
    channels.assert_stdin_peer_for_test(false);
}

#[test]
#[should_panic(expected = "unexpected data after original stdin cleanup")]
fn stdin_peer_observation_refuses_unexpected_data() {
    let mut channels = SerialChannels::create(Some(1)).unwrap();
    let mut child = channels.bootstrap.child.take().unwrap();
    child.write_all(b"unexpected").unwrap();
    drop(child);
    channels.assert_stdin_peer_for_test(false);
}

#[test]
fn serial_bootstrap_transfers_original_control_and_slots_once_to_quiescent_probe() {
    let root = reasonbraid_core::repository_root().unwrap();
    for capacity in [1, MAX_SERIAL_SLOTS] {
        let mut original = SerialChannels::create(Some(capacity as u64)).unwrap();
        let cut = Instant::now() + Duration::from_secs(4);
        let child = Command::new("python3")
            .args(["-I", "-B", "-S"])
            .arg(root.join("scripts/tests/serial_pool_bootstrap_probe.py"))
            .current_dir(&root)
            .stdin(original.take_stdin().unwrap())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let mut probe = Probe {
            child: Some(child),
            status: None,
            lost: false,
        };
        assert!(original.take_stdin().is_err());
        original.publish(cut).unwrap();
        assert!(original.bootstrap.published);
        assert!(original.bootstrap.input.is_none() && original.bootstrap.output.is_none());
        assert!(original.bootstrap.publishers.lock().unwrap().is_some());
        assert!(original.publish(cut).is_err());
        assert_eq!(
            read_report(&original, cut),
            [65, 68, 79, 80, capacity as u8],
            "local publication must not stand in for actual receiver adoption"
        );
        assert!(original.bootstrap.publishers.lock().unwrap().is_none());
        original.write_all_until(b"CONTROL", cut).unwrap();
        let mut inputs = Vec::with_capacity(capacity);
        for sequence in 1..=capacity {
            let mut producer = original.producers.take_producer(sequence as u64).unwrap();
            producer.input.write_all(&[73, sequence as u8]).unwrap();
            producer.reply.write_all(&[82, sequence as u8]).unwrap();
            producer.input.shutdown(std::net::Shutdown::Write).unwrap();
            // Only this original reply reaches pipe EOF.
            drop(producer.reply);
            // Retain the actual socket through the peer's byte/EOF report and
            // child consumption; close alone is not an exchange receipt.
            inputs.push(producer.input);
        }
        assert_eq!(
            read_report(&original, cut),
            [80, 79, 79, 76, capacity as u8]
        );
        assert!(probe.wait().unwrap().success());
        drop(inputs);
        assert!(original.producers.take_producer(1).is_err());
    }
}

#[test]
fn serial_bootstrap_failed_publication_retains_actual_owners_and_never_replays() {
    let mut original = SerialChannels::create(Some(1)).unwrap();
    assert!(original
        .publish(Instant::now() + Duration::from_secs(1))
        .is_err());
    assert!(original.bootstrap.child.is_some());
    assert!(original.bootstrap.publishers.lock().unwrap().is_some());
    assert!(original.bootstrap.input.is_some() && original.bootstrap.output.is_some());
    assert!(original.take_stdin().is_err());

    let mut expired = SerialChannels::create(Some(1)).unwrap();
    let stdin = expired.take_stdin().unwrap();
    assert!(expired.publish(Instant::now()).is_err());
    assert!(expired.bootstrap.publishers.lock().unwrap().is_some());
    assert!(!expired.bootstrap.published);
    assert!(expired
        .publish(Instant::now() + Duration::from_secs(1))
        .is_err());
    drop(stdin);

    let mut changed = SerialChannels::create(Some(1)).unwrap();
    let stdin = changed.take_stdin().unwrap();
    let fd = &changed.bootstrap.input.as_ref().unwrap().fd;
    let original_flags = fcntl_getfd(fd).unwrap();
    fcntl_setfd(fd, original_flags & !FdFlags::CLOEXEC).unwrap();
    assert!(changed
        .publish(Instant::now() + Duration::from_secs(1))
        .is_err());
    assert!(
        changed.bootstrap.input.is_some() && changed.bootstrap.publishers.lock().unwrap().is_some()
    );
    fcntl_setfd(
        &changed.bootstrap.input.as_ref().unwrap().fd,
        original_flags,
    )
    .unwrap();
    assert!(changed
        .publish(Instant::now() + Duration::from_secs(1))
        .is_err());
    assert!(changed.producers.take_producer(1).is_ok()); // Resource, no work permission.
    drop(stdin);
}

#[test]
fn serial_bootstrap_fixed_main_clock_then_strict_preparation_refusal() {
    let root = reasonbraid_core::repository_root().unwrap();
    for payload in [
        br#"{"protocol":2,"kind":"prepare_guest_broker"}"#.as_slice(),
        br#"{"protocol":3,"kind":"prepare_guest_serial_broker"}"#,
    ] {
        let mut original = SerialChannels::create(Some(1)).unwrap();
        let cut = Instant::now() + Duration::from_secs(4);
        let child = Command::new("python3")
            .args(["-I", "-B", "-S"])
            .arg(root.join("scripts/harness_serial_broker_worker.py"))
            .current_dir(&root)
            .stdin(original.take_stdin().unwrap())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut probe = Probe {
            child: Some(child),
            status: None,
            lost: false,
        };
        original.publish(cut).unwrap();
        const PREFACE: &[u8] = b"RB-GUEST-CLOCK-1\n";
        let mut preface = [0; PREFACE.len()];
        let mut offset = 0;
        while offset < preface.len() {
            assert!(Instant::now() < cut);
            match original.reader.fd.read(&mut preface[offset..]) {
                Ok(0) => panic!("fixed main ended before causal preface"),
                Ok(count) => offset += count,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(error) => panic!("fixed main clock read failed: {error}"),
            }
        }
        assert_eq!(&preface, PREFACE);
        let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
        frame.extend_from_slice(payload);
        original.write_all_until(&frame, cut).unwrap();
        assert_eq!(probe.wait().unwrap().code(), Some(1));
        assert_eq!(original.reader.fd.read(&mut [0; 1]).unwrap(), 0);
        assert_eq!(original.producers.capacity(), 1);
        assert!(original.producers.take_producer(1).is_ok()); // Retained resource only.
    }
}

#[test]
fn serial_transport_cancel_preserves_actual_reader_pool_and_writer_borrow() {
    let mut original = SerialChannels::create(Some(1)).unwrap();
    let stdin = original.take_stdin().unwrap();
    original
        .publish(Instant::now() + Duration::from_secs(1))
        .unwrap();
    // Publication into the held original builder end is not child installation.
    let reader_pin = rustix::fs::fstat(&original.reader.fd).unwrap();
    std::thread::scope(|scope| {
        let held_writer = original.writer.lock().unwrap();
        let writer_pin = rustix::fs::fstat(&held_writer.as_ref().unwrap().fd).unwrap();
        let cancel = scope.spawn(|| original.cancel());
        let cut = Instant::now() + Duration::from_secs(1);
        while original.open.load(Ordering::SeqCst) {
            assert!(Instant::now() < cut);
            std::thread::yield_now();
        }
        // Actual writer stays held while cancellation is waiting for our borrow.
        assert_eq!(
            rustix::fs::fstat(&held_writer.as_ref().unwrap().fd)
                .unwrap()
                .st_ino,
            writer_pin.st_ino
        );
        assert_eq!(
            rustix::fs::fstat(&original.reader.fd).unwrap().st_ino,
            reader_pin.st_ino
        );
        drop(held_writer);
        cancel.join().unwrap().unwrap();
    });
    assert!(original.writer.lock().unwrap().is_none());
    original.cancel().unwrap();
    assert_eq!(
        rustix::fs::fstat(&original.reader.fd).unwrap().st_ino,
        reader_pin.st_ino
    );
    assert!(original
        .write_all_until(b"x", Instant::now() + Duration::from_secs(1))
        .is_err());
    assert!(original
        .read_exact_until(&mut [0; 1], Instant::now() + Duration::from_secs(1))
        .is_err());
    assert!(original.take_stdin().is_err());
    assert!(original
        .publish(Instant::now() + Duration::from_secs(1))
        .is_err());
    assert!(original.producers.take_producer(1).is_ok()); // Retained resource, no work grant.
    drop(stdin);
}

#[test]
fn serial_transport_bounded_expired_and_changed_flag_io_refuses_without_replacement() {
    let mut original = SerialChannels::create(Some(1)).unwrap();
    let cut = Instant::now() + Duration::from_secs(1);
    assert!(original.read_exact_until(&mut [0; 1], cut).is_err());
    assert!(original.write_all_until(b"x", cut).is_err());
    let stdin = original.take_stdin().unwrap();
    original.publish(cut).unwrap();
    assert!(original.bootstrap.publishers.lock().unwrap().is_some());
    for size in [
        0,
        crate::node::host_admission::control::HOST_CONTROL_FRAME_BYTES + 6,
    ] {
        assert!(original.read_exact_until(&mut vec![0; size], cut).is_err());
        assert!(original.write_all_until(&vec![0; size], cut).is_err());
    }
    assert_eq!(
        original
            .read_exact_until(&mut [0; 1], Instant::now())
            .unwrap_err()
            .kind(),
        io::ErrorKind::TimedOut
    );
    assert!(original.bootstrap.publishers.lock().unwrap().is_some());
    assert_eq!(
        original
            .write_all_until(b"x", Instant::now())
            .unwrap_err()
            .kind(),
        io::ErrorKind::TimedOut
    );
    let before = rustix::fs::fstat(&original.reader.fd).unwrap();
    let flags = fcntl_getfd(&original.reader.fd).unwrap();
    fcntl_setfd(&original.reader.fd, flags & !FdFlags::CLOEXEC).unwrap();
    assert!(original.read_exact_until(&mut [0; 1], cut).is_err());
    fcntl_setfd(&original.reader.fd, flags).unwrap();
    assert_eq!(
        rustix::fs::fstat(&original.reader.fd).unwrap().st_ino,
        before.st_ino
    );
    assert_eq!(original.producers.capacity(), 1);
    assert!(original.writer.lock().unwrap().is_some());
    drop(stdin);
}
