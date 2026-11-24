//! Join only the original completed source, retaining the live guest separately.
use super::*;

impl StoppedGuestSystemSource<'_> {
    // Borrowed original identity only; the private controller proof additionally
    // requires canonical completion and absence of prior errors. No DATA permit.
    pub(in crate::node::host_admission::guest_control::process) fn check_system_source(
        &self,
        worker: &HostGuestWorker,
        state: &GuestCallState,
    ) -> io::Result<()> {
        let p = self.owner.prepared();
        if !self.owner.retired
            || !std::ptr::eq(p.input.worker, worker)
            || !std::ptr::eq(p.input.state, state)
        {
            return Err(refused());
        }
        self.owner.check_completion_custody()
    }
}

impl<'worker> GuestSystemSourceWorker<'worker> {
    /// Retire this actual completed producer without aborting its guest. No
    /// caller completion, labels, status, deadline or replacement child enters.
    /// Failure closes both controls and retains the actual owner/error for
    /// explicit abort/cleanup. Source consumption and accounting remain separate.
    pub fn retire_checked(
        mut self,
    ) -> Result<StoppedGuestSystemSource<'worker>, GuestSystemSourceProcessError<'worker>> {
        match self.retire_once() {
            Ok(()) => Ok(StoppedGuestSystemSource {
                owner: self,
                resolution: None,
                resolved: None,
            }),
            Err(error) => {
                self.close();
                Err(GuestSystemSourceProcessError {
                    error,
                    owner: Box::new(self),
                })
            }
        }
    }

    fn check_retirement_custody(&self) -> io::Result<()> {
        self.prepared().input.custody.dispatched()?;
        self.check_completion_custody()?;
        self.prepared().input.worker.check_call_sources()
    }

    fn retire_once(&mut self) -> io::Result<()> {
        let prior = std::mem::replace(&mut self.retirement_attempted, true);
        if prior
            || self.retired
            || !self.started
            || !self.grant_published
            || self.completion.is_none()
            || self.child.is_none()
            || self.wait_lost
        {
            return Err(refused());
        }
        self.check_retirement_custody()?;
        // Python sends completion after protected Session/capsule cleanup but
        // before its watcher/direct-child exit. Keep the exact original child
        // until this shared wait consumes it; no status/phase substitutes.
        self.close_source();
        self.wait_for_source()?;
        if !self.status.is_some_and(|status| status.success()) {
            return Err(io::Error::other(
                "original system source did not exit successfully",
            ));
        }
        self.check_retirement_custody()?;
        // Set only after successful actual cleanup and all final checks. Drop
        // and into_input must not abort the guest after this successful path.
        self.retired = true;
        Ok(())
    }
}
