//! Bound uncertainty while actual guest/call/producer ownership remains live.
use super::*;
use crate::HostBudgetError;

/// Borrow the original worker/Root while recording unresolved work or cleanup.
/// No new calls, known outcome, final duration, cleanup or local release is
/// exposed. This does not replace actual producer or pending-child owners.
#[must_use = "retain original process owners through unresolved cleanup"]
pub struct GuestTurnUncertainty<'guest> {
    worker: &'guest HostGuestWorker,
}
impl std::fmt::Debug for GuestTurnUncertainty<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestTurnUncertainty { borrowed original root custody }")
    }
}
impl GuestTurnUncertainty<'_> {
    /// Consumed original durable uncertainty write/read, not current outcome,
    /// cleanup, refund or permission to resume work.
    pub fn recorded(&self) -> bool {
        self.worker
            .uncertainty
            .get()
            .is_some_and(UncertaintyIntent::recorded)
    }

    /// Close bound admission, then record original outcome_unknown. Failure or
    /// cancellation keeps the first intent and actual process/call loans held.
    /// Reborrow/retry uses the exact same original reason/time and transactions.
    pub async fn record(&self) -> Result<(), HostBudgetError> {
        self.worker
            .uncertainty
            .get()
            .ok_or(HostBudgetError::Refused(
                "original guest uncertainty intent missing",
            ))?
            .record(self.worker.turn())
            .await
    }
}

impl HostGuestWorker {
    /// Freeze the first bounded diagnostic/time before I/O and request guest
    /// cancellation. Actual producer/pending cleanup stays with its own owner.
    /// Unlike consuming Root uncertainty, this works while those loans remain.
    pub fn prepare_uncertainty(
        &self,
        reason: String,
    ) -> Result<GuestTurnUncertainty<'_>, HostBudgetError> {
        let intent = UncertaintyIntent::new(reason)?;
        self.uncertainty
            .set(intent)
            .map_err(|_| HostBudgetError::Refused("original guest uncertainty already prepared"))?;
        self.close_channel();
        Ok(GuestTurnUncertainty { worker: self })
    }

    /// Reborrow only the first actual intent; accepts no replacement diagnostic,
    /// timestamp, root snapshot, process handle or copied admission data.
    pub fn uncertainty(&self) -> Option<GuestTurnUncertainty<'_>> {
        self.uncertainty
            .get()
            .map(|_| GuestTurnUncertainty { worker: self })
    }
}
