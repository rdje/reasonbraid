//! Original source owner stays on its system controller during launch waits.
use super::*;

impl GuestSystemSourceCall<'_> {
    /// Claim/install the actual source owner before borrowing it across launch
    /// gates. Cancellation retains Launching with actual inputs/builder/child;
    /// guards close original guest and source controls. No caller cut or retry.
    pub async fn launch_checked(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(&self.custody, GuestSystemSourceCallCustody::Prepared(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Prepared(prepared) = prior else {
            unreachable!("original preparation checked without await")
        };
        self.custody =
            GuestSystemSourceCallCustody::Launching(Box::new((*prepared).into_source_launch()));
        let GuestSystemSourceCallCustody::Launching(owner) = &mut self.custody else {
            unreachable!("actual source owner installed before await")
        };
        let result = owner.launch_checked().await;
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Launching(owner) = prior else {
            unreachable!("actual source owner retained through await")
        };
        self.custody = match result {
            Ok(()) => GuestSystemSourceCallCustody::Running(owner),
            Err(error) => GuestSystemSourceCallCustody::LaunchFailed { error, owner },
        };
        self.phase()
    }

    pub fn receive_ready(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(&self.custody, GuestSystemSourceCallCustody::Running(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Running(mut owner) = prior else {
            unreachable!("running source checked without await")
        };
        self.custody = match owner.receive_ready().map(|_| ()) {
            Ok(()) => GuestSystemSourceCallCustody::Ready(owner),
            Err(error) => GuestSystemSourceCallCustody::ReadinessFailed { error, owner },
        };
        self.phase()
    }

    /// Abort the original source and preserve cleanup and any earlier cause.
    /// Published/partial grant flags remain; this creates no completion/refund.
    pub fn finish(&mut self) -> GuestSystemSourceCallPhase {
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let (owner, prior) = match prior {
            GuestSystemSourceCallCustody::Launching(owner)
            | GuestSystemSourceCallCustody::Running(owner)
            | GuestSystemSourceCallCustody::Ready(owner)
            | GuestSystemSourceCallCustody::Dispatching(owner)
            | GuestSystemSourceCallCustody::Dispatched(owner)
            | GuestSystemSourceCallCustody::Granting(owner)
            | GuestSystemSourceCallCustody::Granted(owner)
            | GuestSystemSourceCallCustody::CompletionReceived(owner) => (owner, None),
            GuestSystemSourceCallCustody::LaunchFailed { error, owner }
            | GuestSystemSourceCallCustody::ReadinessFailed { error, owner }
            | GuestSystemSourceCallCustody::DispatchFailed { error, owner }
            | GuestSystemSourceCallCustody::GrantFailed { error, owner }
            | GuestSystemSourceCallCustody::CompletionFailed { error, owner } => {
                (owner, Some(error))
            }
            other => {
                self.custody = other;
                return self.phase();
            }
        };
        self.custody = match (*owner).finish() {
            Ok(owner) => GuestSystemSourceCallCustody::Stopped {
                owner: Box::new(owner),
                prior,
            },
            Err(error) => GuestSystemSourceCallCustody::FinishFailed {
                error: Box::new(error),
                prior,
            },
        };
        self.phase()
    }

    pub fn readiness(&self) -> Option<&GuestSystemSourceReady> {
        match &self.custody {
            GuestSystemSourceCallCustody::Launching(owner)
            | GuestSystemSourceCallCustody::Running(owner)
            | GuestSystemSourceCallCustody::Ready(owner)
            | GuestSystemSourceCallCustody::LaunchFailed { owner, .. }
            | GuestSystemSourceCallCustody::ReadinessFailed { owner, .. } => owner.readiness(),
            GuestSystemSourceCallCustody::Dispatching(owner)
            | GuestSystemSourceCallCustody::Dispatched(owner)
            | GuestSystemSourceCallCustody::DispatchFailed { owner, .. } => owner.readiness(),
            GuestSystemSourceCallCustody::Granting(owner)
            | GuestSystemSourceCallCustody::Granted(owner)
            | GuestSystemSourceCallCustody::GrantFailed { owner, .. }
            | GuestSystemSourceCallCustody::CompletionReceived(owner)
            | GuestSystemSourceCallCustody::CompletionFailed { owner, .. } => owner.readiness(),
            GuestSystemSourceCallCustody::Stopped { owner, .. }
            | GuestSystemSourceCallCustody::RecordingFact { owner, .. }
            | GuestSystemSourceCallCustody::FactRecorded { owner, .. }
            | GuestSystemSourceCallCustody::FactRecordFailed { owner, .. }
            | GuestSystemSourceCallCustody::SourceConsumptionFailed { owner, .. } => {
                owner.readiness()
            }
            _ => None,
        }
    }
}
