use super::*;
use std::io::Read;
use std::process::{Child, Command};

mod mailbox_completed;
mod mailbox_ready;
mod mailbox_terminal;

struct Probe {
    control: Option<NodePipeControl>,
    child: Option<Child>,
    wait_lost: bool,
    lookup: reasonbraid_core::fixture::Fixture,
}
impl Probe {
    fn start(script: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let lookup =
            reasonbraid_core::fixture::Fixture::create("pipe-probe-lookup", "private").unwrap();
        std::fs::set_permissions(lookup.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::create_dir(lookup.join("empty")).unwrap();
        std::fs::set_permissions(lookup.join("empty"), std::fs::Permissions::from_mode(0o700))
            .unwrap();
        let mut control = NodePipeControl::create().unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let mut command = Command::new("python3");
        command
            .args(["-I", "-B", "-S", "-X"])
            .arg(format!("pycache_prefix={}", lookup.join("empty").display()))
            .args(["-c", script])
            .current_dir(root)
            .stdin(control.take_stdin().unwrap())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        assert!(control.take_stdin().is_err());
        let child = command.spawn().unwrap();
        // Builder still physically owns bootstrap stdin on failure; after an
        // actual spawn drop its parent copy before the peer's EOF can qualify.
        drop(command);
        Self {
            control: Some(control),
            child: Some(child),
            wait_lost: false,
            lookup,
        }
    }
    fn control(&self) -> &NodePipeControl {
        self.control.as_ref().unwrap()
    }
    fn publish(&mut self) {
        self.control
            .as_mut()
            .unwrap()
            .publish_bootstrap(Instant::now() + MAX_WAIT)
            .unwrap();
    }
    fn finish(mut self) {
        self.control.take(); // Drop all owned endpoints before exact child wait.
        let status = loop {
            match self.child.as_mut().unwrap().wait() {
                Ok(status) => break status,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    self.wait_lost = true;
                    panic!("original pipe-probe wait failed: {error}");
                }
            }
        };
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        self.child
            .as_mut()
            .unwrap()
            .stdout
            .take()
            .unwrap()
            .read_to_end(&mut stdout)
            .unwrap();
        self.child
            .as_mut()
            .unwrap()
            .stderr
            .take()
            .unwrap()
            .read_to_end(&mut stderr)
            .unwrap();
        // The wait above consumed this exact retained child's status. Remove
        // its completed slot after taking output, without a new wait/retry.
        drop(self.child.take());
        assert_eq!(
            std::fs::read_dir(self.lookup.join("empty"))
                .unwrap()
                .count(),
            0
        );
        assert!(
            status.success(),
            "child {:?}; stdout={}; stderr={}",
            status,
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        );
        assert!(stdout.is_empty());
        assert!(stderr.is_empty());
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        self.control.take(); // Unwind also cancels/ends bootstrap and pipe input.
        if self.wait_lost {
            return; // Lost exclusive wait must never retry a potentially reused PID.
        }
        if let Some(mut child) = self.child.take() {
            loop {
                match child.wait() {
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    result => {
                        match result {
                            Err(error) => eprintln!("exact pipe-probe child wait failed: {error}"),
                            Ok(status) if !status.success() => {
                                let mut stderr = Vec::new();
                                if let Some(mut output) = child.stderr.take() {
                                    match output.read_to_end(&mut stderr) {
                                        Ok(_) => eprintln!("pipe-probe child {status}: {}", String::from_utf8_lossy(&stderr)),
                                        Err(error) => eprintln!("pipe-probe child {status}; stderr collection failed: {error}"),
                                    }
                                }
                            }
                            _ => {}
                        }
                        break;
                    }
                }
            }
        }
    }
}

const PYTHON: &str = r#"
import os,selectors,sys,time
sys.path.insert(0,os.path.join(os.getcwd(),'scripts'))
from harness_data_control import FixedDataControl
owner=FixedDataControl.from_stdio()
cut=time.monotonic()+5
def read(count):
    data=b''
    with selectors.DefaultSelector() as selector:
        selector.register(owner,selectors.EVENT_READ)
        while len(data)<count:
            assert time.monotonic()<cut
            if not selector.select(.05):continue
            try:part=owner.recv(count-len(data))
            except BlockingIOError:continue
            if not part:break
            data+=part
    return data
def write(data):
    with selectors.DefaultSelector() as selector:
        selector.register(owner.write_fileno(),selectors.EVENT_WRITE)
        while data:
            assert time.monotonic()<cut
            if not selector.select(.05):continue
            try:count=owner.send(data)
            except BlockingIOError:continue
            assert count>0
            data=data[count:]
try:
    assert read(7)==b'Node-in'
    write(b'Child-out')
    assert read(1)==b''
finally:
    owner.close()
    owner.finish()
"#;

#[test]
fn control_pipe_probe_ignores_adjacent_stale_bytecode() {
    use reasonbraid_core::fixture::Fixture;
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::create("pipe-probe-cache", "timestamp-stale").unwrap();
    std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let helper = fixture.join("cache_witness.py");
    let setup = r#"
import os, pathlib, py_compile, sys
source=pathlib.Path(sys.argv[1])
source.write_text('VALUE=1\n')
stamp=source.stat()
cache=source.parent/'__pycache__'/('cache_witness.'+sys.implementation.cache_tag+'.pyc')
cache.parent.mkdir()
py_compile.compile(str(source),cfile=str(cache),doraise=True,invalidation_mode=py_compile.PycInvalidationMode.TIMESTAMP)
source.write_text('VALUE=2\n')
os.utime(source,ns=(stamp.st_atime_ns,stamp.st_mtime_ns))
"#;
    let output = Command::new("python3")
        .args(["-I", "-B", "-S", "-X"])
        .arg(format!(
            "pycache_prefix={}",
            fixture.join("compiler-lookup").display()
        ))
        .args(["-c", setup])
        .arg(&helper)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let path = serde_json::to_string(fixture.path().to_str().unwrap()).unwrap();
    let script = format!("import sys;sys.path.insert(0,{path});from cache_witness import VALUE;assert VALUE==2,'adjacent stale bytecode executed'");
    Probe::start(&script).finish();
}

#[test]
fn control_pipe_native_bootstrap_uses_exact_factory_and_independent_directions() {
    let mut probe = Probe::start(PYTHON);
    assert!(probe
        .control()
        .write_all_until(b"early", Instant::now() + MAX_WAIT)
        .is_err());
    probe.publish();
    let control = probe.control();
    control
        .write_all_until(b"Node-in", Instant::now() + MAX_WAIT)
        .unwrap();
    let mut output = [0; 9];
    control
        .read_exact_until(&mut output, Instant::now() + MAX_WAIT)
        .unwrap();
    assert_eq!(&output, b"Child-out");
    control.reader.check().unwrap();
    control.cancel().unwrap();
    control.reader.check().unwrap(); // Read identity remains held after cancel.
    assert!(control
        .read_exact_until(&mut [0; 1], Instant::now() + MAX_WAIT)
        .is_err());
    // Physical EOF observer only, not a live frame or permission operation:
    // the original child closes its output after input EOF, and Node must hold
    // no published child-writer copy that would keep this pipe artificially open.
    let cut = Instant::now() + MAX_WAIT;
    loop {
        remaining(cut).unwrap();
        match rustix::io::read(&control.reader.fd, &mut [0; 1]) {
            Ok(0) => break,
            Err(rustix::io::Errno::AGAIN) => wait_piece(cut).unwrap(),
            other => panic!("unexpected stopped pipe observation: {other:?}"),
        }
    }
    probe.finish();
}

#[test]
fn control_pipe_cancellation_retains_a_shared_reader_until_it_joins() {
    let mut control = NodePipeControl::create().unwrap();
    // Keep the original child ends, with no child or publication. This unit
    // exercises only shared read ownership, not any Node/launch qualification.
    control.published = true;
    let pin = fstat(&control.reader.fd).unwrap();
    std::thread::scope(|scope| {
        let reader = scope.spawn(|| {
            control
                .read_exact_until(&mut [0; 1], Instant::now() + MAX_WAIT)
                .unwrap_err()
        });
        std::thread::sleep(Duration::from_millis(10));
        control.cancel().unwrap();
        let held = fstat(&control.reader.fd).unwrap();
        assert_eq!((held.st_dev, held.st_ino), (pin.st_dev, pin.st_ino));
        assert_eq!(reader.join().unwrap().kind(), io::ErrorKind::InvalidData);
    });
    control.reader.check().unwrap();
}

#[test]
fn control_pipe_original_cut_bounds_backpressure_and_failed_bootstrap_cannot_retry() {
    let mut control = NodePipeControl::create().unwrap();
    let stdin = control.take_stdin().unwrap();
    assert_eq!(
        control
            .publish_bootstrap(Instant::now())
            .unwrap_err()
            .kind(),
        io::ErrorKind::TimedOut
    );
    assert!(control.take_stdin().is_err());
    assert!(control
        .publish_bootstrap(Instant::now() + MAX_WAIT)
        .is_err());
    assert!(!control.open.load(Ordering::SeqCst));
    drop(stdin);

    let mut control = NodePipeControl::create().unwrap();
    control.published = true; // Local I/O unit only; no bootstrap/Node proof.
                              // Retain the original child reader, so the real writer reaches backpressure.
    let guard = control.writer.lock().unwrap();
    let writer = guard.as_ref().unwrap();
    let mut total = 0;
    loop {
        match rustix::io::write(&writer.fd, &[0x55; 4096]) {
            Ok(count) if count > 0 => total += count,
            Err(rustix::io::Errno::AGAIN) => break,
            other => panic!("unexpected native pipe fill: {other:?}"),
        }
        assert!(total < 8 * 1024 * 1024);
    }
    assert!(total > 0);
    drop(guard);
    let started = Instant::now();
    assert_eq!(
        control
            .write_all_until(b"bounded", started + Duration::from_millis(30))
            .unwrap_err()
            .kind(),
        io::ErrorKind::TimedOut
    );
    assert!(started.elapsed() < Duration::from_secs(1));
    control.reader.check().unwrap();
}

#[test]
fn control_pipe_failed_builder_retains_its_original_moved_bootstrap_endpoint() {
    // Actual builder custody only: no Child, Node/root admission, readiness or
    // dispatch proof. A successful bootstrap send cannot manufacture any of them.
    let fixture =
        reasonbraid_core::fixture::Fixture::create("control-pipe", "spawn-error").unwrap();
    let missing = fixture.join("missing-program");
    assert!(!missing.exists());
    let mut control = NodePipeControl::create().unwrap();
    let mut actual = Command::new(missing);
    actual.stdin(control.take_stdin().unwrap());
    let mut builder = Some(actual);
    let mut child = None;
    let error = super::super::control::spawn_command(&mut builder, &mut child).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(child.is_none());
    assert!(builder.is_some());
    // Publication reaches the original endpoint still owned by that builder;
    // it would fail if spawn failure had dropped its stdio. No receiver runs.
    control
        .publish_bootstrap(Instant::now() + MAX_WAIT)
        .unwrap();
    builder.take();
    control.cancel().unwrap();
    control.reader.check().unwrap();
}

#[test]
fn control_pipe_actual_sendmsg_cannot_publish_rights_or_mutate_original_ends() {
    use rustix::net::{sendmsg, SendAncillaryBuffer, SendAncillaryMessage, SendFlags};
    use std::io::IoSlice;
    use std::mem::MaybeUninit;

    // Actual private creator/kernel mechanism only, not an original Node/root
    // receipt. A directional data pipe has no ancillary-rights receive path.
    let control = NodePipeControl::create().unwrap();
    let original = fstat(&control.reader.fd).unwrap();
    {
        let guard = control.writer.lock().unwrap();
        let writer = guard.as_ref().unwrap();
        let rights = [control.reader.fd.as_fd()];
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut ancillary = SendAncillaryBuffer::new(&mut space);
        assert!(ancillary.push(SendAncillaryMessage::ScmRights(&rights)));
        assert_eq!(
            sendmsg(
                &writer.fd,
                &[IoSlice::new(b"x")],
                &mut ancillary,
                SendFlags::empty()
            ),
            Err(rustix::io::Errno::NOTSOCK)
        );
        writer.check().unwrap();
    }
    control.reader.check().unwrap();
    let held = fstat(&control.reader.fd).unwrap();
    assert_eq!(
        (held.st_dev, held.st_ino),
        (original.st_dev, original.st_ino)
    );
    assert_eq!(
        rustix::io::read(&control.reader.fd, &mut [0; 1]),
        Err(rustix::io::Errno::AGAIN)
    );
    control.cancel().unwrap();
    control.reader.check().unwrap();
}
