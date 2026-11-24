//! Original input stays on the system controller throughout Task preparation.
use super::*;

impl GuestSystemSourceCall<'_> {
    /// Borrow this controller's actual retained input across original Task/file
    /// preparation waits. Cancellation leaves Preparing/input/hold/endpoint and
    /// spent attempt retained, while the original guard closes guest control.
    /// Repetition reports existing state without any preparation or fresh cut.
    pub async fn prepare_checked(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(&self.custody, GuestSystemSourceCallCustody::Input(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Input(input) = prior else {
            unreachable!("original input checked without await")
        };
        self.custody = GuestSystemSourceCallCustody::Preparing(input);
        let GuestSystemSourceCallCustody::Preparing(input) = &mut self.custody else {
            unreachable!("original input retained before await")
        };
        let result = input.prepare_system_source_parts().await;
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSystemSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSystemSourceCallCustody::Preparing(input) = prior else {
            unreachable!("exclusive original input retained through await")
        };
        self.custody = match (*input).finish_system_preparation(result) {
            Ok(prepared) => GuestSystemSourceCallCustody::Prepared(Box::new(prepared)),
            Err(error) => GuestSystemSourceCallCustody::PreparationFailed(Box::new(error)),
        };
        self.phase()
    }
}
