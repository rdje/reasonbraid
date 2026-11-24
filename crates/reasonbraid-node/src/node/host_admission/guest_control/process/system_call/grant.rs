//! Original source stays on controller throughout grant publication/postchecks.
use super::*;

impl GuestSystemSourceCall<'_> {
    pub async fn grant_checked(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(&self.custody, GuestSystemSourceCallCustody::Dispatched(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Dispatched(owner) = prior else {
            unreachable!("actual dispatched source checked without await")
        };
        self.custody = GuestSystemSourceCallCustody::Granting(owner);
        let GuestSystemSourceCallCustody::Granting(owner) = &mut self.custody else {
            unreachable!("actual source retained before grant await")
        };
        let result = owner.grant_checked().await;
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Granting(owner) = prior else {
            unreachable!("original source retained through grant await")
        };
        self.custody = match result {
            Ok(()) => GuestSystemSourceCallCustody::Granted(owner),
            Err(error) => GuestSystemSourceCallCustody::GrantFailed { error, owner },
        };
        self.phase()
    }

    pub fn grant_published(&self) -> bool {
        match &self.custody {
            GuestSystemSourceCallCustody::Granting(owner)
            | GuestSystemSourceCallCustody::Granted(owner)
            | GuestSystemSourceCallCustody::GrantFailed { owner, .. }
            | GuestSystemSourceCallCustody::CompletionReceived(owner)
            | GuestSystemSourceCallCustody::CompletionFailed { owner, .. } => {
                owner.grant_published()
            }
            GuestSystemSourceCallCustody::Stopped { owner, .. }
            | GuestSystemSourceCallCustody::RecordingFact { owner, .. }
            | GuestSystemSourceCallCustody::FactRecorded { owner, .. }
            | GuestSystemSourceCallCustody::FactRecordFailed { owner, .. }
            | GuestSystemSourceCallCustody::SourceConsumptionFailed { owner, .. } => {
                owner.grant_published()
            }
            GuestSystemSourceCallCustody::FinishFailed { error, .. } => error.grant_published(),
            _ => false,
        }
    }
    pub fn grant_write_started(&self) -> bool {
        match &self.custody {
            GuestSystemSourceCallCustody::Granting(owner)
            | GuestSystemSourceCallCustody::Granted(owner)
            | GuestSystemSourceCallCustody::GrantFailed { owner, .. }
            | GuestSystemSourceCallCustody::CompletionReceived(owner)
            | GuestSystemSourceCallCustody::CompletionFailed { owner, .. } => {
                owner.grant_write_started()
            }
            GuestSystemSourceCallCustody::Stopped { owner, .. }
            | GuestSystemSourceCallCustody::RecordingFact { owner, .. }
            | GuestSystemSourceCallCustody::FactRecorded { owner, .. }
            | GuestSystemSourceCallCustody::FactRecordFailed { owner, .. }
            | GuestSystemSourceCallCustody::SourceConsumptionFailed { owner, .. } => {
                owner.grant_write_started()
            }
            GuestSystemSourceCallCustody::FinishFailed { error, .. } => error.grant_write_started(),
            _ => false,
        }
    }
}
