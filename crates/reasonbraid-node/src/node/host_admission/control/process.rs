//! Fixed child/original endpoint custody through grant, completion and cleanup.
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use super::{
    program::WorkerProgram, refused, source::WorkerFiles, HostCallControl, HostControlReady,
    HostFixtureConfig, PreparedHostFixture, MAX_WAIT,
};
use crate::node::host_admission::guest_control::SourceFixtureBinding;
use crate::{HostCallFact, HostCallHold};

mod clock;
pub(in crate::node::host_admission) use clock::receive_source_clock;
mod completion;
mod grant;
mod resolution;
#[cfg(test)]
mod tests;

/// Original Node control/source/config and exact fixed child until reaped.
/// This synchronous owner belongs on a blocking turn thread. No clone/serde or
/// supplied child/result/program can create it. Drop requests EOF and waits;
/// wait failure remains unqualified and conservative holds are never refunded.
#[must_use = "finish original child ownership before handoff"]
pub struct HostFixtureWorker<'turn> {
    control: HostCallControl<'turn>,
    config: HostFixtureConfig,
    files: WorkerFiles,
    source: Option<SourceFixtureBinding<'turn>>,
    program: Option<WorkerProgram>,
    // On spawn error Command still owns original stdio. Drop only after exact
    // child cleanup (or confirmed no child), not by unwinding a local builder.
    launch_command: Option<Command>,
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
    /// Original source identity after this owner's successful direct cleanup.
    /// This creates no completion or admission from copied data or an exit flag.
    pub(in crate::node::host_admission) fn check_guest_source(
        &self,
        worker: &crate::HostGuestWorker,
        offer: &crate::GuestCallOffer,
    ) -> io::Result<()> {
        self.owner.files.check()?;
        self.owner
            .program
            .as_ref()
            .ok_or_else(|| refused("original interpreter missing"))?
            .check()?;
        self.owner
            .source
            .as_ref()
            .ok_or_else(|| refused("original guest source missing"))?
            .check_original(worker, offer, &self.owner.control)
    }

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
            source,
        } = self;
        let mut owner = HostFixtureWorker {
            control,
            config,
            files,
            source,
            program: None,
            launch_command: None,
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
    /// Already received original data, not a grant, usage or cleanup fact.
    pub fn readiness(&self) -> Option<&HostControlReady> {
        self.ready.as_ref()
    }
    /// Already collected original data, not a call fact or root settlement.
    pub fn completion(&self) -> Option<&super::HostFixtureCompletion> {
        self.completion.as_ref()
    }

    fn start(&mut self) -> io::Result<()> {
        let remaining = self
            .ready_deadline
            .saturating_duration_since(Instant::now());
        if remaining.is_zero() || remaining > MAX_WAIT {
            return Err(refused("finite fixed worker startup deadline required"));
        }
        self.control.fixture_preparation_state(&self.config)?;
        if self.source.is_none() {
            self.ready_deadline = self.ready_deadline.min(
                self.launched_at
                    .checked_add(Duration::from_millis(self.config.lifetime_ms()))
                    .ok_or_else(|| refused("finite original managed fixture cut required"))?,
            );
        }
        self.files.check()?;
        if let Some(source) = &self.source {
            source.check_prepared(&self.control)?;
            if self.ready_deadline > source.deadline() {
                return Err(refused("source startup exceeds original cut"));
            }
        }
        self.files.prepare_cache()?;
        self.program = Some(WorkerProgram::find()?);
        let program = self
            .program
            .as_ref()
            .ok_or_else(|| refused("held interpreter missing"))?;
        // Storage derives from the runtime root; no compile-time or ambient
        // project base selects cwd/HOME/TMP. Config paths are already canonical.
        let root = reasonbraid_core::repository_root()?;
        let work = root.join(self.config.work());
        let script = root.join("scripts").join(self.files.script());
        program.check()?;
        // Install the builder in the owner before moving either original
        // endpoint. Every subsequent failure retains their actual stdio owner.
        let mut command = Command::new(&program.path);
        command
            .args(["-I", "-B", "-S"])
            .arg("-X")
            .arg(self.files.cache_argument()?)
            .arg(script)
            .current_dir(&work)
            .env_clear()
            .env("PATH", &program.path_environment)
            .env("LANG", "C")
            .env("HOME", &work)
            .env("TMPDIR", &work)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        self.launch_command = Some(command);
        let endpoint = self.control.take_worker_stdio()?;
        self.launch_command
            .as_mut()
            .expect("owned builder installed")
            .stdin(endpoint);
        if let Some(source) = self.source.as_mut() {
            let (endpoint, reply) = source.take_endpoint()?;
            self.launch_command
                .as_mut()
                .expect("owned builder installed")
                .stdout(endpoint)
                .stderr(reply);
        }
        spawn_command(&mut self.launch_command, &mut self.child)?;
        self.started = true;
        self.control
            .controller
            .as_mut()
            .ok_or_else(|| refused("original controller missing after spawn"))?
            .publish_bootstrap(self.ready_deadline)?;
        self.send_preparation()
    }

    fn send_preparation(&mut self) -> io::Result<()> {
        let Some(source) = &self.source else {
            // The fixed managed main captured its local start before this
            // preface. Only the later remaining duration enters the wire frame.
            // Keep self.config unchanged: the grant cut still begins at the
            // original earlier Node launch, never at a shortened frame origin.
            clock::receive_source_clock(
                self.control
                    .controller
                    .as_ref()
                    .ok_or_else(|| refused("original managed controller missing"))?,
                self.ready_deadline,
            )?;
            let cut = self
                .launched_at
                .checked_add(Duration::from_millis(self.config.lifetime_ms()))
                .ok_or_else(|| refused("finite original managed fixture cut required"))?;
            let millis =
                u64::try_from(cut.saturating_duration_since(Instant::now()).as_millis())
                    .map_err(|_| refused("bounded original remaining fixture time required"))?;
            let wire = HostFixtureConfig::new(
                self.config.profile(),
                self.config.work(),
                self.config.port(),
                millis,
            )?;
            self.files.check()?;
            return self.control.send_prepare(&wire, self.ready_deadline);
        };
        let prior = std::mem::replace(&mut self.control.offered, true);
        if prior || self.control.received || self.control.has_worker_endpoint() {
            return Err(refused("original source prepare state required"));
        }
        // The fixed source captures its local origin before this preface. Derive
        // remaining time only after receiving it, so spawn/queue/startup delay
        // consumes the original budget rather than extending the source cut.
        source.check_live(&self.control)?;
        clock::receive_source_clock(
            self.control
                .controller
                .as_mut()
                .ok_or_else(|| refused("closed original source controller"))?,
            self.ready_deadline,
        )?;
        source.check_live(&self.control)?;
        let (config, frame) = source.frame(&self.control)?;
        self.config = config;
        let stream = self
            .control
            .controller
            .as_mut()
            .ok_or_else(|| refused("closed original source controller"))?;
        super::offer::write_until(stream, &frame, self.ready_deadline)?;
        source.check_live(&self.control)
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
            if let Some(source) = &self.source {
                source.check_live(&self.control)?;
            }
            let program = self
                .program
                .as_ref()
                .ok_or_else(|| refused("held interpreter missing"))?;
            program.check()?;
            let ready = self.control.receive_ready(self.ready_deadline)?;
            self.files.check()?;
            program.check()?;
            if let Some(source) = &self.source {
                source.check_ready(&ready)?;
                source.check_live(&self.control)?;
            }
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
            return Err(super::super::data_control::with_cleanup(
                refused("fixed child wait ownership lost"),
                self.control.close_error.take(),
            ));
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
                        return Err(super::super::data_control::with_cleanup(
                            error,
                            self.control.close_error.take(),
                        ));
                    }
                }
            }
        }
        self.launch_command.take();
        self.control.close_error.take().map_or(Ok(()), Err)
    }
}

pub(in crate::node::host_admission) fn spawn_command(
    command: &mut Option<Command>,
    child: &mut Option<Child>,
) -> io::Result<()> {
    if child.is_some() {
        return Err(refused("original child already present"));
    }
    let builder = command
        .as_mut()
        .ok_or_else(|| refused("owned launch builder missing"))?;
    #[cfg(target_os = "macos")]
    super::exec_hygiene::configure(builder)?;
    let spawned = builder.spawn()?;
    *child = Some(spawned);
    command.take();
    Ok(())
}
impl Drop for HostFixtureWorker<'_> {
    fn drop(&mut self) {
        // No detached reaper or PID/group signal. If exclusive wait ownership
        // was lost, another wait could target reused data and is forbidden.
        let _ = self.stop_and_wait();
    }
}
