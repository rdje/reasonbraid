//! Actual system call custody, including a canceled journal marker's uncertainty.
use super::*;
use crate::node::host_admission::ActiveHostTurn;

pub(super) enum SystemCallCustody<'worker> {
    Pending(PendingHostCall<'worker>),
    // Original snapshot/turn loan only. Durable commit may be unknown; neither
    // field can reconstruct Pending or Dispatched custody.
    Dispatching {
        hold: HostCallHold,
        turn: &'worker ActiveHostTurn,
    },
    Dispatched(Box<DispatchedHostCall<'worker>>),
}
impl SystemCallCustody<'_> {
    pub(super) fn hold(&self) -> &HostCallHold {
        match self {
            Self::Pending(call) => call.hold(),
            Self::Dispatching { hold, .. } => hold,
            Self::Dispatched(call) => call.hold(),
        }
    }
    pub(super) fn turn(&self) -> &ActiveHostTurn {
        match self {
            Self::Pending(call) => call.turn(),
            Self::Dispatching { turn, .. } => turn,
            Self::Dispatched(call) => call.turn(),
        }
    }
    pub(super) fn fact(&self) -> Option<&HostCallFact> {
        match self {
            Self::Dispatched(call) => Some(call.dispatch_fact()),
            _ => None,
        }
    }
    pub(super) fn dispatched(&self) -> io::Result<&DispatchedHostCall<'_>> {
        match self {
            Self::Dispatched(call) => Ok(call),
            _ => Err(refused()),
        }
    }
    pub(super) async fn record_dispatch(&mut self) -> io::Result<()> {
        let Self::Pending(pending) = self else {
            return Err(refused());
        };
        let uncertain = Self::Dispatching {
            hold: pending.hold().clone(),
            turn: pending.bound_turn(),
        };
        let Self::Pending(pending) = std::mem::replace(self, uncertain) else {
            unreachable!("actual pending retained before marker await")
        };
        match pending.record_dispatch().await {
            Ok(dispatched) => {
                *self = Self::Dispatched(Box::new(dispatched));
                Ok(())
            }
            Err(error) => {
                let (error, pending) = error.into_parts();
                *self = Self::Pending(pending);
                Err(io::Error::other(error))
            }
        }
    }
}
