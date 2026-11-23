//! Fixed launch transfers actual pending/input custody only after pair allocation.
use super::*;
use crate::node::host_admission::control::{
    HostCallControl, HostControlReady, HostFixtureProcessError, HostFixtureWorker,
    PreparedHostFixture, MAX_WAIT,
};

/// Failure retains either untouched original preparation or actual process owner.
/// Neither variant grants retry, a fresh deadline, unused-work proof or refund.
#[derive(Debug)]
pub enum GuestSourceLaunchError<'turn> {
    BeforeLaunch(io::Error, Box<PreparedGuestSourceFixture<'turn>>),
    Process(HostFixtureProcessError<'turn>),
}
impl std::fmt::Display for GuestSourceLaunchError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BeforeLaunch(error, _) => write!(f, "source fixture launch refused: {error}"),
            Self::Process(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for GuestSourceLaunchError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::BeforeLaunch(error, _) => Some(error),
            Self::Process(error) => std::error::Error::source(error),
        }
    }
}

// Private proof is the actual borrowed worker/call, not copied labels. Pending
// moves into HostCallControl; this loan stays through child cleanup/resolution.
pub(in crate::node::host_admission) struct SourceFixtureBinding<'turn> {
    worker: &'turn HostGuestWorker,
    state: &'turn GuestCallState,
    offer: &'turn GuestCallOffer,
    endpoint: Option<GuestSourceProducer>,
    deadline: Instant,
}
impl SourceFixtureBinding<'_> {
    pub(in crate::node::host_admission) async fn guard_context_wait(
        &self,
        wait: impl std::future::Future<Output = io::Result<()>>,
    ) -> io::Result<()> {
        self.worker
            .prepared()
            .control
            .guard_context_wait(wait)
            .await
    }
    pub(in crate::node::host_admission) fn check_original(
        &self,
        worker: &HostGuestWorker,
        offer: &GuestCallOffer,
        control: &HostCallControl<'_>,
    ) -> io::Result<()> {
        if !std::ptr::eq(self.worker, worker) || !std::ptr::eq(self.offer, offer) {
            return Err(refused());
        }
        self.check_custody(control)
    }

    pub(in crate::node::host_admission) fn deadline(&self) -> Instant {
        self.deadline
    }

    pub(in crate::node::host_admission) fn check_custody(
        &self,
        control: &HostCallControl<'_>,
    ) -> io::Result<()> {
        let policy = self.worker.mode.broker_policy().ok_or_else(refused)?;
        self.worker.require_call_state(self.state)?;
        if !matches!(
            &self.worker.mode,
            GuestLaunch::SourceBroker { .. } | GuestLaunch::SerialBroker { .. }
        ) || !std::ptr::eq(control.bound_turn(), self.worker.turn())
            || !self
                .state
                .offer
                .get()
                .is_some_and(|offer| std::ptr::eq(offer, self.offer))
            || self.worker.ready.get().is_none()
            || self.worker.child.is_none()
            || self.worker.wait_lost
            || control.hold().scope_id != self.offer.scope_id()
            || control.hold().maximum != policy.maximum()
        {
            return Err(refused());
        }
        if let Some(endpoint) = &self.endpoint {
            endpoint.check()?;
        }
        self.worker.check_source_custody()
    }

    pub(in crate::node::host_admission) fn check_live(
        &self,
        control: &HostCallControl<'_>,
    ) -> io::Result<()> {
        self.check_custody(control)?;
        self.worker.check_call_sources()?;
        remaining_ms(self.deadline, Instant::now()).map(|_| ())
    }

    pub(in crate::node::host_admission) fn check_prepared(
        &self,
        control: &HostCallControl<'_>,
    ) -> io::Result<()> {
        if self.endpoint.is_none() {
            return Err(refused());
        }
        self.check_live(control)
    }

    pub(in crate::node::host_admission) fn check_ready(
        &self,
        ready: &HostControlReady,
    ) -> io::Result<()> {
        if ready.request_bytes() != self.offer.request_bytes()
            || ready.output_tokens() != self.offer.output_tokens()
        {
            return Err(refused());
        }
        Ok(())
    }

    pub(in crate::node::host_admission) fn take_endpoint(
        &mut self,
    ) -> io::Result<(std::process::Stdio, std::process::Stdio)> {
        Ok(self.endpoint.take().ok_or_else(refused)?.into_stdio())
    }

    pub(in crate::node::host_admission) fn frame(
        &self,
        control: &HostCallControl<'_>,
    ) -> io::Result<(HostFixtureConfig, Vec<u8>)> {
        self.check_live(control)?;
        let policy = self.worker.mode.broker_policy().ok_or_else(refused)?;
        let config = source_config(policy, self.offer, self.deadline, Instant::now())?;
        let frame = super::frame::source_frame(&config, self.offer, control.hold())?;
        self.check_live(control)?;
        Ok((config, frame))
    }
}

impl<'turn> PreparedGuestSourceFixture<'turn> {
    /// Launch the fixed source worker under retained original time and custody.
    /// No caller descriptor, program, labels or replacement deadline enter.
    /// This blocks for process setup; readiness/grant/completion remain explicit.
    pub fn launch(mut self) -> Result<HostFixtureWorker<'turn>, GuestSourceLaunchError<'turn>> {
        let prior = std::mem::replace(&mut self.launch_attempted, true);
        if prior || self.input.worker.turn().task_command.is_some() {
            self.input.worker.close_channel();
            let error = if prior {
                refused()
            } else {
                io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "original task source requires checked launch",
                )
            };
            return Err(GuestSourceLaunchError::BeforeLaunch(error, Box::new(self)));
        }
        self.launch_claimed()
    }

    // Called only on the actual preparation retained in its controller before
    // awaiting SQL. Cancellation consumes the claim without moving that owner.
    pub(in crate::node::host_admission::guest_control::process) async fn check_task_launch(
        &mut self,
    ) -> io::Result<()> {
        let prior = std::mem::replace(&mut self.launch_attempted, true);
        if prior || self.input.worker.turn().task_command.is_none() {
            return Err(refused());
        }
        self.check()?;
        self.input.worker.check_task_source_start().await?;
        self.check()
    }

    pub(in crate::node::host_admission::guest_control::process) fn launch_claimed(
        self,
    ) -> Result<HostFixtureWorker<'turn>, GuestSourceLaunchError<'turn>> {
        let result = (|| {
            if !self.launch_attempted {
                return Err(refused());
            }
            self.check()?;
            let policy = self.input.worker.mode.broker_policy().ok_or_else(refused)?;
            let offer = self.input.offer.ok_or_else(refused)?;
            let config = source_config(policy, offer, self.deadline, Instant::now())?;
            // Keep actual input whole until allocation and recheck both succeed.
            let pair = crate::node::host_admission::data_control::NodePipeControl::create()?;
            self.check()?;
            Ok((config, pair))
        })();
        let (config, pair) = match result {
            Ok(prepared) => prepared,
            Err(error) => {
                self.input.worker.close_channel();
                return Err(GuestSourceLaunchError::BeforeLaunch(error, Box::new(self)));
            }
        };
        let Self {
            input,
            files,
            deadline,
            ..
        } = self;
        let GuestProducerInput {
            worker,
            pending,
            endpoint,
            state,
            offer,
            ..
        } = input;
        let source = SourceFixtureBinding {
            worker,
            state: state
                .expect("original Call context retained before source transfer without await"),
            offer: offer.expect("original offer checked before input transfer without await"),
            endpoint,
            deadline,
        };
        let prepared = PreparedHostFixture {
            control: HostCallControl::from_pending_pipes(pending, pair),
            config,
            files,
            source: Some(source),
        };
        prepared
            .launch(deadline.min(Instant::now() + MAX_WAIT))
            .map_err(GuestSourceLaunchError::Process)
    }
}
