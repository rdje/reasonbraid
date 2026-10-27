//! Explicit original collection and direct-child finish, no phase-based facts.
use super::*;
use crate::node::host_admission::control::MAX_WAIT;

impl GuestSourceCall<'_> {
    /// Collect once from the actual Granted producer under a fresh finite read
    /// wait. This is metadata collection only, not renewed spending time. It is
    /// blocking IO and belongs on the original controller's blocking turn thread.
    pub fn receive_completion(&mut self) -> GuestSourceCallPhase {
        if !matches!(&self.custody, GuestSourceCallCustody::Granted(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSourceCallCustody::Granted(mut owner) = prior else {
            unreachable!("granted owner checked without an intervening await")
        };
        let result = Instant::now()
            .checked_add(MAX_WAIT)
            .ok_or_else(refused)
            .and_then(|deadline| owner.receive_completion(deadline).map(|_| ()));
        self.custody = match result {
            Ok(()) => GuestSourceCallCustody::CompletionReceived(owner),
            Err(error) => GuestSourceCallCustody::CompletionFailed { error, owner },
        };
        self.phase()
    }

    /// Close original control and consume exact direct-child wait. Keep any
    /// earlier actual IO error beside the stopped owner or actual wait error.
    /// FinishFailed never retries a lost wait; early states have no producer
    /// to finish and remain unchanged. Stopped supplies no usage/refund fact.
    pub fn finish(&mut self) -> GuestSourceCallPhase {
        let finishable = match &self.custody {
            GuestSourceCallCustody::Running(_)
            | GuestSourceCallCustody::Ready(_)
            | GuestSourceCallCustody::Dispatching(_)
            | GuestSourceCallCustody::Granted(_)
            | GuestSourceCallCustody::CompletionReceived(_)
            | GuestSourceCallCustody::ReadinessFailed { .. }
            | GuestSourceCallCustody::GrantFailed { .. }
            | GuestSourceCallCustody::CompletionFailed { .. } => true,
            GuestSourceCallCustody::LaunchFailed(error) => {
                matches!(error.as_ref(), GuestSourceLaunchError::Process(_))
            }
            _ => false,
        };
        if !finishable {
            return self.phase();
        }
        let previous = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let (owner, prior) = match previous {
            GuestSourceCallCustody::Running(owner)
            | GuestSourceCallCustody::Ready(owner)
            | GuestSourceCallCustody::Dispatching(owner)
            | GuestSourceCallCustody::Granted(owner)
            | GuestSourceCallCustody::CompletionReceived(owner) => (*owner, None),
            GuestSourceCallCustody::ReadinessFailed { error, owner }
            | GuestSourceCallCustody::GrantFailed { error, owner }
            | GuestSourceCallCustody::CompletionFailed { error, owner } => (*owner, Some(error)),
            GuestSourceCallCustody::LaunchFailed(error) => {
                let GuestSourceLaunchError::Process(error) = *error else {
                    unreachable!("only original process launch failure is finishable")
                };
                let (error, owner) = error.into_parts();
                (owner, Some(error))
            }
            _ => unreachable!("actual process state checked without an intervening await"),
        };
        self.custody = match owner.finish() {
            Ok(owner) => GuestSourceCallCustody::Stopped {
                owner: Box::new(owner),
                prior,
            },
            Err(error) => GuestSourceCallCustody::FinishFailed {
                error: Box::new(error),
                prior,
            },
        };
        self.phase()
    }
}
