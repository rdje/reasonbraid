//! Closed shared metadata read only from this original granted system source.
use super::*;
use crate::node::host_admission::control::{read_completion, HostFixtureCompletion};

/// Independent sanitized counts from the retained original source channel.
/// No public constructor, Clone or serde can supply replacement completion.
/// Counts alone establish neither original cleanup nor accounting authority.
pub struct GuestSystemSourceCompletion {
    data: HostFixtureCompletion,
}
impl std::fmt::Debug for GuestSystemSourceCompletion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemSourceCompletion { private original-channel data }")
    }
}
impl GuestSystemSourceCompletion {
    pub fn calls(&self) -> u64 {
        self.data.calls()
    }
    pub fn input_tokens(&self) -> Option<u64> {
        self.data.input_tokens()
    }
    pub fn output_tokens(&self) -> Option<u64> {
        self.data.output_tokens()
    }
}

impl GuestSystemSourceWorker<'_> {
    pub(super) fn check_completion_custody(&self) -> io::Result<()> {
        let p = self.prepared();
        p.input.check_custody()?;
        p.files.check()?;
        self.program.as_ref().ok_or_else(refused)?.check()?;
        self.ready
            .as_ref()
            .ok_or_else(refused)?
            .check(p.input.offer, p.hold())
    }

    /// Collect once under a fresh finite metadata wait, never renewed spending
    /// time. Blocking I/O belongs on the original controller's owning thread.
    /// Failure closes original controls, retaining the source and prior data;
    /// the actual direct child must still be joined before resolution.
    pub fn receive_completion(&mut self) -> io::Result<&GuestSystemSourceCompletion> {
        let prior = std::mem::replace(&mut self.completion_attempted, true);
        let result = (|| {
            if prior
                || !self.grant_published
                || self.dispatch_fact().is_none()
                || self.child.is_none()
                || self.wait_lost
            {
                return Err(refused());
            }
            self.check_completion_custody()?;
            let cut = Instant::now().checked_add(MAX_WAIT).ok_or_else(refused)?;
            let data = read_completion(
                self.channel.as_ref().ok_or_else(refused)?,
                &self.hold().scope_id,
                &self.hold().call_id,
                cut,
            )?;
            self.check_completion_custody()?;
            Ok(GuestSystemSourceCompletion { data })
        })();
        match result {
            Ok(completion) => Ok(self.completion.insert(completion)),
            Err(error) => {
                self.close();
                Err(error)
            }
        }
    }
}
