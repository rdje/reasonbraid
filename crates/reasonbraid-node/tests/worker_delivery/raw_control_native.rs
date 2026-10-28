//! Actual public raw receiver/exec controls; scoped evidence, no Root receipt.
use super::*;
use reasonbraid_node::{HostCallControl, HostFixtureConfig};
use std::fs::{self, File};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Instant;

struct OriginalPeer<'turn> {
    control: Option<HostCallControl<'turn>>,
    child: Option<Child>,
    status: Option<ExitStatus>,
    wait_lost: bool,
}
impl OriginalPeer<'_> {
    fn wait(&mut self) -> io::Result<ExitStatus> {
        if self.wait_lost {
            return Err(io::Error::other(
                "original raw observer wait ownership lost",
            ));
        }
        if let Some(status) = self.status {
            return Ok(status);
        }
        let child = self
            .child
            .as_mut()
            .expect("original raw peer child retained");
        loop {
            match child.wait() {
                Ok(status) => {
                    self.status = Some(status);
                    self.child.take();
                    return Ok(status);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    self.wait_lost = true;
                    return Err(error);
                }
            }
        }
    }
    fn finish(&mut self) -> io::Result<ExitStatus> {
        if let Some(control) = self.control.as_mut() {
            // Keep the original owner available if explicit helper cleanup is
            // pending. Native peer-exit shutdown errors remain visible below.
            if let Err(error) = control.finish_control_cleanup() {
                println!("raw original control cleanup diagnostic: {error}");
                return Err(error);
            }
        }
        self.control.take(); // Original raw EOF precedes the exact direct wait.
        self.wait()
    }
}
impl Drop for OriginalPeer<'_> {
    fn drop(&mut self) {
        let _ = self.finish();
        // Even a failed control cleanup must not abandon this exact sender.
        // This native fixture owns its sole wait independently of the helper.
        if self.status.is_none() && !self.wait_lost {
            let _ = self.wait();
        }
    }
}

fn node_canary_handles(path: &Path) -> usize {
    // Inspect only this known test file in this original Node process. No live
    // global FD census, numeric-FD adoption/drain or caller cleanup receipt.
    let output = Command::new("lsof")
        .args([
            "-n",
            "-P",
            "-a",
            "-p",
            &std::process::id().to_string(),
            "-Fpf",
            "--",
        ])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.stderr.is_empty(),
        "known-file observer must have no diagnostic"
    );
    if output.status.code() == Some(1) {
        assert!(output.stdout.is_empty());
        return 0;
    }
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let mut process = false;
    let mut count = 0;
    for line in text.lines() {
        if let Some(pid) = line.strip_prefix('p') {
            assert_eq!(pid.parse::<u32>().unwrap(), std::process::id());
            process = true;
        } else if let Some(fd) = line.strip_prefix('f') {
            assert!(process && fd.chars().all(|c| c.is_ascii_digit()));
            count += 1;
        } else {
            panic!("unexpected known-file observer field");
        }
    }
    assert!(process && count > 0);
    count
}

fn exec_canary_handles(path: &Path) -> usize {
    // A new single-threaded observation process inventories its own inherited
    // FDs only. Rust Command performs no closing sweep/pass_fds; no FD number
    // is supplied and the probe opens no copy of the known canary itself.
    let code = r#"import errno,os,sys
pin=os.stat(sys.argv[1]);seen=0
for name in os.listdir('/dev/fd'):
    try: held=os.fstat(int(name))
    except OSError as error:
        if error.errno!=errno.EBADF: raise
    else:
        if (held.st_dev,held.st_ino)==(pin.st_dev,pin.st_ino): seen+=1
print(seen)
"#;
    let output = Command::new("python3")
        .args(["-I", "-B", "-S", "-c", code])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "exec canary observation must succeed"
    );
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[tokio::test]
#[ignore = "actual original raw Node/helper/exec collection; supported-host evidence only"]
async fn bound_raw_node_actual_rights_and_exec_collection() {
    let modes = [
        "bytes-live",
        "bytes-half",
        "bytes-closed",
        "rights-live",
        "rights-half",
        "rights-closed",
    ];
    match std::env::var("REASONBRAID_RAW_CONTROL_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => observe(&mode).await,
        Err(_) => {
            for mode in modes {
                let status = Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "raw_control_native::bound_raw_node_actual_rights_and_exec_collection",
                        "--ignored",
                        "--nocapture",
                    ])
                    .env("REASONBRAID_RAW_CONTROL_CHILD", mode)
                    .status()
                    .unwrap();
                assert!(status.success(), "raw collection {mode}: {status}");
            }
        }
        Ok(_) => panic!("fixed raw observation mode required"),
    }
}

async fn observe(mode: &str) {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) = host_calls::active(&stub, mode).await;
    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let canary = fixture.join("raw-rights-canary");
    fs::write(&canary, b"raw native rights canary\n").unwrap();
    fs::set_permissions(&canary, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(node_canary_handles(&canary), 0);
    {
        let calibration = File::open(&canary).unwrap();
        assert_eq!(node_canary_handles(&canary), 1);
        drop(calibration);
    }
    assert_eq!(node_canary_handles(&canary), 0);
    let root = reasonbraid_core::repository_root().unwrap();
    let work = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let mut control = turn
        .reserve_call(host_calls::one())
        .await
        .unwrap()
        .prepare_control()
        .unwrap();
    let original = control.hold().clone();
    let endpoint = control.take_worker_fd().unwrap();
    assert!(control.take_worker_fd().is_err());
    let mut command = Command::new("python3");
    command
        .args(["-I", "-B", "-S"])
        .arg(root.join("scripts/tests/raw_control_rights_sender.py"))
        .arg(mode)
        .current_dir(fixture.path())
        .stdin(Stdio::from(endpoint))
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    let child = command.spawn().unwrap();
    let mut peer = OriginalPeer {
        control: Some(control),
        child: Some(child),
        status: None,
        wait_lost: false,
    };
    let config = HostFixtureConfig::new(
        &format!("{work}/provider.json"),
        &format!("{work}/worker"),
        12345,
        5000,
    )
    .unwrap();
    peer.control
        .as_mut()
        .unwrap()
        .send_prepare(&config, Instant::now() + Duration::from_secs(2))
        .unwrap();
    if mode.ends_with("-closed") {
        assert!(peer.wait().unwrap().success());
    }
    let ready = peer
        .control
        .as_mut()
        .unwrap()
        .receive_ready(Instant::now() + Duration::from_secs(2));
    let readiness = ready
        .as_ref()
        .map(|value| {
            (
                value.request_bytes(),
                value.output_tokens(),
                value.response_bytes(),
            )
        })
        .map_err(|error| error.to_string());
    if mode.starts_with("bytes-") {
        assert_eq!(readiness.as_ref().unwrap(), &(16, 8, 32));
    } else {
        assert!(
            readiness.is_err(),
            "actual raw rights must refuse before Ready"
        );
    }
    assert_eq!(
        peer.control.as_ref().unwrap().hold().call_id,
        original.call_id
    );
    let imported = node_canary_handles(&canary);
    let survived_exec = exec_canary_handles(&canary);
    let first_cleanup = peer.finish().err();
    if let Some(error) = &first_cleanup {
        assert_eq!(error.kind(), io::ErrorKind::NotConnected);
        assert_eq!(
            peer.control.as_ref().unwrap().hold().call_id,
            original.call_id
        );
    }
    let status = peer.finish().unwrap();
    assert!(status.success());
    let retained_after_owner_cleanup = node_canary_handles(&canary);
    assert_eq!(
        (imported, survived_exec, retained_after_owner_cleanup),
        (0, 0, 0)
    );
    assert_eq!(fs::read(&canary).unwrap(), b"raw native rights canary\n");
    assert!(node
        .journal()
        .host_call_facts(&original.call_id)
        .await
        .unwrap()
        .is_empty());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(stub.events().is_empty());
    println!("raw original Node collection mode={mode}, readiness={readiness:?}, native imports={imported}, ordinary exec survivors={survived_exec}, retained after original control/child cleanup={retained_after_owner_cleanup}, original cleanup diagnostic={first_cleanup:?}; original control/actual helper/exact sender consumed/full parent/no marker/terminal; scoped original raw receiver safety, not outer work/refund, all-host or whole-legacy qualification");
}
