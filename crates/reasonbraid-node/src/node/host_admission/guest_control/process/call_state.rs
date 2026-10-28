//! Stable original Call storage; labels and once flags grant no spending.
use super::*;

/// Kept inside its actual original worker. Later serial slots must retain each
/// state in place; old inputs/source bindings borrow this exact object. No
/// public constructor, clone or replacement/current-offer setter is provided.
pub(super) struct GuestCallState {
    pub(super) sequence: u64,
    pub(super) receive_attempted: AtomicBool,
    pub(super) offer: OnceLock<GuestCallOffer>,
    pub(super) producer_attempted: AtomicBool,
    pub(super) notice_attempted: AtomicBool,
    pub(super) notice: OnceLock<GuestCallNoticeKind>,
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
            producer_attempted: AtomicBool::new(false),
            notice_attempted: AtomicBool::new(false),
            notice: OnceLock::new(),
        }
    }
}

/// Fixed storage from the actual original channel pool, never caller counts.
/// No context is replaced or appended after original loans begin. Advancement
/// requires the later actual source-controller transition; no reset API exists.
pub(super) struct SerialCallStates {
    slots: Box<[GuestCallState]>,
    next: Mutex<usize>,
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
        })
    }

    pub(super) fn capacity(&self) -> usize {
        self.slots.len()
    }

    fn current(&self) -> io::Result<&GuestCallState> {
        let next = *self.next.lock().map_err(|_| refused())?;
        self.slots.get(next).ok_or_else(refused)
    }

    fn owns(&self, state: &GuestCallState) -> bool {
        self.slots.iter().any(|stored| std::ptr::eq(stored, state))
    }

    pub(super) fn last_offer(&self) -> Option<&GuestCallOffer> {
        self.slots.iter().rev().find_map(|state| state.offer.get())
    }

    pub(super) fn last_notice(&self) -> Option<GuestCallNoticeKind> {
        self.slots
            .iter()
            .rev()
            .find_map(|state| state.notice.get().copied())
    }
}

impl HostGuestWorker {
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
