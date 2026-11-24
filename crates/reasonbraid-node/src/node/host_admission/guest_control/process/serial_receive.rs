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

/// Original system-worker proposal or final lifecycle DATA. Neither variant is
/// an original pending call, source completion, provider grant or goal outcome.
#[derive(Debug)]
pub enum GuestSystemSerialEvent<'worker> {
    Call(&'worker GuestSystemCallOffer),
    ExecutionObserved(&'worker GuestExecutionObservation),
}

#[derive(Clone, Copy)]
enum SerialReceiveFamily {
    Fixture,
    System,
}

enum ReceivedSerialEvent<'worker> {
    FixtureCall(&'worker GuestCallOffer),
    SystemCall(&'worker GuestSystemCallOffer),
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
        match self.receive_selected_serial_event(SerialReceiveFamily::Fixture)? {
            ReceivedSerialEvent::FixtureCall(offer) => Ok(GuestSerialEvent::Call(offer)),
            ReceivedSerialEvent::ExecutionObserved(observation) => {
                Ok(GuestSerialEvent::ExecutionObserved(observation))
            }
            ReceivedSerialEvent::SystemCall(_) => {
                self.close_channel();
                Err(refused())
            }
        }
    }

    /// Consume the actual system Task's next Call or final Task/lifecycle DATA.
    /// Expected scope/ordinal/policy come only from this original owner/slot.
    /// Requires original Ready5/execution publication and retained source/cut;
    /// accepts no copied labels, FD, body or deadline. A received proposal does
    /// not advance the slot or create Node reservation/Dispatch permission.
    pub fn receive_system_serial_event(&self) -> io::Result<GuestSystemSerialEvent<'_>> {
        match self.receive_selected_serial_event(SerialReceiveFamily::System)? {
            ReceivedSerialEvent::SystemCall(offer) => Ok(GuestSystemSerialEvent::Call(offer)),
            ReceivedSerialEvent::ExecutionObserved(observation) => {
                Ok(GuestSystemSerialEvent::ExecutionObserved(observation))
            }
            ReceivedSerialEvent::FixtureCall(_) => {
                self.close_channel();
                Err(refused())
            }
        }
    }

    fn receive_selected_serial_event(
        &self,
        family: SerialReceiveFamily,
    ) -> io::Result<ReceivedSerialEvent<'_>> {
        let result = (|| {
            let selected = matches!(
                (family, &self.mode),
                (
                    SerialReceiveFamily::Fixture,
                    GuestLaunch::SerialBroker { .. }
                ) | (
                    SerialReceiveFamily::System,
                    GuestLaunch::SystemTaskBroker { .. }
                )
            );
            if !selected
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
                match family {
                    SerialReceiveFamily::Fixture => {
                        let policy = self.mode.broker_policy().ok_or_else(refused)?;
                        if let Ok(offer) =
                            policy.parse_serial_call_offer(scope, state.sequence, &data)
                        {
                            self.check_call_sources()?;
                            state.offer.set(offer).map_err(|_| refused())?;
                            return Ok(ReceivedSerialEvent::FixtureCall(
                                state
                                    .offer
                                    .get()
                                    .expect("original serial offer stored once"),
                            ));
                        }
                    }
                    SerialReceiveFamily::System => {
                        let policy = self.mode.system_policy().ok_or_else(refused)?;
                        if let Ok(offer) = policy.parse_call_offer(scope, state.sequence, &data) {
                            self.check_call_sources()?;
                            state.system_offer.set(offer).map_err(|_| refused())?;
                            return Ok(ReceivedSerialEvent::SystemCall(
                                state
                                    .system_offer
                                    .get()
                                    .expect("original system offer stored once"),
                            ));
                        }
                    }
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
            Ok(ReceivedSerialEvent::ExecutionObserved(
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

    /// Latest received system labels remain inspectable after expiry/cleanup.
    /// This is no new receipt, call hold, source/cleanup fact or spending permit.
    pub fn received_system_call(&self) -> Option<&GuestSystemCallOffer> {
        if !matches!(&self.mode, GuestLaunch::SystemTaskBroker { .. }) {
            return None;
        }
        self.serial_calls
            .as_ref()
            .and_then(SerialCallStates::last_system_offer)
    }

    /// Complete opaque data received under this original task's final-read
    /// claim. Retained after expiry/cleanup; never a goal or settlement proof.
    pub fn received_task_answer(&self) -> Option<&crate::GuestTaskAnswer> {
        self.task_answer.get()
    }
}
