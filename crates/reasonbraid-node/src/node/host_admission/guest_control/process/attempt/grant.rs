//! Actual producer stays in its original controller throughout marker await.
use super::*;

impl GuestSourceCall<'_> {
    /// Derive original contained time and invoke this exact producer's fresh
    /// Node marker/grant once. No caller deadline, readiness or marker enters.
    /// Cancellation leaves Dispatching with the actual producer and any marker
    /// uncertainty still held; repeat reports that state without a second grant.
    pub async fn grant(&mut self) -> GuestSourceCallPhase {
        if !matches!(&self.custody, GuestSourceCallCustody::Ready(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSourceCallCustody::Ready(owner) = prior else {
            unreachable!("ready owner checked without an intervening await")
        };
        self.custody = GuestSourceCallCustody::Dispatching(owner);
        let GuestSourceCallCustody::Dispatching(owner) = &mut self.custody else {
            unreachable!("actual dispatch owner installed without await")
        };
        let result = match owner.original_grant_deadline() {
            Ok(deadline) => owner.grant(deadline).await,
            Err(error) => Err(error),
        };
        // The actual owner was never in this future's local temporary while
        // suspended. Only after it returns do we move the box synchronously.
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSourceCallCustody::Dispatching(owner) = prior else {
            unreachable!("exclusive dispatch owner retained across await")
        };
        self.custody = match result {
            Ok(()) => GuestSourceCallCustody::Granted(owner),
            Err(error) => GuestSourceCallCustody::GrantFailed { error, owner },
        };
        self.phase()
    }
}
