//! Original fixed system producer process/control, with no Dispatch API.
use super::*;
use crate::node::host_admission::control::{receive_source_clock, WorkerProgram, MAX_WAIT};
use std::net::Shutdown;

mod ready;
pub use ready::GuestSystemSourceReady;

/// Actual original preparation/hold and fixed child until direct cleanup. No
/// caller process/FD/command, fixture conversion, Clone or serde constructs it.
#[must_use = "finish original system source child before releasing its input"]
pub struct GuestSystemSourceWorker<'worker> {
    prepared: Option<PreparedGuestSystemSource<'worker>>,
    channel: Option<ControlChannel>,
    program: Option<WorkerProgram>,
    command: Option<Command>,
    child: Option<Child>,
    status: Option<ExitStatus>,
    started: bool,
    wait_lost: bool,
    close_error: Option<io::Error>,
    ready_cut: Instant,
    ready_attempted: bool,
    ready: Option<GuestSystemSourceReady>,
}
impl std::fmt::Debug for GuestSystemSourceWorker<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemSourceWorker { private original source child }")
    }
}

#[derive(Debug)]
pub struct GuestSystemSourceProcessError<'worker> {
    error: io::Error,
    owner: Box<GuestSystemSourceWorker<'worker>>,
}
impl<'worker> GuestSystemSourceProcessError<'worker> {
    pub fn into_parts(self) -> (io::Error, GuestSystemSourceWorker<'worker>) {
        (self.error, *self.owner)
    }
}
impl std::fmt::Display for GuestSystemSourceProcessError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "original system source process refused: {}", self.error)
    }
}
impl std::error::Error for GuestSystemSourceProcessError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Joined direct-child custody; status/readiness supplies no unused/usage/refund
/// or source-consumed proof. Original pending hold remains conservative.
#[must_use = "retain original stopped system source through resolution"]
pub struct StoppedGuestSystemSource<'worker> {
    owner: GuestSystemSourceWorker<'worker>,
}
impl std::fmt::Debug for StoppedGuestSystemSource<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StoppedGuestSystemSource { private original source custody }")
    }
}
impl<'worker> StoppedGuestSystemSource<'worker> {
    pub fn hold(&self) -> &HostCallHold {
        self.owner.hold()
    }
    pub fn was_started(&self) -> bool {
        self.owner.started
    }
    pub fn exit_status(&self) -> Option<ExitStatus> {
        self.owner.status
    }
    pub fn readiness(&self) -> Option<&GuestSystemSourceReady> {
        self.owner.ready.as_ref()
    }
    /// Return exact unlaunched/retired input DATA after direct cleanup. Its
    /// moved endpoint and spent preparation/launch claims never permit retry.
    pub fn into_input(mut self) -> GuestSystemProducerInput<'worker> {
        self.owner
            .prepared
            .take()
            .expect("original preparation retained through cleanup")
            .into_input()
    }
}

impl<'worker> PreparedGuestSystemSource<'worker> {
    /// Launch only the fixed no-argument system source with the original slot's
    /// actual endpoints. Fresh Task admission surrounds the causal source clock
    /// before publishing shortened preparation. No caller cut/FD/config/command
    /// or provider Dispatch enters. Failures retain actual builder/child/input;
    /// dropping a canceled launch closes both original controls and joins.
    pub async fn launch_system_source(
        mut self,
    ) -> Result<GuestSystemSourceWorker<'worker>, GuestSystemSourceProcessError<'worker>> {
        let prior = std::mem::replace(&mut self.launch_attempted, true);
        let ready_cut = self.deadline.min(Instant::now() + MAX_WAIT);
        let mut owner = GuestSystemSourceWorker {
            prepared: Some(self),
            channel: None,
            program: None,
            command: None,
            child: None,
            status: None,
            started: false,
            wait_lost: false,
            close_error: None,
            ready_cut,
            ready_attempted: false,
            ready: None,
        };
        let result = async {
            if prior {
                return Err(refused());
            }
            owner.prepared().check()?;
            owner
                .prepared()
                .input
                .worker
                .check_task_source_start()
                .await?;
            owner.prepared().check()?;
            owner.start()?;
            owner.check_live()?;
            receive_source_clock(owner.channel.as_ref().ok_or_else(refused)?, owner.ready_cut)?;
            owner
                .prepared()
                .input
                .worker
                .check_task_source_start()
                .await?;
            owner.check_live()?;
            owner.send_preparation()
        }
        .await;
        match result {
            Ok(()) => Ok(owner),
            Err(error) => {
                owner.close();
                Err(GuestSystemSourceProcessError {
                    error,
                    owner: Box::new(owner),
                })
            }
        }
    }
}

impl<'worker> GuestSystemSourceWorker<'worker> {
    fn prepared(&self) -> &PreparedGuestSystemSource<'worker> {
        self.prepared
            .as_ref()
            .expect("original system preparation retained")
    }
    pub fn hold(&self) -> &HostCallHold {
        self.prepared().hold()
    }
    pub fn readiness(&self) -> Option<&GuestSystemSourceReady> {
        self.ready.as_ref()
    }

    fn check_live(&self) -> io::Result<()> {
        let p = self.prepared();
        p.input.check_binding()?;
        p.files.check()?;
        remaining_ms(p.deadline, Instant::now())?;
        self.program.as_ref().ok_or_else(refused)?.check()
    }

    fn start(&mut self) -> io::Result<()> {
        self.prepared().check()?;
        remaining_ms(self.ready_cut, Instant::now())?;
        self.prepared
            .as_mut()
            .ok_or_else(refused)?
            .files
            .prepare_cache()?;
        self.program = Some(WorkerProgram::find()?);
        let root = reasonbraid_core::repository_root()?;
        let work = root.join(self.prepared().config.work());
        let script = root.join("scripts").join(self.prepared().files.script());
        let program = self.program.as_ref().ok_or_else(refused)?;
        program.check()?;
        let mut command = Command::new(&program.path);
        command
            .args(["-I", "-B", "-S", "-X"])
            .arg(self.prepared().files.cache_argument()?)
            .arg(script)
            .current_dir(&work)
            .env_clear()
            .env("PATH", &program.path_environment)
            .env("LANG", "C")
            .env("HOME", &work)
            .env("TMPDIR", &work)
            .process_group(0);
        // Install builder/pipe owners before moving any actual slot endpoint.
        self.command = Some(command);
        self.channel = Some(ControlChannel::pipes()?);
        let stdin = self
            .channel
            .as_mut()
            .ok_or_else(refused)?
            .take_pipe_stdin()?;
        self.command.as_mut().ok_or_else(refused)?.stdin(stdin);
        let endpoint = self
            .prepared
            .as_mut()
            .ok_or_else(refused)?
            .input
            .endpoint
            .take()
            .ok_or_else(refused)?;
        let (bridge, reply) = endpoint.into_stdio();
        self.command
            .as_mut()
            .ok_or_else(refused)?
            .stdout(bridge)
            .stderr(reply);
        self.check_live()?;
        spawn_command(&mut self.command, &mut self.child)?;
        self.started = true;
        self.channel
            .as_mut()
            .ok_or_else(refused)?
            .publish_bootstrap(self.ready_cut)?;
        self.check_live()
    }

    fn send_preparation(&self) -> io::Result<()> {
        self.check_live()?;
        let p = self.prepared();
        let policy = p.input.worker.mode.system_policy().ok_or_else(refused)?;
        let config = source_config(policy, p.input.offer, p.deadline, Instant::now())?;
        let frame = super::frame::source_frame(&config, p.input.offer, p.hold())?;
        self.channel
            .as_ref()
            .ok_or_else(refused)?
            .write_startup(&frame, self.ready_cut)?;
        self.check_live()
    }

    fn close(&mut self) {
        if let Some(channel) = self.channel.as_ref() {
            if let Err(error) = channel.shutdown(Shutdown::Both) {
                self.close_error = Some(match self.close_error.take() {
                    Some(primary) => crate::node::host_admission::data_control::with_cleanup(
                        primary,
                        Some(error),
                    ),
                    None => error,
                });
            }
        }
        if let Some(p) = self.prepared.as_ref() {
            p.input.worker.close_channel();
        }
    }

    pub fn finish(
        mut self,
    ) -> Result<StoppedGuestSystemSource<'worker>, GuestSystemSourceProcessError<'worker>> {
        match self.stop_and_wait() {
            Ok(()) => Ok(StoppedGuestSystemSource { owner: self }),
            Err(error) => Err(GuestSystemSourceProcessError {
                error,
                owner: Box::new(self),
            }),
        }
    }

    fn stop_and_wait(&mut self) -> io::Result<()> {
        self.close();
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
                        return Err(crate::node::host_admission::data_control::with_cleanup(
                            error,
                            self.close_error.take(),
                        ));
                    }
                }
            }
        }
        self.command.take();
        self.channel.take();
        self.close_error.take().map_or(Ok(()), Err)
    }
}
impl Drop for GuestSystemSourceWorker<'_> {
    fn drop(&mut self) {
        let _ = self.stop_and_wait();
    }
}
