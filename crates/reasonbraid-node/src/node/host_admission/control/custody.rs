//! Preserve original call custody across a cancellable marker wait.
use std::io;

use super::{refused, HostCallControl};
use crate::node::host_admission::{DispatchedHostCall, PendingHostCall};
use crate::{HostCallFact, HostCallHold};

pub(super) enum ControlCustody<'turn> {
    Pending(PendingHostCall<'turn>),
    // A canceled marker future must not recreate a pending capability. This is
    // only the original held snapshot; durable state may still be uncertain.
    Dispatching(HostCallHold),
    Dispatched(Box<DispatchedHostCall<'turn>>),
}
impl ControlCustody<'_> {
    pub(super) fn hold(&self) -> &HostCallHold {
        match self {
            Self::Pending(call) => call.hold(),
            Self::Dispatching(hold) => hold,
            Self::Dispatched(call) => call.hold(),
        }
    }
    pub(super) fn fact(&self) -> Option<&HostCallFact> {
        match self {
            Self::Dispatched(call) => Some(call.dispatch_fact()),
            _ => None,
        }
    }
}
impl HostCallControl<'_> {
    pub(super) async fn record_dispatch(&mut self) -> io::Result<()> {
        if !matches!(self.custody, ControlCustody::Pending(_)) {
            return Err(refused("original pending marker custody required"));
        }
        let snapshot = self.hold().clone();
        let ControlCustody::Pending(pending) =
            std::mem::replace(&mut self.custody, ControlCustody::Dispatching(snapshot))
        else {
            unreachable!("pending variant checked without an intervening await")
        };
        match pending.record_dispatch().await {
            Ok(dispatched) => {
                self.custody = ControlCustody::Dispatched(Box::new(dispatched));
                Ok(())
            }
            Err(error) => {
                let (error, pending) = error.into_parts();
                self.custody = ControlCustody::Pending(pending);
                Err(io::Error::other(error))
            }
        }
    }
}
