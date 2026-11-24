//! Metadata resolution retains exact original stopped evidence, not new work.
use super::*;
use crate::{HostBudgetError, HostCallFact};

impl GuestSystemSourceCall<'_> {
    /// Prepare an explicit metadata-only retry from the actual failed stopped
    /// owner. The caller receives the original storage error synchronously and
    /// must retain it outside the next `record_fact` future. Frozen evidence/time
    /// stays with the same owner in RecordingFact; no producer, grant, clock or
    /// native wait is reset. Every other state is unchanged.
    #[must_use = "retain the original storage error before awaiting metadata retry"]
    pub fn prepare_fact_retry(&mut self) -> Option<HostBudgetError> {
        if !matches!(
            &self.custody,
            GuestSystemSourceCallCustody::FactRecordFailed { .. }
        ) {
            return None;
        }
        let previous = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::FactRecordFailed {
            error,
            owner,
            prior,
        } = previous
        else {
            unreachable!("actual failed metadata owner checked without await")
        };
        self.custody = GuestSystemSourceCallCustody::RecordingFact { owner, prior };
        Some(error)
    }

    /// Record the original stopped call with no caller usage/receipt/reason.
    /// The actual stopped owner stays in this controller during storage await;
    /// cancellation leaves its frozen evidence/time available for the same
    /// metadata retry. Storage failure retains the actual error and owner for
    /// explicit into_custody recovery, never silently overwriting an old cause.
    pub async fn record_fact(&mut self) -> GuestSystemSourceCallPhase {
        if matches!(&self.custody, GuestSystemSourceCallCustody::Stopped { .. }) {
            let previous = std::mem::replace(
                &mut self.custody,
                GuestSystemSourceCallCustody::Transitioning(self.worker),
            );
            let GuestSystemSourceCallCustody::Stopped { owner, prior } = previous else {
                unreachable!("original stopped owner checked without await")
            };
            self.custody = GuestSystemSourceCallCustody::RecordingFact { owner, prior };
        }
        let GuestSystemSourceCallCustody::RecordingFact { owner, .. } = &mut self.custody else {
            return self.phase();
        };
        let result = owner.resolve().await.map(|_| ());
        let previous = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::RecordingFact { owner, prior } = previous else {
            unreachable!("exclusive original stopped owner retained across await")
        };
        self.custody = match result {
            Ok(()) => GuestSystemSourceCallCustody::FactRecorded { owner, prior },
            Err(error) => GuestSystemSourceCallCustody::FactRecordFailed {
                error,
                owner,
                prior,
            },
        };
        self.phase()
    }
    /// Actual saved canonical fact, possibly Unknown, never root/usage authority.
    pub fn recorded_fact(&self) -> Option<&HostCallFact> {
        match &self.custody {
            GuestSystemSourceCallCustody::FactRecorded { owner, .. }
            | GuestSystemSourceCallCustody::SourceConsumptionFailed { owner, .. } => {
                owner.resolved_fact()
            }
            _ => None,
        }
    }
}
