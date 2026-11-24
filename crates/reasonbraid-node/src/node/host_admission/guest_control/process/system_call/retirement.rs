//! Actual completed-source retirement, distinct from the controller's abort.
use super::*;

impl GuestSystemSourceCall<'_> {
    /// Join only this actual CompletionReceived producer while preserving its
    /// guest on success. No fact or source-consumed message is published here.
    /// Wrong-stage/repeated controller calls stay inert. Actual cleanup failure
    /// keeps its source/error in FinishFailed and aborts original guest control.
    pub fn retire_checked(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(
            &self.custody,
            GuestSystemSourceCallCustody::CompletionReceived(_)
        ) {
            return self.phase();
        }
        let previous = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::CompletionReceived(owner) = previous else {
            unreachable!("actual completed source checked without await")
        };
        self.custody = match (*owner).retire_checked() {
            Ok(owner) => GuestSystemSourceCallCustody::Stopped {
                owner: Box::new(owner),
                prior: None,
            },
            Err(error) => GuestSystemSourceCallCustody::FinishFailed {
                error: Box::new(error),
                prior: None,
            },
        };
        self.phase()
    }

    /// Original cleanup DATA only, never known-source or next-slot authority.
    pub fn source_retired(&self) -> bool {
        match &self.custody {
            GuestSystemSourceCallCustody::Stopped { owner, .. }
            | GuestSystemSourceCallCustody::RecordingFact { owner, .. }
            | GuestSystemSourceCallCustody::FactRecorded { owner, .. }
            | GuestSystemSourceCallCustody::FactRecordFailed { owner, .. }
            | GuestSystemSourceCallCustody::SourceConsumptionFailed { owner, .. } => {
                owner.source_retired()
            }
            GuestSystemSourceCallCustody::FinishFailed { error, .. } => error.source_retired(),
            _ => false,
        }
    }
}
