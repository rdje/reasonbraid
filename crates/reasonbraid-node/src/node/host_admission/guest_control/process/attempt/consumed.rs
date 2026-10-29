//! Actual stopped source proof, never a constructor from copied completion data.
use super::*;
use crate::HostCallEvent;

struct PublicationAttempt<'turn> {
    worker: &'turn HostGuestWorker,
    armed: bool,
}
impl Drop for PublicationAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.worker.close_channel();
        }
    }
}

impl<'a, 'turn> KnownSource<'a, 'turn> {
    pub(super) fn from_controller(controller: &'a GuestSourceCall<'turn>) -> io::Result<Self> {
        let GuestSourceCallCustody::FactRecorded { owner, prior: None } = &controller.custody
        else {
            return Err(refused());
        };
        let state = controller.state.ok_or_else(refused)?;
        if !owner.was_started()
            || !owner.exit_status().is_some_and(|status| status.success())
            || owner.completion().is_none()
            || !owner
                .resolved_fact()
                .is_some_and(|fact| matches!(fact.event, HostCallEvent::Completed { .. }))
        {
            return Err(refused());
        }
        let proof = Self {
            controller,
            stopped: owner,
            state,
        };
        proof.check()?;
        Ok(proof)
    }
}

impl GuestSourceCall<'_> {
    /// Publish source-consumed only from this controller's actual stopped,
    /// known Completed owner with no prior IO error. Custody stays in place
    /// through bounded native IO; this sends lifecycle data, not usage or a
    /// fresh permission. Only full successful publication advances the original
    /// slot. No reset, retry or constructor from phase/fact labels is offered.
    ///
    /// Wrong-order calls preserve their phase without work. A recorded but
    /// unknown/unused/failed source, earlier IO error or publication failure
    /// retains actual custody/error and cancels original control. The owning
    /// blocking turn thread must consume the call and root cleanup explicitly.
    pub fn publish_source_consumed(&mut self) -> GuestSourceCallPhase {
        if !matches!(&self.custody, GuestSourceCallCustody::FactRecorded { .. })
            || !matches!(&self.consumption, SourceConsumption::NotAttempted)
        {
            return self.phase();
        }
        let mut attempt = PublicationAttempt {
            worker: self.worker,
            armed: true,
        };
        self.consumption = SourceConsumption::Publishing;
        let result = (|| {
            let proof = KnownSource::from_controller(self)?;
            proof.worker().publish_consumed_source(&proof)
        })();
        self.consumption = match result {
            Ok(()) => {
                attempt.armed = false;
                SourceConsumption::Published
            }
            Err(error) => SourceConsumption::Failed(error),
        };
        self.phase()
    }

    /// First actual consumption/publication error; prior source IO errors remain
    /// with the original stopped custody. Inspection grants no retry or refund.
    pub fn source_consumption_error(&self) -> Option<&io::Error> {
        match &self.consumption {
            SourceConsumption::Failed(error) => Some(error),
            _ => None,
        }
    }
}
