//! Exact fixed child/control custody through preparation refusal and cleanup.
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use super::clock::GuestControlClock;
use super::{
    GuestCallNoticeKind, GuestCallOffer, GuestControlReady, HostGuestCallPolicy, PreparedHostGuest,
};
use crate::node::host_admission::control::{
    read_control_piece, write_until, GuestWork, GUEST_BROKER_SCRIPT, GUEST_SCRIPT,
    HOST_CONTROL_FRAME_BYTES,
};
use crate::{ActiveHostTurn, HostBudgetScope};

mod publish;
mod receive;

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
}
impl GuestLaunch {
    fn script(&self) -> &'static str {
        match self {
            Self::Preparation => GUEST_SCRIPT,
            Self::Broker { .. } => GUEST_BROKER_SCRIPT,
        }
    }
}

/// Original preparation/environment and exact fixed child until reaped.
/// Blocking readiness/finish/drop belong on the owning blocking turn thread.
/// No supplied child/program/FD, Clone or serde can construct this owner.
#[must_use = "finish exact guest child ownership before handoff"]
pub struct HostGuestWorker {
    prepared: Option<PreparedHostGuest>,
    mode: GuestLaunch,
    work: Option<GuestWork>,
    child: Option<Child>,
    status: Option<ExitStatus>,
    started: bool,
    wait_lost: bool,
    ready_attempted: bool,
    ready: Option<GuestControlReady>,
    call_attempted: bool,
    call: Option<GuestCallOffer>,
    notice_attempted: bool,
    notice: Option<GuestCallNoticeKind>,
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
        self.owner.ready.as_ref()
    }
    pub fn environment(&self) -> Option<&str> {
        self.owner.environment()
    }

    /// Transfer the exact original active turn only after owned direct cleanup.
    /// This is no known-outcome, descendant cleanup, usage or settlement proof.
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

    async fn launch_selected(
        self,
        mode: GuestLaunch,
        deadline: Instant,
    ) -> Result<HostGuestWorker, HostGuestProcessError> {
        let mut owner = HostGuestWorker {
            prepared: Some(self),
            mode,
            work: None,
            child: None,
            status: None,
            started: false,
            wait_lost: false,
            ready_attempted: false,
            ready: None,
            call_attempted: false,
            call: None,
            notice_attempted: false,
            notice: None,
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
        self.clock.check_at(Instant::now())
    }
    fn check_work(&self) -> io::Result<()> {
        self.work.as_ref().ok_or_else(refused)?.check()
    }
    fn close_channel(&mut self) {
        if let Some(prepared) = self.prepared.as_mut() {
            prepared.control.close_channel();
        }
    }
    async fn start(&mut self) -> io::Result<()> {
        if self.prepared().sources.script() != self.mode.script() {
            return Err(refused());
        }
        self.check_deadline()?;
        let frame = match &self.mode {
            GuestLaunch::Preparation => self.prepared().preparation_frame()?,
            GuestLaunch::Broker {
                policy,
                certificate,
            } => self
                .prepared()
                .broker_preparation_frame(policy, certificate)?,
        };
        self.work = Some(GuestWork::create()?);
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
        let configured = Duration::from_millis(self.prepared().config().lifetime_ms());
        self.clock.begin(started, configured, remaining)?;
        let endpoint = self
            .prepared
            .as_mut()
            .ok_or_else(refused)?
            .control
            .worker
            .take()
            .ok_or_else(refused)?;
        let child = Command::new(path)
            .args(["-I", "-B", "-S"])
            .arg(script)
            .current_dir(&work)
            .env_clear()
            .env("PATH", path_environment)
            .env("LANG", "C")
            .env("HOME", &work)
            .env("TMPDIR", &work)
            .stdin(Stdio::from(OwnedFd::from(endpoint)))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()?;
        self.child = Some(child);
        self.started = true;
        self.check_work()?;
        self.prepared().check()?;
        let stream = self
            .prepared
            .as_mut()
            .ok_or_else(refused)?
            .control
            .controller
            .as_mut()
            .ok_or_else(refused)?;
        write_until(stream, &frame, self.clock.readiness_deadline())
    }

    /// Receive readiness once on the exact fixed child channel and original cut.
    /// Data is retained with this owner; it grants no execution or task outcome.
    pub fn receive_ready(&mut self) -> io::Result<&GuestControlReady> {
        let prior = self.ready_attempted;
        self.ready_attempted = true;
        let result = (|| {
            if prior || self.child.is_none() || self.wait_lost {
                return Err(refused());
            }
            self.check_deadline()?;
            self.check_work()?;
            self.prepared().check()?;
            let data = {
                let stream = self
                    .prepared
                    .as_mut()
                    .ok_or_else(refused)?
                    .control
                    .controller
                    .as_mut()
                    .ok_or_else(refused)?;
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
                GuestLaunch::Broker { .. } => self.prepared().parse_broker_readiness(&data)?,
            };
            self.check_work()?;
            self.check_deadline()?;
            Ok(ready)
        })();
        match result {
            Ok(ready) => Ok(self.ready.insert(ready)),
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
        if self.wait_lost {
            return Err(refused());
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
impl Drop for HostGuestWorker {
    fn drop(&mut self) {
        let _ = self.stop_and_wait();
    }
}
