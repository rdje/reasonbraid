//! Original system input/request/fixed-source preparation; no child or grant.
use super::*;
use crate::node::host_admission::control::{HostSystemSourceConfig, WorkerFiles};

mod child;
mod frame;
pub use child::{
    GuestSystemSourceProcessError, GuestSystemSourceReady, GuestSystemSourceWorker,
    StoppedGuestSystemSource,
};

struct PreparationAttempt<'worker> {
    worker: &'worker HostGuestWorker,
    armed: bool,
}
impl Drop for PreparationAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.worker.close_channel();
        }
    }
}

/// Original input and protected staged Task request/source/work, not a launch
/// permit. Profile path/config are retained policy DATA; no key/runtime opens.
#[must_use = "retain original system preparation and pending hold through resolution"]
pub struct PreparedGuestSystemSource<'worker> {
    input: GuestSystemProducerInput<'worker>,
    config: HostSystemSourceConfig,
    files: WorkerFiles,
    deadline: Instant,
    launch_attempted: bool,
}
impl std::fmt::Debug for PreparedGuestSystemSource<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedGuestSystemSource { private original system preparation }")
    }
}
impl<'worker> PreparedGuestSystemSource<'worker> {
    pub fn hold(&self) -> &HostCallHold {
        self.input.hold()
    }

    /// Preparation-time DATA only; the private absolute cut keeps elapsing.
    pub fn config(&self) -> &HostSystemSourceConfig {
        &self.config
    }

    pub fn check(&self) -> io::Result<()> {
        self.input.check()?;
        self.files.check()?;
        remaining_ms(self.deadline, Instant::now()).map(|_| ())
    }

    /// Recover the same unlaunched input with its preparation attempt spent.
    /// This creates no retry, refund, replacement call or cleanup fact.
    pub fn into_input(self) -> GuestSystemProducerInput<'worker> {
        self.input
    }
}

impl<'worker> GuestSystemProducerInput<'worker> {
    /// Prepare the fixed system source and original staged Task request. The
    /// once claim precedes all awaits/opens; fresh actual Task admission and
    /// source/context/time checks surround preparation. No caller config,
    /// profile/work/labels/FD or renewed lifetime is accepted. A refusal retains
    /// this exact input/hold/endpoint; cancellation closes original control.
    pub async fn prepare_system_source(
        mut self,
    ) -> Result<PreparedGuestSystemSource<'worker>, GuestSystemProducerInputError<'worker>> {
        let started = Instant::now();
        let prior = std::mem::replace(&mut self.preparation_attempted, true);
        let mut attempt = PreparationAttempt {
            worker: self.worker,
            armed: true,
        };
        let result = async {
            if prior {
                return Err(refused());
            }
            self.check()?;
            self.worker.check_task_source_start().await?;
            let policy = self.worker.mode.system_policy().ok_or_else(refused)?;
            let deadline = preparation_deadline(
                started,
                self.worker.clock.work_deadline()?,
                policy.lifetime_ms(),
            )?;
            let mut files = WorkerFiles::system_source(self.offer.work())?;
            let task = self
                .worker
                .prepared()
                .control
                .task_run()
                .ok_or_else(refused)?;
            files.bind_system_task_request(
                self.offer,
                self.hold().maximum.request_bytes(),
                task,
            )?;
            self.worker.check_task_source_start().await?;
            self.check()?;
            files.check()?;
            let config = source_config(policy, self.offer, deadline, Instant::now())?;
            frame::check_data(&config, self.offer, self.hold())?;
            Ok((config, files, deadline))
        }
        .await;
        match result {
            Ok((config, files, deadline)) => {
                attempt.armed = false;
                Ok(PreparedGuestSystemSource {
                    input: self,
                    config,
                    files,
                    deadline,
                    launch_attempted: false,
                })
            }
            Err(error) => Err(GuestSystemProducerInputError {
                error,
                owner: Box::new(self),
            }),
        }
    }
}

fn preparation_deadline(started: Instant, work: Instant, lifetime_ms: u64) -> io::Result<Instant> {
    if !(1..=30000).contains(&lifetime_ms) {
        return Err(refused());
    }
    Ok(work.min(
        started
            .checked_add(Duration::from_millis(lifetime_ms))
            .ok_or_else(refused)?,
    ))
}

fn remaining_ms(deadline: Instant, now: Instant) -> io::Result<u64> {
    let millis = deadline.saturating_duration_since(now).as_millis();
    if !(1..=30000).contains(&millis) {
        return Err(refused());
    }
    u64::try_from(millis).map_err(|_| refused())
}

fn source_config(
    policy: &HostGuestSystemCallPolicy,
    offer: &GuestSystemCallOffer,
    deadline: Instant,
    now: Instant,
) -> io::Result<HostSystemSourceConfig> {
    HostSystemSourceConfig::new(
        policy.provider_profile(),
        offer.work(),
        remaining_ms(deadline, now)?,
    )
}
