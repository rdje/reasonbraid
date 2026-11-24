//! Exact fixed child/control custody through preparation refusal and cleanup.
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::clock::GuestControlClock;
use super::{
    GuestCallNoticeKind, GuestCallOffer, GuestControlReady, GuestExecutionObservation,
    GuestSystemCallOffer, HostGuestCallPolicy, HostGuestConfig, HostGuestSystemCallPolicy,
    PreparedHostGuest,
};
use crate::node::host_admission::control::{
    spawn_command, write_until, ControlChannel, ControlIo, GuestWork, GUEST_BROKER_SCRIPT,
    GUEST_SCRIPT, GUEST_SERIAL_BROKER_SCRIPT, GUEST_SOURCE_BROKER_SCRIPT, HOST_CONTROL_FRAME_BYTES,
};
use crate::node::host_admission::uncertainty::UncertaintyIntent;
use crate::{ActiveHostTurn, HostBudgetScope, UncertainHostTurn};

mod call_state;
mod system_call;
pub use system_call::{
    GuestSystemSerialSourceError, GuestSystemSerialSourceParts, GuestSystemSerialSourcePhase,
    GuestSystemSerialSourceRun, GuestSystemSourceCall, GuestSystemSourceCallCustody,
    GuestSystemSourceCallPhase,
};
mod input;
mod system_input;
use call_state::{GuestCallState, SerialCallStates};
pub(in crate::node::host_admission) use input::SourceFixtureBinding;
pub use system_input::{
    GuestSystemProducerInput, GuestSystemProducerInputError, GuestSystemProducerReserveError,
    GuestSystemSourceCompletion, GuestSystemSourceProcessError, GuestSystemSourceReady,
    GuestSystemSourceWorker, PreparedGuestSystemSource, StoppedGuestSystemSource,
};
mod publish;
mod receive;
mod serial_receive;
pub use serial_receive::{GuestSerialEvent, GuestSystemSerialEvent};
mod source_bridge;
pub use input::{
    GuestProducerInput, GuestProducerInputError, GuestProducerReserveError, GuestSourceLaunchError,
    PreparedGuestSourceFixture,
};
mod attempt;
mod execution;
#[cfg(test)]
mod launch_tests;
mod stream;
mod uncertainty;
pub use attempt::{
    GuestSerialSourceError, GuestSerialSourceParts, GuestSerialSourcePhase, GuestSerialSourceRun,
    GuestSourceCall, GuestSourceCallCustody, GuestSourceCallPhase,
};
use source_bridge::GuestSourceBridge;
pub(in crate::node::host_admission) use source_bridge::SerialChannels;
pub(in crate::node::host_admission) use source_bridge::{
    GuestSourceInputGuard, GuestSourceProducer,
};
use stream::read_piece as read_control_piece;
pub use uncertainty::GuestTurnUncertainty;

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "original fixed guest process refused",
    )
}

enum GuestLaunch {
    Preparation,
    Broker {
        policy: HostGuestCallPolicy,
        certificate: String,
    },
    SourceBroker {
        policy: HostGuestCallPolicy,
        certificate: String,
    },
    SerialBroker {
        policy: HostGuestCallPolicy,
        certificate: String,
    },
    SystemTaskBroker {
        policy: HostGuestSystemCallPolicy,
    },
}
impl GuestLaunch {
    fn script(&self, config: &HostGuestConfig) -> &'static str {
        match self {
            Self::Preparation => GUEST_SCRIPT,
            Self::Broker { .. } => GUEST_BROKER_SCRIPT,
            Self::SourceBroker { .. } => GUEST_SOURCE_BROKER_SCRIPT,
            Self::SerialBroker { .. } if config.requires_task_input() => {
                super::super::control::GUEST_TASK_BROKER_SCRIPT
            }
            Self::SerialBroker { .. } if config.requires_serial_actions() => {
                super::super::control::GUEST_ACTIONS_BROKER_SCRIPT
            }
            Self::SerialBroker { .. } => GUEST_SERIAL_BROKER_SCRIPT,
            Self::SystemTaskBroker { .. } => super::super::control::GUEST_SYSTEM_TASK_BROKER_SCRIPT,
        }
    }

    fn broker_policy(&self) -> Option<&HostGuestCallPolicy> {
        match self {
            Self::Broker { policy, .. }
            | Self::SourceBroker { policy, .. }
            | Self::SerialBroker { policy, .. } => Some(policy),
            Self::Preparation | Self::SystemTaskBroker { .. } => None,
        }
    }

    fn system_policy(&self) -> Option<&HostGuestSystemCallPolicy> {
        match self {
            Self::SystemTaskBroker { policy } => Some(policy),
            _ => None,
        }
    }

    // Physical bootstrap/pool custody only. Execution has its own explicit mode
    // selection; this helper does not opt system work into fixture call/producer gates.
    fn uses_serial_channels(&self) -> bool {
        matches!(
            self,
            Self::SerialBroker { .. } | Self::SystemTaskBroker { .. }
        )
    }
}

/// Original preparation/environment and exact fixed child until reaped.
/// Blocking readiness/finish/drop belong on the owning blocking turn thread.
/// No supplied child/program/FD, Clone or serde can construct this owner.
#[must_use = "finish exact guest child ownership before handoff"]
pub struct HostGuestWorker {
    prepared: Option<PreparedHostGuest>,
    controller: Option<ControlChannel>,
    source_bridge: Option<GuestSourceBridge>,
    call_state: GuestCallState,
    serial_calls: Option<SerialCallStates>,
    control_open: AtomicBool,
    close_error: Mutex<Option<io::Error>>,
    mode: GuestLaunch,
    work: Option<GuestWork>,
    child: Option<Child>,
    launch_command: Option<Command>,
    status: Option<ExitStatus>,
    started: bool,
    wait_lost: bool,
    ready_attempted: AtomicBool,
    ready: OnceLock<GuestControlReady>,
    execution_attempted: AtomicBool,
    execution_published: AtomicBool,
    serial_run_attempted: AtomicBool,
    observation_attempted: AtomicBool,
    observation: OnceLock<GuestExecutionObservation>,
    task_answer: OnceLock<crate::GuestTaskAnswer>,
    uncertainty: OnceLock<UncertaintyIntent>,
    clock: GuestControlClock,
}
impl std::fmt::Debug for HostGuestWorker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostGuestWorker { private original child custody }")
    }
}

/// Launch/finish refusal retains the original owner, including any actual child.
#[derive(Debug)]
pub struct HostGuestProcessError {
    error: io::Error,
    owner: Box<HostGuestWorker>,
}
impl HostGuestProcessError {
    pub fn into_parts(self) -> (io::Error, HostGuestWorker) {
        (self.error, *self.owner)
    }
}
impl std::fmt::Display for HostGuestProcessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fixed guest process refused: {}", self.error)
    }
}
impl std::error::Error for HostGuestProcessError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Original stopped custody. Exit/readiness data grants no outcome/refund/usage.
#[must_use = "retain original stopped guest custody through turn resolution"]
pub struct StoppedHostGuest {
    owner: HostGuestWorker,
}
impl std::fmt::Debug for StoppedHostGuest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StoppedHostGuest { private original turn custody }")
    }
}
impl StoppedHostGuest {
    pub fn scope(&self) -> &HostBudgetScope {
        self.owner.turn().scope()
    }
    pub fn was_started(&self) -> bool {
        self.owner.started
    }
    pub fn exit_status(&self) -> Option<ExitStatus> {
        self.owner.status
    }
    pub fn readiness(&self) -> Option<&GuestControlReady> {
        self.owner.ready.get()
    }
    pub fn environment(&self) -> Option<&str> {
        self.owner.environment()
    }

    /// Original received labels survive direct cleanup; no accounting authority.
    pub fn execution_observation(&self) -> Option<&GuestExecutionObservation> {
        self.owner.received_execution_observation()
    }
    /// Original retained task data after direct cleanup, without a new root or
    /// task/goal/settlement permission. Generic workers return None.
    pub fn task_run(&self) -> Option<&crate::GuestTaskRun> {
        self.owner.prepared().control.task_run()
    }
    /// Complete opaque received answer data, never semantic or host proof.
    pub fn task_answer(&self) -> Option<&crate::GuestTaskAnswer> {
        self.owner.received_task_answer()
    }
    pub fn broker_call(&self) -> Option<&GuestCallOffer> {
        self.owner.received_broker_call()
    }
    /// Original system proposal DATA retained after direct cleanup; no call hold.
    pub fn system_call(&self) -> Option<&GuestSystemCallOffer> {
        self.owner.received_system_call()
    }
    pub fn broker_notice(&self) -> Option<GuestCallNoticeKind> {
        self.owner.published_broker_notice()
    }
    pub fn execution_grant_published(&self) -> bool {
        self.owner.execution_grant_published()
    }
    /// Original durable uncertainty observation; neither a new write nor release.
    pub fn uncertainty_recorded(&self) -> bool {
        self.owner
            .uncertainty()
            .is_some_and(|intent| intent.recorded())
    }

    /// Transfer this stopped guest's exact original intent/root, including a
    /// failed or interrupted first uncertainty write. No reason, timestamp or
    /// snapshot is accepted, no new record/charge is created. Missing intent
    /// returns this same stopped owner untouched. Native cleanup is already
    /// consumed; provider outcome and root settlement remain unresolved.
    pub fn into_uncertain(mut self) -> Result<UncertainHostTurn, Box<Self>> {
        let Some(intent) = self.owner.uncertainty.take() else {
            return Err(Box::new(self));
        };
        let prepared = self
            .owner
            .prepared
            .take()
            .expect("stopped original preparation");
        let active = prepared.control.into_turn();
        Ok(UncertainHostTurn::from_original(active, intent))
    }

    /// Transfer the exact original active turn only after owned direct cleanup.
    /// This is no known-outcome, descendant cleanup, usage or settlement proof.
    /// Use `into_uncertain` to retain an existing frozen guest uncertainty intent.
    pub fn into_turn(mut self) -> ActiveHostTurn {
        let prepared = self
            .owner
            .prepared
            .take()
            .expect("stopped original preparation");
        prepared.control.into_turn()
    }
}

impl PreparedHostGuest {
    /// Start only the separate fixed system Task child with original custody.
    /// Policy is system DATA directly, with no fixture CA/port conversion. Fresh
    /// startup admission, causal clock and Task4 handoff remain mandatory.
    /// This sends no execution/source/provider grant; consume Ready and finish.
    pub async fn launch_system_task_broker(
        self,
        policy: HostGuestSystemCallPolicy,
        deadline: Instant,
    ) -> Result<HostGuestWorker, HostGuestProcessError> {
        self.launch_selected(GuestLaunch::SystemTaskBroker { policy }, deadline)
            .await
    }

    /// Launch only fixed isolated guest Python/source with the original endpoint.
    /// Calls fresh original admission here; any earlier preflight is insufficient.
    /// Storage/cwd/HOME/TMP remain protected and repository-local. No VM/inference
    /// grant is sent, and errors retain any started child until finish/drop.
    pub async fn launch(self, deadline: Instant) -> Result<HostGuestWorker, HostGuestProcessError> {
        self.launch_selected(GuestLaunch::Preparation, deadline)
            .await
    }

    /// Launch only the explicitly held fixed protocol2 broker source, retaining
    /// host policy and original channel/child custody. No VM/exchange/provider
    /// grant is sent. A source-family mismatch refuses before any child starts.
    pub async fn launch_broker(
        self,
        policy: HostGuestCallPolicy,
        fixture_certificate: String,
        deadline: Instant,
    ) -> Result<HostGuestWorker, HostGuestProcessError> {
        self.launch_selected(
            GuestLaunch::Broker {
                policy,
                certificate: fixture_certificate,
            },
            deadline,
        )
        .await
    }

    /// Launch only the explicitly held source-broker entrypoint. This Node
    /// creates the private source pair, transfers its publisher to fixed stdout
    /// and retains its exact producer endpoint for the original fixed consumer.
    /// An untransferred endpoint stays held through direct child cleanup. No
    /// rights receive, VM/provider startup or dispatch is enabled by launch.
    pub async fn launch_source_broker(
        self,
        policy: HostGuestCallPolicy,
        fixture_certificate: String,
        deadline: Instant,
    ) -> Result<HostGuestWorker, HostGuestProcessError> {
        self.launch_selected(
            GuestLaunch::SourceBroker {
                policy,
                certificate: fixture_certificate,
            },
            deadline,
        )
        .await
    }

    /// Launch only the explicitly held fixed serial main. Derive
    /// its bounded pool from this actual original root, send bootstrap once and
    /// preserve the original causal clock. Execution and each source still need
    /// their separate fresh original admission and once-only transitions;
    /// failures retain the actual builder/child/channel pool through cleanup.
    pub async fn launch_serial_broker(
        self,
        policy: HostGuestCallPolicy,
        fixture_certificate: String,
        deadline: Instant,
    ) -> Result<HostGuestWorker, HostGuestProcessError> {
        self.launch_selected(
            GuestLaunch::SerialBroker {
                policy,
                certificate: fixture_certificate,
            },
            deadline,
        )
        .await
    }

    async fn launch_selected(
        mut self,
        mode: GuestLaunch,
        deadline: Instant,
    ) -> Result<HostGuestWorker, HostGuestProcessError> {
        let context_cutoff = self.control.context_cutoff().map(|cut| cut.into_std());
        let deadline = context_cutoff.map_or(deadline, |cut| deadline.min(cut));
        let controller = self.control.controller.take();
        let control_open = AtomicBool::new(controller.is_some());
        let mut owner = HostGuestWorker {
            prepared: Some(self),
            controller,
            source_bridge: None,
            call_state: GuestCallState::first(),
            serial_calls: None,
            control_open,
            close_error: Mutex::new(None),
            mode,
            work: None,
            child: None,
            launch_command: None,
            status: None,
            started: false,
            wait_lost: false,
            ready_attempted: AtomicBool::new(false),
            ready: OnceLock::new(),
            execution_attempted: AtomicBool::new(false),
            execution_published: AtomicBool::new(false),
            serial_run_attempted: AtomicBool::new(false),
            observation_attempted: AtomicBool::new(false),
            observation: OnceLock::new(),
            task_answer: OnceLock::new(),
            uncertainty: OnceLock::new(),
            clock: GuestControlClock::new(deadline),
        };
        match owner.start().await {
            Ok(()) => Ok(owner),
            Err(error) => {
                owner.close_channel();
                Err(HostGuestProcessError {
                    error,
                    owner: Box::new(owner),
                })
            }
        }
    }
}

impl HostGuestWorker {
    fn prepared(&self) -> &PreparedHostGuest {
        self.prepared
            .as_ref()
            .expect("original guest preparation retained")
    }
    pub fn turn(&self) -> &ActiveHostTurn {
        self.prepared().turn()
    }
    pub fn environment(&self) -> Option<&str> {
        self.work.as_ref().map(GuestWork::relative)
    }
    fn check_deadline(&self) -> io::Result<()> {
        self.channel()?;
        self.clock.check_at(Instant::now())
    }
    fn check_work(&self) -> io::Result<()> {
        self.work.as_ref().ok_or_else(refused)?.check()?;
        self.work.as_ref().ok_or_else(refused)?.cache_argument()?;
        if matches!(&self.mode, GuestLaunch::SourceBroker { .. }) {
            self.source_bridge.as_ref().ok_or_else(refused)?.check()?;
        }
        if self.mode.uses_serial_channels() {
            match self.controller.as_ref() {
                Some(ControlChannel::Serial(control)) => {
                    control.check_sources()?;
                    if self.serial_calls.as_ref().ok_or_else(refused)?.capacity()
                        != control.capacity()
                    {
                        return Err(refused());
                    }
                }
                _ => return Err(refused()),
            }
        }
        Ok(())
    }

    /// Consume only the untouched private pair after the new creator succeeds.
    /// No child/builder has received either family yet; failure retains the pair.
    fn replace_initial_channel(&mut self, replacement: ControlChannel) -> io::Result<()> {
        if self.started
            || self.launch_command.is_some()
            || self.prepared().control.worker.is_none()
            || !matches!(self.controller.as_ref(), Some(ControlChannel::Legacy(_)))
        {
            return Err(refused());
        }
        self.controller = Some(replacement);
        self.prepared
            .as_mut()
            .ok_or_else(refused)?
            .control
            .worker
            .take();
        Ok(())
    }
    fn channel(&self) -> io::Result<&ControlChannel> {
        if !self.control_open.load(Ordering::SeqCst) {
            return Err(refused());
        }
        self.controller.as_ref().ok_or_else(refused)
    }
    fn close_channel(&self) {
        if self.control_open.swap(false, Ordering::SeqCst) {
            if let Some(stream) = &self.controller {
                if let Err(error) = stream.shutdown(std::net::Shutdown::Both) {
                    // Error metadata only; recovering a poisoned log does not
                    // reconstruct work, descriptor or wait ownership.
                    *self
                        .close_error
                        .lock()
                        .unwrap_or_else(|poison| poison.into_inner()) = Some(error);
                }
            }
        }
    }

    /// Request private guest cancellation while original provider calls may
    /// still borrow this turn. The endpoint stays held through exclusive finish;
    /// this proves no child cleanup, call outcome, usage or budget release.
    pub fn cancel_guest(&self) {
        self.close_channel();
    }
    async fn start(&mut self) -> io::Result<()> {
        if self.prepared().sources.script() != self.mode.script(self.prepared().config()) {
            return Err(refused());
        }
        self.check_deadline()?;
        match &self.mode {
            GuestLaunch::Preparation => self.prepared().check()?,
            GuestLaunch::Broker {
                policy,
                certificate,
            }
            | GuestLaunch::SourceBroker {
                policy,
                certificate,
            }
            | GuestLaunch::SerialBroker {
                policy,
                certificate,
            } => {
                self.prepared().check_broker_policy(policy, certificate)?;
            }
            GuestLaunch::SystemTaskBroker { policy } => {
                self.prepared().check_system_task_policy(policy)?;
            }
        }
        self.work = Some(GuestWork::create()?);
        self.work.as_mut().ok_or_else(refused)?.prepare_cache()?;
        if matches!(&self.mode, GuestLaunch::SourceBroker { .. }) {
            self.source_bridge = Some(GuestSourceBridge::create()?);
        }
        if self.mode.uses_serial_channels() {
            let channels = ControlChannel::serial(self.turn().scope().limits.dimensions().calls)?;
            let ControlChannel::Serial(control) = &channels else {
                return Err(refused());
            };
            self.serial_calls = Some(SerialCallStates::from_channels(control)?);
            self.replace_initial_channel(channels)?;
        }
        self.prepared().check_startup_admission().await?;
        self.check_deadline()?;
        self.check_work()?;
        let root = reasonbraid_core::repository_root()?;
        let work = root.join(self.environment().ok_or_else(refused)?);
        let script = root.join("scripts").join(self.prepared().sources.script());
        let program = &self.prepared().program;
        program.check()?;
        let path = program.path.clone();
        let path_environment = program.path_environment.clone();
        let started = Instant::now();
        let maximum = Duration::from_secs(
            self.turn()
                .scope()
                .limits
                .dimensions()
                .wall_clock_seconds
                .unwrap_or(0),
        );
        let remaining = maximum.saturating_sub(self.turn().elapsed());
        let remaining = self
            .prepared()
            .control
            .context_cutoff()
            .map_or(remaining, |cut| {
                remaining.min(cut.into_std().saturating_duration_since(started))
            });
        let configured = Duration::from_millis(self.prepared().config().lifetime_ms());
        self.clock.begin(started, configured, remaining)?;
        if self.started || self.launch_command.is_some() {
            return Err(refused());
        }
        // Initial sockets have never been exposed or used. All fixed managed
        // modes select the original Node pipe creator before first handoff.
        // Failed creation retains the original pair/turn; no socket fallback.
        if !self.mode.uses_serial_channels() {
            let pipes = ControlChannel::pipes()?;
            self.replace_initial_channel(pipes)?;
        }
        let mut command = Command::new(path);
        command
            .args(["-I", "-B", "-S"])
            .arg("-X")
            .arg(self.work.as_ref().ok_or_else(refused)?.cache_argument()?)
            .arg(script)
            .current_dir(&work)
            .env_clear()
            .env("PATH", path_environment)
            .env("LANG", "C")
            .env("HOME", &work)
            .env("TMPDIR", &work)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        // Install the actual builder before moving any original stdio. A
        // failed spawn/setup retains those owners until explicit cleanup.
        self.launch_command = Some(command);
        let endpoint = self
            .controller
            .as_mut()
            .ok_or_else(refused)?
            .take_pipe_stdin()?;
        self.launch_command
            .as_mut()
            .expect("original guest builder installed")
            .stdin(endpoint);
        if let Some(bridge) = self.source_bridge.as_mut() {
            let (output, reply) = bridge.take_publisher()?.into_stdio();
            self.launch_command
                .as_mut()
                .expect("original guest builder installed")
                .stdout(output)
                .stderr(reply);
        }
        spawn_command(&mut self.launch_command, &mut self.child)?;
        self.started = true;
        self.controller
            .as_mut()
            .ok_or_else(refused)?
            .publish_bootstrap(self.clock.readiness_deadline())?;
        self.check_work()?;
        self.prepared().check()?;
        stream::receive_guest_clock(
            self.controller.as_ref().ok_or_else(refused)?,
            self.clock.readiness_deadline(),
        )?;
        self.check_work()?;
        // Every fixed managed main captures its local origin before this
        // preface. Later remaining time can shorten, never renew the Node cut.
        let millis = self
            .clock
            .work_deadline()?
            .saturating_duration_since(Instant::now())
            .as_millis();
        let millis = u64::try_from(millis).map_err(|_| refused())?;
        let frame = match &self.mode {
            GuestLaunch::Preparation => self.prepared().preparation_frame_with_lifetime(millis)?,
            GuestLaunch::Broker {
                policy,
                certificate,
            }
            | GuestLaunch::SourceBroker {
                policy,
                certificate,
            } => self
                .prepared()
                .broker_frame_with_lifetime(policy, certificate, millis)?,
            GuestLaunch::SerialBroker {
                policy,
                certificate,
            } => self
                .prepared()
                .serial_broker_frame_with_lifetime(policy, certificate, millis)?,
            GuestLaunch::SystemTaskBroker { policy } => self
                .prepared()
                .system_task_frame_with_lifetime(policy, millis)?,
        };
        let task = self.prepared().config().requires_task_input();
        if task {
            self.prepared().check_startup_admission().await?;
            self.check_deadline()?;
            self.check_work()?;
        }
        let stream = self.controller.as_mut().ok_or_else(refused)?;
        write_until(stream, &frame, self.clock.readiness_deadline())?;
        if task {
            // The actual once-started owner retains all input and child custody
            // on partial sends. No public data constructor can retry this phase.
            let frames = self.prepared().control.task_input_frames()?;
            for frame in frames {
                self.prepared().check_startup_admission().await?;
                self.check_deadline()?;
                self.check_work()?;
                let stream = self.controller.as_mut().ok_or_else(refused)?;
                write_until(stream, &frame, self.clock.readiness_deadline())?;
            }
        }
        Ok(())
    }

    /// Receive readiness once on the exact fixed child channel and original cut.
    /// Data is retained with this owner; it grants no execution or task outcome.
    pub fn receive_ready(&self) -> io::Result<&GuestControlReady> {
        let prior = self.ready_attempted.swap(true, Ordering::SeqCst);
        let result = (|| {
            if prior || self.child.is_none() || self.wait_lost {
                return Err(refused());
            }
            self.check_deadline()?;
            self.check_work()?;
            self.prepared().check()?;
            let data = {
                let stream = self.channel()?;
                stream.set_nonblocking(true)?;
                let mut prefix = [0; 4];
                read_control_piece(stream, &mut prefix, self.clock.readiness_deadline())?;
                let size = u32::from_be_bytes(prefix) as usize;
                if size == 0 || size > HOST_CONTROL_FRAME_BYTES {
                    return Err(refused());
                }
                let mut data = vec![0; size];
                read_control_piece(stream, &mut data, self.clock.readiness_deadline())?;
                data
            };
            let ready = match &self.mode {
                GuestLaunch::Preparation => self.prepared().parse_readiness(&data)?,
                GuestLaunch::Broker { .. } | GuestLaunch::SourceBroker { .. } => {
                    self.prepared().parse_broker_readiness(&data)?
                }
                GuestLaunch::SerialBroker { .. } => {
                    self.prepared().parse_serial_broker_readiness(&data)?
                }
                GuestLaunch::SystemTaskBroker { .. } => {
                    self.prepared().parse_system_task_readiness(&data)?
                }
            };
            self.check_work()?;
            self.check_deadline()?;
            Ok(ready)
        })();
        match result {
            Ok(ready) => match self.ready.set(ready) {
                Ok(()) => Ok(self.ready.get().expect("original readiness stored once")),
                Err(_) => {
                    self.close_channel();
                    Err(refused())
                }
            },
            Err(error) => {
                self.close_channel();
                Err(error)
            }
        }
    }

    /// Request EOF and reap only the exact owned direct child. Cleanup may
    /// outlive the startup cut. No PID signal, detached reaper or refund occurs.
    pub fn finish(mut self) -> Result<StoppedHostGuest, HostGuestProcessError> {
        match self.stop_and_wait() {
            Ok(()) => Ok(StoppedHostGuest { owner: self }),
            Err(error) => Err(HostGuestProcessError {
                error,
                owner: Box::new(self),
            }),
        }
    }
    fn stop_and_wait(&mut self) -> io::Result<()> {
        self.close_channel();
        // Exclusive cleanup is only available after all original turn loans
        // and shared I/O references end. Now descriptors may actually close.
        if !self.mode.uses_serial_channels() {
            self.controller.take();
        }
        if let Some(prepared) = self.prepared.as_mut() {
            prepared.control.close_channel();
        }
        if self.wait_lost {
            let close = self
                .close_error
                .get_mut()
                .unwrap_or_else(|poison| poison.into_inner())
                .take();
            return Err(crate::node::host_admission::data_control::with_cleanup(
                refused(),
                close,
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
                        let close = self
                            .close_error
                            .get_mut()
                            .unwrap_or_else(|poison| poison.into_inner())
                            .take();
                        return Err(crate::node::host_admission::data_control::with_cleanup(
                            error, close,
                        ));
                    }
                }
            }
        }
        // Keep any still-held endpoint until direct cleanup succeeds. A moved
        // endpoint belongs to its input owner; that loan must end before finish.
        // A wait error retains the original owner and any untransferred endpoint.
        self.launch_command.take();
        // Serial producer pool and reader remain original through actual child
        // cleanup. A lost wait returns above with this exact controller held.
        self.controller.take();
        self.source_bridge.take();
        self.close_error
            .get_mut()
            .unwrap_or_else(|poison| poison.into_inner())
            .take()
            .map_or(Ok(()), Err)
    }
}
impl Drop for HostGuestWorker {
    fn drop(&mut self) {
        let _ = self.stop_and_wait();
    }
}
