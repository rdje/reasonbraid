use super::*;
use std::io::{Read, Write};

#[test]
fn original_guest_builder_failure_keeps_actual_control_and_reply_reader_until_cleanup() {
    // Test only actual native Command/endpoint ownership, no manufactured Node
    // root, readiness, child receipt or spending capability.
    let root = reasonbraid_core::repository_root().unwrap();
    let missing = root.join("target/guest_reply_pipe_2026-10-27/nonexistent-guest-program");
    assert!(!missing.exists());
    let (mut controller, worker) = UnixStream::pair().unwrap();
    controller
        .set_read_timeout(Some(Duration::from_millis(20)))
        .unwrap();
    let (reader, mut writer) = std::io::pipe().unwrap();
    let mut actual = Command::new(missing);
    actual
        .stdin(Stdio::from(OwnedFd::from(worker)))
        .stderr(Stdio::from(reader));
    let mut command = Some(actual);
    let mut child = None;
    let error = spawn_command(&mut command, &mut child).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(child.is_none());
    assert!(command.is_some());
    assert!(matches!(
        controller.read(&mut [0; 1]).unwrap_err().kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    ));
    writer.write_all(b"held reader").unwrap();
    // macOS requires the EOF timeout to be set while the peer is held.
    controller
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    // Explicit failed-builder cleanup drops its actual original descriptors.
    drop(command.take());
    assert_eq!(
        controller
            .read(&mut [0; 1])
            .expect("control socket did not reach EOF after dropping the builder"),
        0
    );
    assert_eq!(
        writer.write(b"x").unwrap_err().kind(),
        io::ErrorKind::BrokenPipe
    );
}
