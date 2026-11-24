//! Retain exact original completion or its first collection failure.
use super::*;

impl GuestSystemSourceCall<'_> {
    /// Read only the original Granted source, once, without caller DATA/cut.
    /// Wrong-order/repeated controller calls preserve state and do no I/O.
    /// This blocking read creates no fact, cleanup, refund or next-call proof.
    pub fn receive_completion(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(&self.custody, GuestSystemSourceCallCustody::Granted(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Granted(mut owner) = prior else {
            unreachable!("actual granted source checked without await")
        };
        self.custody = match owner.receive_completion().map(|_| ()) {
            Ok(()) => GuestSystemSourceCallCustody::CompletionReceived(owner),
            Err(error) => GuestSystemSourceCallCustody::CompletionFailed { error, owner },
        };
        self.phase()
    }

    pub fn completion(&self) -> Option<&GuestSystemSourceCompletion> {
        match &self.custody {
            GuestSystemSourceCallCustody::CompletionReceived(owner)
            | GuestSystemSourceCallCustody::CompletionFailed { owner, .. } => owner.completion(),
            GuestSystemSourceCallCustody::Stopped { owner, .. }
            | GuestSystemSourceCallCustody::RecordingFact { owner, .. }
            | GuestSystemSourceCallCustody::FactRecorded { owner, .. }
            | GuestSystemSourceCallCustody::FactRecordFailed { owner, .. }
            | GuestSystemSourceCallCustody::SourceConsumptionFailed { owner, .. } => {
                owner.completion()
            }
            GuestSystemSourceCallCustody::FinishFailed { error, .. } => error.completion(),
            _ => None,
        }
    }
}
