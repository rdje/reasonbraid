//! Borrow the actual retired controller/source, never counts or copied labels.
use super::*;
use crate::HostCallEvent;

pub(in crate::node::host_admission::guest_control::process) struct KnownSystemSource<'a, 'worker> {
    controller: &'a GuestSystemSourceCall<'worker>,
    stopped: &'a StoppedGuestSystemSource<'worker>,
    state: &'worker GuestCallState,
}
impl<'a, 'worker> KnownSystemSource<'a, 'worker> {
    pub(super) fn from_controller(
        controller: &'a GuestSystemSourceCall<'worker>,
    ) -> io::Result<Self> {
        let GuestSystemSourceCallCustody::FactRecorded { owner, prior: None } = &controller.custody
        else {
            return Err(refused());
        };
        if !owner.source_retired()
            || !owner.was_started()
            || !owner.exit_status().is_some_and(|status| status.success())
            || owner.completion().is_none()
            || !owner
                .resolved_fact()
                .is_some_and(|fact| matches!(fact.event, HostCallEvent::Completed { .. }))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "original known retired system source required",
            ));
        }
        let proof = Self {
            controller,
            stopped: owner,
            state: controller.state.ok_or_else(refused)?,
        };
        proof.check()?;
        Ok(proof)
    }

    pub(in crate::node::host_admission::guest_control::process) fn worker(
        &self,
    ) -> &'worker HostGuestWorker {
        self.controller.worker
    }
    pub(in crate::node::host_admission::guest_control::process) fn state(
        &self,
    ) -> &'worker GuestCallState {
        self.state
    }
    pub(in crate::node::host_admission::guest_control::process) fn check(&self) -> io::Result<()> {
        self.worker().require_system_call_state(self.state)?;
        self.stopped.check_system_source(self.worker(), self.state)
    }
}
