//! Actual system Task sources and launcher; no fixture preparation conversion.
use super::*;

pub(in crate::guest_adapter) fn prepare_system_task_guest_owned(
    task: ActiveGuestTask,
    guest: crate::HostGuestConfig,
    policy: crate::HostGuestSystemCallPolicy,
    runtime: &tokio::runtime::Runtime,
    deadline: Instant,
) -> Result<HostGuestWorker, Box<GuestTaskPreparationResult>> {
    let sources = match guest.prepare_system_task_broker_sources() {
        Ok(sources) => sources,
        Err(error) => return Err(Box::new(active_refusal(task, error))),
    };
    let control = task.prepare_guest_control().map_err(|error| {
        Box::new(GuestTaskPreparationResult {
            custody: GuestTaskPreparationCustody::Control(error),
            first_error: None,
        })
    })?;
    let prepared = control
        .prepare_system_task_worker(sources)
        .map_err(|error| {
            Box::new(GuestTaskPreparationResult {
                custody: GuestTaskPreparationCustody::Preparation(error),
                first_error: None,
            })
        })?;
    runtime
        .block_on(prepared.launch_system_task_broker(policy, deadline))
        .map_err(|error| {
            Box::new(GuestTaskPreparationResult {
                custody: GuestTaskPreparationCustody::Process(error),
                first_error: None,
            })
        })
}
