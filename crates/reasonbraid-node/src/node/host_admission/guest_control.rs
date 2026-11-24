//! Original active-turn custody before fixed guest worker/broker attachment.
use std::io;
use std::os::unix::net::UnixStream;

use super::control::ControlChannel;
use super::ActiveHostTurn;
use crate::HostBudgetScope;

mod task;
pub use task::GuestTaskControlCreateError;

mod config;
pub use config::{HostGuestConfig, HostGuestPreparationConfig};
mod policy;
pub use policy::{HostGuestCallPolicy, HostGuestSystemCallPolicy};
mod call;
pub use call::{GuestCallNoticeKind, GuestCallOffer, GuestSystemCallOffer};
mod broker;
mod serial_wire;
mod source;
mod system_wire;
pub use source::GuestWorkerSources;
mod prepared;
pub use prepared::{GuestWorkerPrepareError, PreparedHostGuest};
mod frame;
pub use frame::GuestControlReady;
mod observation;
pub use observation::GuestExecutionObservation;
mod clock;
mod process;
pub(super) use process::SourceFixtureBinding;
pub use process::{
    GuestProducerInput, GuestProducerInputError, GuestProducerReserveError, GuestSerialEvent,
    GuestSerialSourceError, GuestSerialSourceParts, GuestSerialSourcePhase, GuestSerialSourceRun,
    GuestSourceCall, GuestSourceCallCustody, GuestSourceCallPhase, GuestSourceLaunchError,
    GuestSystemProducerInput, GuestSystemProducerInputError, GuestSystemProducerReserveError,
    GuestSystemSerialEvent, GuestSystemSerialSourceError, GuestSystemSerialSourceParts,
    GuestSystemSerialSourcePhase, GuestSystemSerialSourceRun, GuestSystemSourceCall,
    GuestSystemSourceCallCustody, GuestSystemSourceCallPhase, GuestSystemSourceCompletion,
    GuestSystemSourceProcessError, GuestSystemSourceReady, GuestSystemSourceWorker,
    GuestTurnUncertainty, HostGuestProcessError, HostGuestWorker, PreparedGuestSourceFixture,
    PreparedGuestSystemSource, StoppedGuestSystemSource, StoppedHostGuest,
};
pub(in crate::node::host_admission) use process::{
    GuestSourceInputGuard, GuestSourceProducer, SerialChannels,
};

fn guest_pair() -> io::Result<(UnixStream, UnixStream)> {
    UnixStream::pair()
}

/// One original active turn and its anonymous guest-control endpoints.
/// No clone, serialization or constructor from copied data/descriptors can
/// create another owner. This starts no worker, VM, provider or dispatch.
/// Drop closes the endpoints and retains conservative local/journal charge.
#[must_use = "retain original guest-turn custody through its lifecycle"]
pub struct GuestTurnControl {
    active: ActiveHostTurn,
    task_origin: Option<super::task_start::TaskOrigin>,
    // Kept private until an original fixed source/worker owner can take them.
    controller: Option<ControlChannel>,
    worker: Option<UnixStream>,
}
impl std::fmt::Debug for GuestTurnControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestTurnControl { private original turn and endpoints }")
    }
}
impl GuestTurnControl {
    /// Consume untouched or stopped original control back into its active turn.
    /// Remaining endpoints close. This supplies no outcome/refund/retry proof.
    pub fn into_turn(self) -> ActiveHostTurn {
        self.active
    }

    fn close_channel(&mut self) {
        if let Some(stream) = self.controller.take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        self.worker.take();
    }

    /// Read-only original active custody; existing fresh per-call gates remain
    /// required. A borrowed view cannot consume or reconstruct this owner.
    pub fn turn(&self) -> &ActiveHostTurn {
        &self.active
    }
    pub fn scope(&self) -> &HostBudgetScope {
        self.active.scope()
    }
    pub fn node_id(&self) -> &str {
        self.active.node_id()
    }
}

/// Pair creation failed without giving up the exact original active turn.
/// Returning custody is no retry permit or automatic release of the root hold.
#[derive(Debug)]
pub struct GuestControlCreateError {
    error: io::Error,
    active: Box<ActiveHostTurn>,
}
impl GuestControlCreateError {
    pub fn into_parts(self) -> (io::Error, ActiveHostTurn) {
        (self.error, *self.active)
    }
}
impl std::fmt::Display for GuestControlCreateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "guest control creation failed: {}", self.error)
    }
}
impl std::error::Error for GuestControlCreateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl ActiveHostTurn {
    /// Consume original turn custody into its private guest-control pair.
    /// Pair allocation changes no durable state, creates no extra hold and
    /// grants no source/worker authentication or fresh execution permission.
    /// Endpoints are not exposed to callers before fixed-worker attachment.
    pub fn prepare_guest_control(self) -> Result<GuestTurnControl, GuestControlCreateError> {
        if self.task_command.is_some() {
            return Err(GuestControlCreateError {
                error: io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "original task control required",
                ),
                active: Box::new(self),
            });
        }
        match guest_pair() {
            Ok((controller, worker)) => Ok(GuestTurnControl {
                active: self,
                task_origin: None,
                controller: Some(ControlChannel::legacy(controller)),
                worker: Some(worker),
            }),
            Err(error) => Err(GuestControlCreateError {
                error,
                active: Box::new(self),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::io::{fcntl_getfd, FdFlags};
    use std::io::Read;

    #[test]
    fn bound_guest_turn_control_pair_is_private_cloexec_and_closes() {
        let (mut controller, worker) = guest_pair().unwrap();
        for stream in [&controller, &worker] {
            assert!(stream.local_addr().unwrap().as_pathname().is_none());
            assert!(stream.peer_addr().unwrap().as_pathname().is_none());
            assert!(fcntl_getfd(stream).unwrap().contains(FdFlags::CLOEXEC));
        }
        drop(worker);
        assert_eq!(controller.read(&mut [0; 1]).unwrap(), 0);
    }
}
