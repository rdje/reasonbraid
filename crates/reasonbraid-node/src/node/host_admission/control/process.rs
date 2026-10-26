//! Fixed child/original endpoint custody. No grant or provider dispatch API.
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Instant;

use super::{
    program::WorkerProgram, refused, source::WorkerFiles, HostCallControl, HostControlReady,
    HostFixtureConfig, PreparedHostFixture, MAX_WAIT,
};
use crate::{HostCallFact, HostCallHold};

mod completion;
mod grant;
mod resolution;

/// Original Node control/source/config and exact fixed child until reaped.
/// This synchronous owner belongs on a blocking turn thread. No clone/serde or
/// supplied child/result/program can create it. Drop requests EOF and waits;
/// wait failure remains unqualified and conservative holds are never refunded.
#[must_use = "finish original child ownership before handoff"]
pub struct HostFixtureWorker<'turn> {
    control: HostCallControl<'turn>,
    config: HostFixtureConfig,
    files: WorkerFiles,
    program: Option<WorkerProgram>,
    child: Option<Child>,
    status: Option<ExitStatus>,
    started: bool,
    wait_lost: bool,
    ready: Option<HostControlReady>,
    ready_deadline: Instant,
    launched_at: Instant,
    grant_attempted: bool,
    grant_write_started: bool,
    completion_attempted: bool,
    completion: Option<super::HostFixtureCompletion>,
}
impl std::fmt::Debug for HostFixtureWorker<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostFixtureWorker { original fixed-child custody }")
    }
}

/// Launch/finish failure keeps the original owner, including any actual child.
#[derive(Debug)]
pub struct HostFixtureProcessError<'turn> {
    error: io::Error,
    owner: Box<HostFixtureWorker<'turn>>,
}
impl<'turn> HostFixtureProcessError<'turn> {
    pub fn into_parts(self) -> (io::Error, HostFixtureWorker<'turn>) {
        (self.error, *self.owner)
    }
}
impl std::fmt::Display for HostFixtureProcessError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fixed fixture process refused: {}", self.error)
    }
}
impl std::error::Error for HostFixtureProcessError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Reaped/pre-start outcome retaining original call custody. Exit/ready data is
/// not usage, descendant-cleanup proof, known unused work, refund or completion.
#[must_use = "retain original stopped custody through accounting resolution"]
pub struct StoppedHostFixture<'turn> {
    owner: HostFixtureWorker<'turn>,
    resolution: Option<Box<resolution::FrozenResolution>>,
    resolved: Option<HostCallFact>,
}
impl std::fmt::Debug for StoppedHostFixture<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StoppedHostFixture { private original resolution custody }")
    }
}
impl StoppedHostFixture<'_> {
    pub fn hold(&self) -> &HostCallHold {
        self.owner.hold()
    }
    pub fn was_started(&self) -> bool {
        self.owner.started
    }
    pub fn exit_status(&self) -> Option<ExitStatus> {
        self.owner.status
    }
    pub fn readiness(&self) -> Option<&HostControlReady> {
        self.owner.ready.as_ref()
    }
    /// Original marker data only; None cannot prove no uncertain marker committed.
    pub fn dispatch_fact(&self) -> Option<&HostCallFact> {
        self.owner.dispatch_fact()
    }
    pub fn grant_attempted(&self) -> bool {
        self.owner.grant_attempted()
    }
    /// Original received data, still requiring durable fact/settlement resolution.
    pub fn completion(&self) -> Option<&super::HostFixtureCompletion> {
        self.owner.completion.as_ref()
    }
    pub fn completion_attempted(&self) -> bool {
        self.owner.completion_attempted
    }
}

impl<'turn> PreparedHostFixture<'turn> {
    /// Start only fixed isolated Python/source with original stdin endpoint and
    /// private local storage environment. The trusted host administers installed
    /// Python/libraries/PATH. No peer/config command or credential enters argv.
    pub fn launch(
        self,
        deadline: Instant,
    ) -> Result<HostFixtureWorker<'turn>, HostFixtureProcessError<'turn>> {
        let Self {
            control,
            config,
            files,
        } = self;
        let mut owner = HostFixtureWorker {
            control,
            config,
            files,
            program: None,
            child: None,
            status: None,
            started: false,
            wait_lost: false,
            ready: None,
            ready_deadline: deadline,
            launched_at: Instant::now(),
            grant_attempted: false,
            grant_write_started: false,
            completion_attempted: false,
            completion: None,
        };
        match owner.start() {
            Ok(()) => Ok(owner),
            Err(error) => {
                owner.control.close_channel();
                Err(HostFixtureProcessError {
                    error,
                    owner: Box::new(owner),
                })
            }
        }
    }
}
impl<'turn> HostFixtureWorker<'turn> {
    pub fn hold(&self) -> &HostCallHold {
        self.control.hold()
    }
    pub fn config(&self) -> &HostFixtureConfig {
        &self.config
    }

    fn start(&mut self) -> io::Result<()> {
        let remaining = self
            .ready_deadline
            .saturating_duration_since(Instant::now());
        if remaining.is_zero() || remaining > MAX_WAIT {
            return Err(refused("finite fixed worker startup deadline required"));
        }
        self.control.fixture_preparation_state(&self.config)?;
        self.files.check()?;
        self.program = Some(WorkerProgram::find()?);
        let program = self
            .program
            .as_ref()
            .ok_or_else(|| refused("held interpreter missing"))?;
        // Storage derives from the runtime root; no compile-time or ambient
        // project base selects cwd/HOME/TMP. Config paths are already canonical.
        let root = reasonbraid_core::repository_root()?;
        let work = root.join(self.config.work());
        let script = root.join("scripts").join(super::source::SCRIPT);
        program.check()?;
        let endpoint = self.control.take_worker_fd()?;
        let child = Command::new(&program.path)
            .args(["-I", "-B", "-S"])
            .arg(script)
            .current_dir(&work)
            .env_clear()
            .env("PATH", &program.path_environment)
            .env("LANG", "C")
            .env("HOME", &work)
            .env("TMPDIR", &work)
            .stdin(Stdio::from(endpoint))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()?;
        self.child = Some(child);
        self.started = true;
        self.control.send_prepare(&self.config, self.ready_deadline)
    }

    /// Read original readiness once within the same startup deadline, checking
    /// held code/work/interpreter before and after. This authenticates only the
    /// host-administered fixed launch path; it grants no model/policy authority.
    pub fn receive_ready(&mut self) -> io::Result<&HostControlReady> {
        let result = (|| {
            if self.ready.is_some() || self.child.is_none() || self.wait_lost {
                return Err(refused("original running fixture readiness required"));
            }
            self.files.check()?;
            let program = self
                .program
                .as_ref()
                .ok_or_else(|| refused("held interpreter missing"))?;
            program.check()?;
            let ready = self.control.receive_ready(self.ready_deadline)?;
            self.files.check()?;
            program.check()?;
            Ok(ready)
        })();
        match result {
            Ok(ready) => Ok(self.ready.insert(ready)),
            Err(error) => {
                self.control.close_channel();
                Err(error)
            }
        }
    }

    /// Close original control, then wait/reap exact direct child without any PID
    /// signal. Cleanup may outlive the startup/work deadline. Interrupted waits
    /// retry; unrecoverable ownership loss is retained and never waited again.
    pub fn finish(mut self) -> Result<StoppedHostFixture<'turn>, HostFixtureProcessError<'turn>> {
        match self.stop_and_wait() {
            Ok(()) => Ok(StoppedHostFixture {
                owner: self,
                resolution: None,
                resolved: None,
            }),
            Err(error) => Err(HostFixtureProcessError {
                error,
                owner: Box::new(self),
            }),
        }
    }
    fn stop_and_wait(&mut self) -> io::Result<()> {
        self.control.close_channel();
        if self.wait_lost {
            return Err(refused("fixed child wait ownership lost"));
        }
        if let Some(child) = self.child.as_mut() {
            loop {
                match child.wait() {
                    Ok(status) => {
                        self.status = Some(status);
                        self.child = None;
                        break;
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        self.wait_lost = true;
                        return Err(error);
                    }
                }
            }
        }
        Ok(())
    }
}
impl Drop for HostFixtureWorker<'_> {
    fn drop(&mut self) {
        // No detached reaper or PID/group signal. If exclusive wait ownership
        // was lost, another wait could target reused data and is forbidden.
        let _ = self.stop_and_wait();
    }
}
