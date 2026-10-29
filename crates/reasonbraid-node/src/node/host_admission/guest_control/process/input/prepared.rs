//! Original input held intact during fixed source preparation; no child/grant.
use super::*;
use crate::node::host_admission::control::{HostFixtureConfig, WorkerFiles};

mod frame;
mod launch;
pub use launch::GuestSourceLaunchError;
pub(in crate::node::host_admission) use launch::SourceFixtureBinding;

/// Original input and read-only fixed source/work custody, not execution authority.
/// No caller paths, descriptors, command, copied offer or renewed deadline enter.
/// The original worker remains borrowed through this owner and every error.
#[must_use = "retain original source input and call until launch or resolution"]
pub struct PreparedGuestSourceFixture<'turn> {
    input: GuestProducerInput<'turn>,
    config: HostFixtureConfig,
    files: WorkerFiles,
    deadline: Instant,
    launch_attempted: bool,
}
impl std::fmt::Debug for PreparedGuestSourceFixture<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedGuestSourceFixture { private original-input sources }")
    }
}
impl<'turn> PreparedGuestSourceFixture<'turn> {
    pub fn hold(&self) -> &HostCallHold {
        self.input.hold()
    }

    /// Host-derived data at preparation time, never a fresh launch lifetime.
    /// The private absolute cut continues to elapse while this view is retained.
    pub fn config(&self) -> &HostFixtureConfig {
        &self.config
    }

    /// Inspect original input/source/work and remaining whole milliseconds.
    /// This performs no admission, descriptor transfer, runtime query or grant.
    pub fn check(&self) -> io::Result<()> {
        self.input.check()?;
        self.files.check()?;
        remaining_ms(self.deadline, Instant::now()).map(|_| ())
    }

    /// Recover the same unlaunched input. The preparation attempt remains spent;
    /// this authorizes no retry, refund, cleanup fact or new reservation.
    pub fn into_input(self) -> GuestProducerInput<'turn> {
        self.input
    }
}

impl<'turn> GuestProducerInput<'turn> {
    /// Prepare only the fixed source fixture using original host policy/call.
    /// Claim before checks/opens; failures cancel original control and return
    /// this exact input, including its pending call and any moved endpoint.
    pub fn prepare_fixture(
        mut self,
    ) -> Result<PreparedGuestSourceFixture<'turn>, GuestProducerInputError<'turn>> {
        let started = Instant::now();
        let prior = std::mem::replace(&mut self.fixture_attempted, true);
        let result = (|| {
            if prior {
                return Err(refused());
            }
            self.check()?;
            let policy = self.worker.mode.broker_policy().ok_or_else(refused)?;
            let offer = self.offer.ok_or_else(refused)?;
            let deadline = preparation_deadline(
                started,
                self.worker.clock.work_deadline()?,
                policy.lifetime_ms(),
            )?;
            let mut files = WorkerFiles::source_fixture(offer.work())?;
            if self.worker.turn().task_command.is_some() {
                let task = self
                    .worker
                    .prepared()
                    .control
                    .task_run()
                    .ok_or_else(refused)?;
                files.bind_task_request(offer, self.hold().maximum.request_bytes(), task)?;
            }
            self.check()?;
            let config = source_config(policy, offer, deadline, Instant::now())?;
            config.check_hold(self.hold())?;
            Ok((config, files, deadline))
        })();
        match result {
            Ok((config, files, deadline)) => Ok(PreparedGuestSourceFixture {
                input: self,
                config,
                files,
                deadline,
                launch_attempted: false,
            }),
            Err(error) => {
                self.worker.close_channel();
                Err(GuestProducerInputError {
                    error,
                    owner: Box::new(self),
                })
            }
        }
    }
}

fn preparation_deadline(started: Instant, work: Instant, lifetime_ms: u64) -> io::Result<Instant> {
    if !(1..=30000).contains(&lifetime_ms) {
        return Err(refused());
    }
    let configured = started
        .checked_add(Duration::from_millis(lifetime_ms))
        .ok_or_else(refused)?;
    Ok(work.min(configured))
}

fn remaining_ms(deadline: Instant, now: Instant) -> io::Result<u64> {
    let millis = deadline.saturating_duration_since(now).as_millis();
    if !(1..=30000).contains(&millis) {
        return Err(refused());
    }
    u64::try_from(millis).map_err(|_| refused())
}

fn source_config(
    policy: &HostGuestCallPolicy,
    offer: &GuestCallOffer,
    deadline: Instant,
    now: Instant,
) -> io::Result<HostFixtureConfig> {
    if !(1..=i64::MAX as u64).contains(&offer.sequence()) {
        return Err(refused());
    }
    HostFixtureConfig::new(
        policy.provider_profile(),
        offer.work(),
        policy.fixture_port(),
        remaining_ms(deadline, now)?,
    )
}

#[cfg(test)]
mod tests;
