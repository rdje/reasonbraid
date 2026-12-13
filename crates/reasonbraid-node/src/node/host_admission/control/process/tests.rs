use super::*;
use reasonbraid_core::fixture::Fixture;
use std::io::Read;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::Duration;

#[cfg(target_os = "macos")]
#[test]
fn fixed_exec_excludes_parent_file_without_changing_parent_or_stdio() {
    use rustix::io::{fcntl_getfd, fcntl_setfd, FdFlags};
    use std::io::Write;

    let fixture = Fixture::create("source-launch-tests", "inherited-file").unwrap();
    let path = fixture.join("parent-only.txt");
    std::fs::write(&path, b"parent-only contents").unwrap();
    let file = std::fs::File::open(&path).unwrap();
    let original = fcntl_getfd(&file).unwrap();
    assert!(original.contains(FdFlags::CLOEXEC));
    fcntl_setfd(&file, original & !FdFlags::CLOEXEC).unwrap();

    let mut builder = Command::new("python3");
    builder
        .args([
            "-I",
            "-B",
            "-S",
            "-c",
            r#"
import sys
sys.path.insert(0, 'scripts')
from harness_guest_source_bridge import require_fixed_stdio
require_fixed_stdio()
assert sys.stdin.buffer.read() == b'original stdio'
sys.stdout.buffer.write(b'original output')
sys.stderr.write('original diagnostics')
"#,
        ])
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut builder = Some(builder);
    let mut child = None;
    spawn_command(&mut builder, &mut child).unwrap();
    assert!(builder.is_none());
    let mut child = child.take().unwrap();
    let sent = child.stdin.take().unwrap().write_all(b"original stdio");
    let output = child.wait_with_output().unwrap();
    // Restore the parent's original flag even when the child's refusal makes
    // this control fail. The file itself remains owned throughout the exec.
    let parent_flags = fcntl_getfd(&file).unwrap();
    fcntl_setfd(&file, original).unwrap();
    assert_eq!(parent_flags, original & !FdFlags::CLOEXEC);
    assert_eq!(std::fs::read(&path).unwrap(), b"parent-only contents");
    assert!(
        output.status.success(),
        "fixed startup refused the inherited file: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    sent.unwrap();
    assert_eq!(output.stdout, b"original output");
    assert_eq!(output.stderr, b"original diagnostics");
}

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
        // The separate EOF check needs its own bound. Configure it while the
        // peer is still held because macOS rejects this option after closure.
        peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    }
    drop(command.take());
    for (name, peer) in [("control", &mut control), ("publisher", &mut publisher)] {
        let received = peer
            .read(&mut [0; 1])
            .unwrap_or_else(|error| panic!("{name} peer did not reach EOF after cleanup: {error}"));
        assert_eq!(received, 0, "{name} peer received data after cleanup");
    }
}
