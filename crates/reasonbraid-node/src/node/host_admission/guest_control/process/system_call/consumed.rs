//! Once lifecycle publication from an actual known original system source.
use super::*;

struct PublicationAttempt<'worker> {
    worker: &'worker HostGuestWorker,
    armed: bool,
}
impl Drop for PublicationAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.worker.close_channel();
        }
    }
}

impl GuestSystemSourceCall<'_> {
    /// Publish once from the actual retired/Completed source and original slot.
    /// No caller labels/counts/facts/cut enter. Full write plus final source/cut
    /// checks advance only this guarded slot; fresh Node budgets/admission still
    /// govern every later call. Failure keeps source/error and aborts the guest.
    pub fn publish_source_consumed(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(
            &self.custody,
            GuestSystemSourceCallCustody::FactRecorded { .. }
        ) || !matches!(&self.consumption, SystemSourceConsumption::NotAttempted)
        {
            return self.phase();
        }
        let mut attempt = PublicationAttempt {
            worker: self.worker,
            armed: true,
        };
        self.consumption = SystemSourceConsumption::Publishing;
        let result = (|| {
            let proof = KnownSystemSource::from_controller(self)?;
            proof.worker().publish_consumed_system_source(&proof)
        })();
        self.consumption = match result {
            Ok(()) => {
                attempt.armed = false;
                SystemSourceConsumption::Published
            }
            Err(error) => SystemSourceConsumption::Failed(error),
        };
        self.phase()
    }

    /// First original publication/validation cause; no retry or unused proof.
    pub fn source_consumption_error(&self) -> Option<&io::Error> {
        match &self.consumption {
            SystemSourceConsumption::Failed(error) => Some(error),
            _ => None,
        }
    }
}
