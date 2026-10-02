//! Owned on-volume fixtures and bounded worker groups for browser controls.

use std::io;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rustix::process::{kill_process_group, test_kill_process_group, Pid, Signal};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::time::{sleep, timeout, Instant};

const OUTPUT_LIMIT: u64 = 2 * 1024 * 1024;
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(5);

pub struct Fixture {
    pub path: PathBuf,
    /// Held OPEN, not remembered by number: Linux hands a freed inode number
    /// to the next directory at once, and an open descriptor pins the inode
    /// (`SIGNOFF-REPAIR.11.4.3.1.2.31`).
    held: std::fs::File,
    safe_to_delete: AtomicBool,
    used: AtomicBool,
    finished: bool,
}

impl Fixture {
    pub fn new() -> Self {
        // Derived at RUNTIME (§12), then canonicalized as before: the
        // device and symlink checks below are unchanged, only their
        // anchor is (SIGNOFF-REPAIR.11.2.1.2.2.2).
        let root = reasonbraid_core::repository_root()
            .expect("the tests run inside the repository")
            .canonicalize()
            .unwrap();
        let device = std::fs::metadata(&root).unwrap().dev();
        let mut parent = root;
        for component in ["target", "browser-lifetime-controls"] {
            parent.push(component);
            match std::fs::DirBuilder::new().mode(0o700).create(&parent) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("fixture parent refuses: {e}"),
            }
            let metadata = std::fs::symlink_metadata(&parent).unwrap();
            assert!(metadata.is_dir() && !metadata.file_type().is_symlink());
            assert_eq!(metadata.dev(), device);
        }
        let path = parent.join(format!("case-{}", uuid::Uuid::now_v7()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .unwrap();
        for name in ["tmp", "cache", "config", "data", "state"] {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(path.join(name))
                .unwrap();
        }
        // A movable repository-shaped root isolates production storage too.
        std::fs::write(path.join("Cargo.toml"), "# owned browser fixture root\n").unwrap();
        std::fs::create_dir(path.join("migrations")).unwrap();
        let metadata = std::fs::symlink_metadata(&path).unwrap();
        assert_eq!(metadata.dev(), device);
        let held = std::fs::File::open(&path).unwrap();
        let opened = held.metadata().unwrap();
        assert_eq!(
            (metadata.dev(), metadata.ino()),
            (opened.dev(), opened.ino())
        );
        eprintln!("browser fixture created: {}", path.display());
        Self {
            path,
            held,
            safe_to_delete: AtomicBool::new(true),
            used: AtomicBool::new(false),
            finished: false,
        }
    }

    pub async fn worker(&self, request: &serde_json::Value) -> Result<WorkerOutput, String> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_reasonbraid-browse"));
        if let Some(binary) = browser_binary() {
            command.env("R3_BROWSER_BIN", binary);
        }
        let result = self
            .command(
                command,
                request.to_string().as_bytes(),
                Duration::from_secs(45),
            )
            .await;
        self.verify_browser_groups().await?;
        result
    }

    pub async fn verify_browser_groups(&self) -> Result<(), String> {
        let stderr = match std::fs::read_to_string(self.path.join("stderr.log")) {
            Ok(stderr) => stderr,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.to_string()),
        };
        for line in stderr.lines() {
            if let Some(json) = line.strip_prefix("browser ownership: ") {
                let receipt: serde_json::Value =
                    serde_json::from_str(json).map_err(|e| e.to_string())?;
                let pid = receipt["browser_group"]
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .filter(|n| *n > 1)
                    .and_then(Pid::from_raw)
                    .ok_or("invalid browser group receipt")?;
                // The browser's group is not this process's child: its parent reaps it.
                let present = observe_group(
                    || Ok(()),
                    || group_exists(pid),
                    Instant::now() + SHUTDOWN_LIMIT,
                )
                .await?;
                if present {
                    self.safe_to_delete.store(false, Ordering::SeqCst);
                    request_group_stop(pid, Signal::KILL)?;
                    let deadline = Instant::now() + SHUTDOWN_LIMIT;
                    while observe_group(|| Ok(()), || group_exists(pid), deadline).await? {
                        if Instant::now() >= deadline {
                            return Err("browser group remains; retain fixture".to_owned());
                        }
                        sleep(Duration::from_millis(20)).await;
                    }
                    return Err(
                        "browser required external group cleanup; retain evidence".to_owned()
                    );
                }
                eprintln!("independent browser group absence: {receipt}");
            }
        }
        Ok(())
    }

    pub async fn command(
        &self,
        mut command: Command,
        input: &[u8],
        limit: Duration,
    ) -> Result<WorkerOutput, String> {
        if self.used.swap(true, Ordering::SeqCst) {
            return Err("fixture already owns a command; use a new fixture".to_owned());
        }
        for (key, dir) in [
            ("TMPDIR", "tmp"),
            ("TMP", "tmp"),
            ("TEMP", "tmp"),
            ("XDG_CACHE_HOME", "cache"),
            ("XDG_CONFIG_HOME", "config"),
            ("CHROME_CONFIG_HOME", "config"),
            ("XDG_DATA_HOME", "data"),
            ("XDG_STATE_HOME", "state"),
        ] {
            command.env(key, self.path.join(dir));
        }
        if command.as_std().get_current_dir().is_none() {
            command.current_dir(&self.path);
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true);
        let child = command.spawn().map_err(|e| format!("worker spawn: {e}"))?;
        self.safe_to_delete.store(false, Ordering::SeqCst);
        let mut group = WorkerGroup::new(child)?;
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let result = async {
            let mut stdin = group.child.stdin.take().ok_or("missing stdin")?;
            let output = group.child.stdout.take().ok_or("missing stdout")?;
            let error = group.child.stderr.take().ok_or("missing stderr")?;
            let write = async move {
                stdin
                    .write_all(input)
                    .await
                    .map_err(|e| format!("stdin: {e}"))?;
                drop(stdin); // The worker reads to EOF; release the actual pipe writer.
                Ok::<(), String>(())
            };
            let wait = async {
                group
                    .child
                    .wait()
                    .await
                    .map_err(|e| format!("worker wait: {e}"))
            };
            let (_, (), (), status) = tokio::try_join!(
                write,
                read_bounded(output, &mut stdout),
                read_bounded(error, &mut stderr),
                wait
            )?;
            Ok::<ExitStatus, String>(status)
        };
        let result = match timeout(limit, result).await {
            Ok(result) => result,
            Err(_) => Err("worker deadline exceeded".to_owned()),
        };
        let cleanup = group.finish().await;
        if cleanup.is_ok() {
            self.safe_to_delete.store(true, Ordering::SeqCst);
        }
        std::fs::write(self.path.join("stdout.log"), &stdout).map_err(|e| e.to_string())?;
        std::fs::write(self.path.join("stderr.log"), &stderr).map_err(|e| e.to_string())?;
        let receipt = serde_json::json!({
            "fixture": self.path.file_name().unwrap().to_string_lossy(),
            "pid": group.pid.as_raw_nonzero().get(),
            "worker_exit": result.as_ref().ok().and_then(|status| status.code()),
            "group_cleanup_confirmed": cleanup.is_ok(),
            "group_stop_requested": cleanup.as_ref().ok(),
            "operation_error": result.as_ref().err(),
            "cleanup_error": cleanup.as_ref().err(),
            "stdout_bytes": stdout.len(),
            "stderr_bytes": stderr.len()
        });
        std::fs::write(
            self.path.join("worker.json"),
            serde_json::to_vec_pretty(&receipt).unwrap(),
        )
        .map_err(|e| e.to_string())?;
        eprintln!("worker terminal receipt: {receipt}");
        let group_stop_requested = cleanup?;
        let status = result?;
        if !status.success() {
            return Err(format!("worker exited {status}"));
        }
        Ok(WorkerOutput {
            stdout: String::from_utf8(stdout).map_err(|e| e.to_string())?,
            group_stop_requested,
            stderr: String::from_utf8(stderr).map_err(|e| e.to_string())?,
        })
    }

    pub fn finish(mut self, success: bool) -> Result<(), String> {
        if !success || !self.safe_to_delete.load(Ordering::SeqCst) {
            return Ok(());
        }
        let metadata = std::fs::symlink_metadata(&self.path).map_err(|e| e.to_string())?;
        let held = self.held.metadata().map_err(|e| e.to_string())?;
        if !metadata.is_dir()
            || metadata.file_type().is_symlink()
            || (metadata.dev(), metadata.ino()) != (held.dev(), held.ino())
        {
            return Err("fixture identity changed; retain data".to_owned());
        }
        std::fs::remove_dir_all(&self.path).map_err(|e| e.to_string())?;
        match std::fs::symlink_metadata(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                self.finished = true;
                Ok(())
            }
            _ => Err("fixture removal not confirmed".to_owned()),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if !self.finished {
            eprintln!("browser fixture retained: {}", self.path.display());
        }
    }
}

#[derive(Debug)]
pub struct WorkerOutput {
    pub stdout: String,
    pub stderr: String,
    // A requested test-side stop is not evidence of production cleanup.
    pub group_stop_requested: bool,
}

async fn read_bounded(reader: impl AsyncRead + Unpin, bytes: &mut Vec<u8>) -> Result<(), String> {
    reader
        .take(OUTPUT_LIMIT + 1)
        .read_to_end(bytes)
        .await
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > OUTPUT_LIMIT {
        return Err("worker output limit exceeded".to_owned());
    }
    Ok(())
}

fn group_exists(pid: Pid) -> rustix::io::Result<bool> {
    match test_kill_process_group(pid) {
        Ok(()) => Ok(true),
        Err(rustix::io::Errno::SRCH) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Reap the worker if it has exited, so its group can be seen to go.
fn reap(child: &mut Child) -> Result<(), String> {
    child.try_wait().map(drop).map_err(|e| e.to_string())
}

/// Whether the group is present, waiting out Darwin's denials until `deadline`.
///
/// `reap` runs before EVERY probe (`SIGNOFF-REPAIR.11.83`). Darwin answers `EPERM`
/// for a group that holds only an unreaped zombie, and only reaping changes that
/// answer, so a wait that reaped only between observations waited for nothing: a
/// worker that died just after one reap stayed a zombie for the whole wait, which
/// then reported cleanup unconfirmed while the code under test was correct. A group
/// whose processes are not this process's children passes a no-op: their own
/// parent reaps them.
async fn observe_group(
    mut reap: impl FnMut() -> Result<(), String>,
    mut probe: impl FnMut() -> rustix::io::Result<bool>,
    deadline: Instant,
) -> Result<bool, String> {
    loop {
        reap()?;
        match probe() {
            Ok(present) => return Ok(present),
            Err(rustix::io::Errno::PERM) if Instant::now() < deadline => {
                // Darwin can report EPERM for an existing group containing only
                // zombies. Wait for an observable state; never call this absence.
                sleep(
                    Duration::from_millis(20)
                        .min(deadline.saturating_duration_since(Instant::now())),
                )
                .await;
            }
            Err(rustix::io::Errno::PERM) => {
                return Err(
                    "worker group observation remained denied; cleanup unconfirmed".to_owned(),
                );
            }
            Err(e) => return Err(format!("cannot inspect worker group: {e}")),
        }
    }
}

fn request_group_stop(pid: Pid, signal: Signal) -> Result<(), String> {
    match kill_process_group(pid, signal) {
        // A group may enter teardown between observation and signalling. Neither
        // refusal qualifies cleanup: subsequent observation must prove absence.
        Ok(()) | Err(rustix::io::Errno::SRCH | rustix::io::Errno::PERM) => Ok(()),
        Err(e) => Err(format!("worker group signal request: {e}")),
    }
}

struct WorkerGroup {
    child: Child,
    pid: Pid,
    finished: bool,
}

impl WorkerGroup {
    fn new(child: Child) -> Result<Self, String> {
        let raw = child.id().ok_or("worker has no process identity")?;
        let pid = Pid::from_raw(i32::try_from(raw).map_err(|e| e.to_string())?)
            .ok_or("invalid worker PID")?;
        if pid.as_raw_nonzero().get() <= 1 {
            return Err("invalid worker group".to_owned());
        }
        Ok(Self {
            child,
            pid,
            finished: false,
        })
    }

    async fn finish(&mut self) -> Result<bool, String> {
        let pid = self.pid;
        let child = &mut self.child;
        let requested = observe_group(
            || reap(child),
            || group_exists(pid),
            Instant::now() + SHUTDOWN_LIMIT,
        )
        .await?;
        if requested {
            request_group_stop(pid, Signal::TERM)?;
        }
        let deadline = Instant::now() + SHUTDOWN_LIMIT;
        loop {
            if !observe_group(|| reap(child), || group_exists(pid), deadline).await? {
                self.finished = true;
                return Ok(requested);
            }
            if Instant::now() >= deadline {
                break;
            }
            sleep(Duration::from_millis(20)).await;
        }
        request_group_stop(pid, Signal::KILL)?;
        timeout(SHUTDOWN_LIMIT, child.wait())
            .await
            .map_err(|_| "worker reap deadline")?
            .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + SHUTDOWN_LIMIT;
        while observe_group(|| reap(child), || group_exists(pid), deadline).await? {
            if Instant::now() >= deadline {
                return Err("worker group removal not confirmed".to_owned());
            }
            sleep(Duration::from_millis(20)).await;
        }
        self.finished = true;
        Ok(requested)
    }
}

impl Drop for WorkerGroup {
    fn drop(&mut self) {
        if !self.finished {
            // Emergency cancellation requests cleanup but does not claim reaping.
            let _ = kill_process_group(self.pid, Signal::KILL);
        }
    }
}

/// The browser runtime is NAMED by the harness, never discovered here.
///
/// `R3_BROWSER_BIN` is the only source. `scripts/ci_browser.py` sets it to the
/// pinned Chrome for Testing build it has just downloaded, hash-verified and
/// version-checked, and both `make test` and `.github/workflows/rust.yml` run
/// the workspace suite through it.
///
/// ⛔ There is deliberately no fallback to a desktop browser, and the reason is
/// measured rather than stylistic (`SIGNOFF-REPAIR.11.4.7.2.4`). Chrome starts
/// `chrome_crashpad_handler`, which leaves the owned process group and keeps
/// the inherited stderr write end open: `lsof` shows the worker's read end and
/// that handler's fd 2 as the two ends of one pipe, with the handler at PPID 1
/// and a process group the worker never owned. So whether the worker can
/// confirm cleanup is a question about how quickly the ESCAPED handler exits —
/// inside a second under the pinned runtime, but 6.2 s past the worker's own
/// exit under desktop Google Chrome 152, which holds the pipe across the whole
/// 10 s cleanup budget. Discovering a desktop browser here silently substituted
/// an unqualified runtime and turned that latency into an assertion failure
/// that read like a product defect. A pin another path can bypass is not a pin.
pub fn browser_binary() -> Option<PathBuf> {
    std::env::var_os("R3_BROWSER_BIN").map(PathBuf::from)
}

/// Announce a control that did not run, in a way the announcement survives.
///
/// libtest captures `println!`/`eprintln!` and replays them only for a FAILING
/// test, so a skip announced through those macros reads exactly like a pass. A
/// write through the `std::io::stderr()` handle is not captured — measured with
/// a one-test `rustc --test` probe, not assumed — so this notice reaches the
/// terminal of an ordinary `cargo test` run and names what went unchecked.
pub fn skip_without_browser(unqualified: &str) {
    let mut stderr = io::stderr();
    let _ = writeln!(
        stderr,
        "SKIP (R3_BROWSER_BIN unset): {unqualified} is UNQUALIFIED by this run; \
         run `make test`, which pins the Chrome for Testing runtime through \
         scripts/ci_browser.py"
    );
    let _ = stderr.flush();
}

#[tokio::test]
async fn transient_group_denial_requires_a_later_absence_observation() {
    let mut calls = 0;
    let observed = observe_group(
        || Ok(()),
        || {
            calls += 1;
            if calls == 1 {
                Err(rustix::io::Errno::PERM)
            } else {
                Ok(false)
            }
        },
        Instant::now() + Duration::from_secs(1),
    )
    .await
    .unwrap();
    assert!(!observed);
    assert_eq!(calls, 2, "the denial itself was never accepted as absence");
}

#[tokio::test]
async fn persistent_group_denial_remains_unconfirmed_at_the_deadline() {
    let started = Instant::now();
    let result = timeout(
        Duration::from_secs(1),
        observe_group(
            || Ok(()),
            || Err(rustix::io::Errno::PERM),
            started + Duration::from_millis(60),
        ),
    )
    .await
    .expect("observation has a finite bound");
    assert!(result.unwrap_err().contains("cleanup unconfirmed"));
    assert!(started.elapsed() >= Duration::from_millis(60));
}

/// `SIGNOFF-REPAIR.11.83`: the observation reaps before it probes. The probe stands
/// for Darwin: the group is denied until the worker is reaped, then absent. An
/// observation that reaped only between waits could never see the absence, and
/// reported cleanup unconfirmed at its deadline.
#[tokio::test]
async fn the_observation_reaps_before_it_probes() {
    let reaped = std::cell::Cell::new(false);
    let observed = observe_group(
        || {
            reaped.set(true);
            Ok(())
        },
        || {
            if reaped.get() {
                Ok(false)
            } else {
                Err(rustix::io::Errno::PERM)
            }
        },
        Instant::now() + Duration::from_millis(200),
    )
    .await;
    assert_eq!(
        observed,
        Ok(false),
        "reaping inside the wait lets absence be seen"
    );
}

/// `SIGNOFF-REPAIR.11.83`, on a real process: a worker that has exited and is not
/// reaped. On Darwin its group answers `EPERM` until it is reaped, so an observation
/// without the reap stays denied to its deadline; on Linux the zombie still counts
/// as present. With the reap, the group is observed gone on both.
#[tokio::test]
async fn an_exited_worker_left_unreaped_is_seen_gone_once_reaped() {
    let mut child = Command::new("sh")
        .args(["-c", "exit 0"])
        .process_group(0)
        .spawn()
        .expect("the stand-in worker starts");
    let pid = Pid::from_raw(i32::try_from(child.id().expect("a live child")).unwrap())
        .expect("a valid pid");
    // Wait until the zombie is observable, never for a guessed interval.
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let zombie = if cfg!(target_os = "macos") {
            matches!(group_exists(pid), Err(rustix::io::Errno::PERM))
        } else {
            std::fs::read_to_string(format!("/proc/{}/stat", pid.as_raw_nonzero()))
                .map(|stat| {
                    stat.rsplit(')')
                        .next()
                        .unwrap_or("")
                        .trim_start()
                        .starts_with('Z')
                })
                .unwrap_or(false)
        };
        if zombie {
            break;
        }
        assert!(Instant::now() < until, "the stand-in worker did not exit");
        sleep(Duration::from_millis(10)).await;
    }
    let unreaped = observe_group(
        || Ok(()),
        || group_exists(pid),
        Instant::now() + Duration::from_millis(100),
    )
    .await;
    if cfg!(target_os = "macos") {
        assert!(
            unreaped.unwrap_err().contains("remained denied"),
            "without the reap the zombie's group stays denied"
        );
    } else {
        assert_eq!(
            unreaped,
            Ok(true),
            "without the reap the zombie counts as present"
        );
    }
    let reaped = observe_group(
        || reap(&mut child),
        || group_exists(pid),
        Instant::now() + Duration::from_secs(2),
    )
    .await;
    assert_eq!(reaped, Ok(false), "once reaped, the group is observed gone");
}
