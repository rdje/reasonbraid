//! Stable original Call storage; labels and once flags grant no spending.
use super::*;

/// Kept inside its actual original worker. Later serial slots must retain each
/// state in place; old inputs/source bindings borrow this exact object. No
/// public constructor, clone or replacement/current-offer setter is provided.
pub(super) struct GuestCallState {
    pub(super) sequence: u64,
    pub(super) receive_attempted: AtomicBool,
    pub(super) offer: OnceLock<GuestCallOffer>,
    pub(super) system_offer: OnceLock<GuestSystemCallOffer>,
    pub(super) producer_attempted: AtomicBool,
    pub(super) notice_attempted: AtomicBool,
    pub(super) notice: OnceLock<GuestCallNoticeKind>,
    source_consumed_attempted: AtomicBool,
}

impl GuestCallState {
    pub(super) fn first() -> Self {
        Self::at(1)
    }

    fn at(sequence: u64) -> Self {
        Self {
            sequence,
            receive_attempted: AtomicBool::new(false),
            offer: OnceLock::new(),
            system_offer: OnceLock::new(),
            producer_attempted: AtomicBool::new(false),
            notice_attempted: AtomicBool::new(false),
            notice: OnceLock::new(),
            source_consumed_attempted: AtomicBool::new(false),
        }
    }
}

/// Fixed storage from the actual original channel pool, never caller counts.
/// No context is replaced or appended after original loans begin. Advancement
/// requires the later actual source-controller transition; no reset API exists.
pub(super) struct SerialCallStates {
    slots: Box<[GuestCallState]>,
    next: Mutex<usize>,
    pub(super) receive: Mutex<()>,
}

impl SerialCallStates {
    pub(super) fn from_channels(channels: &SerialChannels) -> io::Result<Self> {
        channels.check_sources()?;
        let capacity = channels.capacity();
        // This actual creator already enforces the fixed resource ceiling.
        if capacity == 0 {
            return Err(refused());
        }
        Ok(Self {
            slots: (1..=capacity)
                .map(|sequence| GuestCallState::at(sequence as u64))
                .collect(),
            next: Mutex::new(0),
            receive: Mutex::new(()),
        })
    }

    pub(super) fn capacity(&self) -> usize {
        self.slots.len()
    }

    fn current(&self) -> io::Result<&GuestCallState> {
        let next = *self.next.lock().map_err(|_| refused())?;
        self.slots.get(next).ok_or_else(refused)
    }

    pub(super) fn untouched(&self) -> io::Result<bool> {
        Ok(*self.next.lock().map_err(|_| refused())? == 0
            && self.slots.iter().all(|state| {
                !state.receive_attempted.load(Ordering::SeqCst)
                    && !state.producer_attempted.load(Ordering::SeqCst)
                    && !state.notice_attempted.load(Ordering::SeqCst)
                    && !state.source_consumed_attempted.load(Ordering::SeqCst)
                    && state.offer.get().is_none()
                    && state.system_offer.get().is_none()
                    && state.notice.get().is_none()
            }))
    }

    /// Snapshot only the original guarded advancement index. A received offer
    /// still in this slot prevents another read until its actual source retires.
    pub(super) fn receive_position(&self) -> io::Result<(Option<&GuestCallState>, u64)> {
        let next = *self.next.lock().map_err(|_| refused())?;
        if next > self.slots.len() {
            return Err(refused());
        }
        let current = self.slots.get(next);
        if current
            .is_some_and(|state| state.offer.get().is_some() || state.system_offer.get().is_some())
        {
            return Err(refused());
        }
        Ok((current, next as u64))
    }

    fn owns(&self, state: &GuestCallState) -> bool {
        self.slots.iter().any(|stored| std::ptr::eq(stored, state))
    }

    pub(super) fn last_offer(&self) -> Option<&GuestCallOffer> {
        self.slots.iter().rev().find_map(|state| state.offer.get())
    }

    pub(super) fn last_system_offer(&self) -> Option<&GuestSystemCallOffer> {
        self.slots
            .iter()
            .rev()
            .find_map(|state| state.system_offer.get())
    }

    pub(super) fn last_notice(&self) -> Option<GuestCallNoticeKind> {
        self.slots
            .iter()
            .rev()
            .find_map(|state| state.notice.get().copied())
    }
}

impl HostGuestWorker {
    pub(super) fn current_system_call_state(&self) -> io::Result<&GuestCallState> {
        if !matches!(&self.mode, GuestLaunch::SystemTaskBroker { .. }) {
            return Err(refused());
        }
        self.serial_calls.as_ref().ok_or_else(refused)?.current()
    }

    pub(super) fn require_system_call_state(&self, state: &GuestCallState) -> io::Result<()> {
        if !matches!(&self.mode, GuestLaunch::SystemTaskBroker { .. })
            || !self
                .serial_calls
                .as_ref()
                .is_some_and(|calls| calls.owns(state))
        {
            return Err(refused());
        }
        Ok(())
    }

    /// The only advancement entry requires the borrowed actual controller proof.
    /// Holding the index lock serializes publication with current-slot selection.
    pub(super) fn publish_consumed_source(
        &self,
        proof: &super::attempt::KnownSource<'_, '_>,
    ) -> io::Result<()> {
        if !std::ptr::eq(self, proof.worker())
            || !matches!(&self.mode, GuestLaunch::SerialBroker { .. })
        {
            return Err(refused());
        }
        proof.check()?;
        let state = proof.state();
        let calls = self.serial_calls.as_ref().ok_or_else(refused)?;
        let mut next = calls.next.lock().map_err(|_| refused())?;
        if !calls
            .slots
            .get(*next)
            .is_some_and(|current| std::ptr::eq(current, state))
            || state.source_consumed_attempted.swap(true, Ordering::SeqCst)
            || state.notice_attempted.load(Ordering::SeqCst)
        {
            return Err(refused());
        }
        self.check_call_sources()?;
        let frame = super::super::serial_wire::source_consumed_frame(
            &self.turn().scope().scope_id,
            state.sequence,
        )?;
        super::publish::publish_frame(self.channel()?, &frame, self.check_call_time()?)?;
        proof.check()?;
        self.check_call_sources()?;
        *next += 1; // Never reset old contexts, flags, offers, owners or time.
        Ok(())
    }

    /// System advancement requires its distinct borrowed actual controller proof.
    /// Holding the index lock serializes publication with current-slot selection.
    pub(super) fn publish_consumed_system_source(
        &self,
        proof: &super::system_call::KnownSystemSource<'_, '_>,
    ) -> io::Result<()> {
        if !std::ptr::eq(self, proof.worker())
            || !matches!(&self.mode, GuestLaunch::SystemTaskBroker { .. })
        {
            return Err(refused());
        }
        proof.check()?;
        let state = proof.state();
        let calls = self.serial_calls.as_ref().ok_or_else(refused)?;
        let mut next = calls.next.lock().map_err(|_| refused())?;
        if !calls
            .slots
            .get(*next)
            .is_some_and(|current| std::ptr::eq(current, state))
            || state.source_consumed_attempted.swap(true, Ordering::SeqCst)
            || state.notice_attempted.load(Ordering::SeqCst)
        {
            return Err(refused());
        }
        self.check_call_sources()?;
        let frame = super::super::serial_wire::source_consumed_frame(
            &self.turn().scope().scope_id,
            state.sequence,
        )?;
        super::publish::publish_frame(self.channel()?, &frame, self.check_call_time()?)?;
        proof.check()?;
        self.check_call_sources()?;
        *next += 1; // Never reset old contexts, flags, offers, owners or time.
        Ok(())
    }

    pub(super) fn current_call_state(&self) -> io::Result<&GuestCallState> {
        if matches!(&self.mode, GuestLaunch::SerialBroker { .. }) {
            self.serial_calls.as_ref().ok_or_else(refused)?.current()
        } else {
            Ok(&self.call_state)
        }
    }

    /// Require actual retained membership, not equal offer labels or a phase.
    /// No live-time requirement: late original source custody remains inspectable.
    pub(super) fn require_call_state(&self, state: &GuestCallState) -> io::Result<()> {
        let owned = if matches!(&self.mode, GuestLaunch::SerialBroker { .. }) {
            self.serial_calls
                .as_ref()
                .is_some_and(|calls| calls.owns(state))
        } else {
            std::ptr::eq(state, &self.call_state)
        };
        if !owned {
            return Err(refused());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
