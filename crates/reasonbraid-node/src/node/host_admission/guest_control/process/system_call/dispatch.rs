//! Retain exact source and marker uncertainty outside a cancellable await.
use super::*;
use crate::HostCallFact;

impl GuestSystemSourceCall<'_> {
    /// Record only the actual Ready source's original Node marker, once. No
    /// grant bytes are sent. Canceled waits retain this source in Dispatching;
    /// repeats report its state without another marker or renewed time.
    pub async fn record_dispatch_checked(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(&self.custody, GuestSystemSourceCallCustody::Ready(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Ready(owner) = prior else {
            unreachable!("actual ready source checked without await")
        };
        self.custody = GuestSystemSourceCallCustody::Dispatching(owner);
        let GuestSystemSourceCallCustody::Dispatching(owner) = &mut self.custody else {
            unreachable!("actual source installed before marker await")
        };
        let result = owner.record_dispatch_checked().await;
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Dispatching(owner) = prior else {
            unreachable!("actual source retained through marker await")
        };
        self.custody = match result {
            Ok(()) => GuestSystemSourceCallCustody::Dispatched(owner),
            Err(error) => GuestSystemSourceCallCustody::DispatchFailed { error, owner },
        };
        self.phase()
    }

    /// Original saved DATA only. Absence never proves a canceled write unused.
    pub fn dispatch_fact(&self) -> Option<&HostCallFact> {
        match &self.custody {
            GuestSystemSourceCallCustody::Dispatching(owner)
            | GuestSystemSourceCallCustody::Dispatched(owner)
            | GuestSystemSourceCallCustody::DispatchFailed { owner, .. }
            | GuestSystemSourceCallCustody::Granting(owner)
            | GuestSystemSourceCallCustody::Granted(owner)
            | GuestSystemSourceCallCustody::GrantFailed { owner, .. }
            | GuestSystemSourceCallCustody::CompletionReceived(owner)
            | GuestSystemSourceCallCustody::CompletionFailed { owner, .. } => owner.dispatch_fact(),
            GuestSystemSourceCallCustody::Stopped { owner, .. }
            | GuestSystemSourceCallCustody::RecordingFact { owner, .. }
            | GuestSystemSourceCallCustody::FactRecorded { owner, .. }
            | GuestSystemSourceCallCustody::FactRecordFailed { owner, .. }
            | GuestSystemSourceCallCustody::SourceConsumptionFailed { owner, .. } => {
                owner.dispatch_fact()
            }
            _ => None,
        }
    }
}
