//! One original serial control reader; returned views are data, never permits.
use super::*;
mod answer;

/// Borrowed data retained by the original serial worker. Neither variant grants
/// a source, Node admission, usage, remote cleanup or an outer result. Retain the
/// original worker and each source controller through their actual cleanup.
#[derive(Debug)]
pub enum GuestSerialEvent<'worker> {
    Call(&'worker GuestCallOffer),
    ExecutionObserved(&'worker GuestExecutionObservation),
}

impl HostGuestWorker {
    /// Receive the next proposal or final observation on the original channel.
    /// Finish the prior actual source/controller transition before another read.
    /// A VM can finish before capacity; final sequence must equal this worker's
    /// guarded source-consumed count. No caller ordinal or copied proof enters.
    /// Blocking receipt belongs on the original owning turn thread. Any failed
    /// or concurrent attempt cancels control and retains original custody.
    pub fn receive_serial_event(&self) -> io::Result<GuestSerialEvent<'_>> {
        let result = (|| {
            if !matches!(&self.mode, GuestLaunch::SerialBroker { .. })
                || self.ready.get().is_none()
                || !self.execution_grant_published()
                || self.child.is_none()
                || self.wait_lost
                || self.observation_attempted.load(Ordering::SeqCst)
            {
                return Err(refused());
            }
            let calls = self.serial_calls.as_ref().ok_or_else(refused)?;
            let _reader = calls.receive.try_lock().map_err(|_| refused())?;
            self.check_call_sources()?;
            let (state, consumed) = calls.receive_position()?;
            let final_only = state.is_none();
            if let Some(state) = state {
                if state.receive_attempted.swap(true, Ordering::SeqCst) {
                    return Err(refused());
                }
            } else if self.observation_attempted.swap(true, Ordering::SeqCst) {
                return Err(refused());
            }
            let data = super::receive::read_frame(self.channel()?, self.check_call_time()?)?;
            self.check_call_sources()?;
            let scope = &self.turn().scope().scope_id;
            if let Some(state) = state {
                let policy = self.mode.broker_policy().ok_or_else(refused)?;
                if let Ok(offer) = policy.parse_serial_call_offer(scope, state.sequence, &data) {
                    self.check_call_sources()?;
                    state.offer.set(offer).map_err(|_| refused())?;
                    return Ok(GuestSerialEvent::Call(
                        state
                            .offer
                            .get()
                            .expect("original serial offer stored once"),
                    ));
                }
            }
            if !final_only && self.observation_attempted.swap(true, Ordering::SeqCst) {
                return Err(refused());
            }
            let (task_answer, data) = if self.prepared().control.task_run().is_some() {
                // The original final-read claim and reader lock above cover
                // every answer chunk and its following lifecycle observation.
                let answer = answer::read_answer(
                    self.channel()?,
                    scope,
                    consumed,
                    self.check_call_time()?,
                    &data,
                )?;
                self.check_call_sources()?;
                let observed =
                    super::receive::read_frame(self.channel()?, self.check_call_time()?)?;
                (Some(answer), observed)
            } else {
                (None, data)
            };
            let observed = GuestExecutionObservation::parse_serial(scope, consumed, &data)?;
            self.check_call_sources()?;
            if let Some(answer) = task_answer {
                self.task_answer.set(answer).map_err(|_| refused())?;
            }
            self.observation.set(observed).map_err(|_| refused())?;
            Ok(GuestSerialEvent::ExecutionObserved(
                self.observation
                    .get()
                    .expect("original serial observation stored once"),
            ))
        })();
        if result.is_err() {
            self.close_channel();
        }
        result
    }

    /// Complete opaque data received under this original task's final-read
    /// claim. Retained after expiry/cleanup; never a goal or settlement proof.
    pub fn received_task_answer(&self) -> Option<&crate::GuestTaskAnswer> {
        self.task_answer.get()
    }
}
