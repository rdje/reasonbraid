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
        Self {
            sequence: 1,
            receive_attempted: AtomicBool::new(false),
            offer: OnceLock::new(),
            producer_attempted: AtomicBool::new(false),
            notice_attempted: AtomicBool::new(false),
            notice: OnceLock::new(),
        }
    }
}

impl HostGuestWorker {
    /// Require actual retained membership, not equal offer labels or a phase.
    /// No live-time requirement: late original source custody remains inspectable.
    pub(super) fn require_call_state(&self, state: &GuestCallState) -> io::Result<()> {
        if !std::ptr::eq(state, &self.call_state) {
            return Err(refused());
        }
        Ok(())
    }
}
