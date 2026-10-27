use super::*;
use reasonbraid_core::fixture::Fixture;
use std::io::Read;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::Duration;

#[test]
fn source_launch_spawn_error_retains_actual_stdio_until_explicit_cleanup() {
    let fixture = Fixture::create("source-launch-tests", "spawn-error").unwrap();
    let missing = fixture.join("missing-interpreter");
    assert!(!missing.exists());
    let (mut control, worker) = UnixStream::pair().unwrap();
    let (mut publisher, source) = UnixStream::pair().unwrap();
    let mut command = Command::new(missing);
    command
        .stdin(Stdio::from(OwnedFd::from(worker)))
        .stdout(Stdio::from(OwnedFd::from(source)))
        .stderr(Stdio::null());
    let mut command = Some(command);
    let mut child = None;
    let error = spawn_command(&mut command, &mut child).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(child.is_none());
    assert!(command.is_some());
    for peer in [&mut control, &mut publisher] {
        peer.set_read_timeout(Some(Duration::from_millis(30)))
            .unwrap();
        let error = peer.read(&mut [0; 1]).unwrap_err();
        assert!(matches!(
            error.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        ));
    }
    drop(command.take());
    for peer in [&mut control, &mut publisher] {
        assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
    }
}
