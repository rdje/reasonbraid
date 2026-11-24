//! Original source owner is installed before any awaited launch gate.
use super::*;

struct GuestLaunchAttempt<'worker> {
    worker: &'worker HostGuestWorker,
    armed: bool,
}
impl Drop for GuestLaunchAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.worker.close_channel();
        }
    }
}
struct SourceWaitAttempt<'owner> {
    channel: &'owner ControlChannel,
    close_error: &'owner mut Option<io::Error>,
    armed: bool,
}
impl Drop for SourceWaitAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            if let Err(error) = self.channel.shutdown(Shutdown::Both) {
                *self.close_error = Some(match self.close_error.take() {
                    Some(primary) => crate::node::host_admission::data_control::with_cleanup(
                        primary,
                        Some(error),
                    ),
                    None => error,
                });
            }
        }
    }
}

impl<'worker> PreparedGuestSystemSource<'worker> {
    /// Fixed original source launch; no caller command/config/FD/cut or grant.
    /// The same checked driver is borrowed by the retained system controller.
    pub async fn launch_system_source(
        self,
    ) -> Result<GuestSystemSourceWorker<'worker>, GuestSystemSourceProcessError<'worker>> {
        let mut owner = self.into_source_launch();
        match owner.launch_checked().await {
            Ok(()) => Ok(owner),
            Err(error) => Err(GuestSystemSourceProcessError {
                error,
                owner: Box::new(owner),
            }),
        }
    }

    pub(in crate::node::host_admission::guest_control::process) fn into_source_launch(
        mut self,
    ) -> GuestSystemSourceWorker<'worker> {
        let prior = std::mem::replace(&mut self.launch_attempted, true);
        let ready_cut = self.deadline.min(Instant::now() + MAX_WAIT);
        GuestSystemSourceWorker {
            prepared: Some(self),
            channel: None,
            program: None,
            command: None,
            child: None,
            status: None,
            started: false,
            launch_refused: prior,
            launch_driven: false,
            dispatch_attempted: false,
            grant_attempted: false,
            grant_write_started: false,
            grant_published: false,
            completion_attempted: false,
            completion: None,
            retirement_attempted: false,
            retired: false,
            wait_lost: false,
            close_error: None,
            ready_cut,
            ready_attempted: false,
            ready: None,
        }
    }
}
impl GuestSystemSourceWorker<'_> {
    // The actual owner stays on its controller across both Task awaits. The
    // public consuming launcher uses this identical driver and cleanup path.
    pub(in crate::node::host_admission::guest_control::process) async fn launch_checked(
        &mut self,
    ) -> io::Result<()> {
        let result = self.launch_once().await;
        if result.is_err() {
            self.close();
        }
        result
    }

    async fn launch_once(&mut self) -> io::Result<()> {
        let prior = std::mem::replace(&mut self.launch_driven, true);
        let worker = self.prepared().input.worker;
        let mut guest_attempt = GuestLaunchAttempt {
            worker,
            armed: true,
        };
        if prior || self.launch_refused {
            return Err(refused());
        }
        self.prepared().check()?;
        worker.check_task_source_start().await?;
        self.prepared().check()?;
        self.start()?;
        self.check_live()?;
        receive_source_clock(self.channel.as_ref().ok_or_else(refused)?, self.ready_cut)?;
        // Borrow disjoint original fields: cancellation can close the actual
        // source writer and retain its error without moving the process owner.
        let p = self.prepared.as_ref().ok_or_else(refused)?;
        let program = self.program.as_ref().ok_or_else(refused)?;
        let channel = self.channel.as_ref().ok_or_else(refused)?;
        let mut source_attempt = SourceWaitAttempt {
            channel,
            close_error: &mut self.close_error,
            armed: true,
        };
        worker.check_task_source_start().await?;
        check_live(p, program)?;
        send_preparation(p, program, channel, self.ready_cut)?;
        source_attempt.armed = false;
        guest_attempt.armed = false;
        Ok(())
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
}

pub(super) fn check_live(
    p: &PreparedGuestSystemSource<'_>,
    program: &WorkerProgram,
) -> io::Result<()> {
    p.input.check_binding()?;
    p.files.check()?;
    remaining_ms(p.deadline, Instant::now())?;
    program.check()
}
fn send_preparation(
    p: &PreparedGuestSystemSource<'_>,
    program: &WorkerProgram,
    channel: &ControlChannel,
    ready_cut: Instant,
) -> io::Result<()> {
    check_live(p, program)?;
    let policy = p.input.worker.mode.system_policy().ok_or_else(refused)?;
    let config = source_config(policy, p.input.offer, p.deadline, Instant::now())?;
    let frame = super::super::frame::source_frame(&config, p.input.offer, p.hold())?;
    channel.write_startup(&frame, ready_cut)?;
    check_live(p, program)
}
