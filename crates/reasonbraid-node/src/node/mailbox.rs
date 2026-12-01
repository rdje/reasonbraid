//! Live original receive retention, independent of restart DATA or paid gates.
use super::Node;
use crate::{MailboxOriginalReceive, MailboxWireOriginalData};
#[cfg(unix)]
pub use host::StartedMailboxHost;
#[cfg(unix)]
pub use host::{
    MailboxHostCallController, MailboxHostCycleController, MailboxHostCyclePhase,
    MailboxHostNextController, MailboxHostNextKind, MailboxHostNextStep,
    MailboxHostReportController, MailboxHostStartupController, ReadyMailboxHostCall,
};
#[cfg(unix)]
pub use host::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
pub use host::{MailboxHostCallSourcePhase, PreparedMailboxHostCallSource};
#[cfg(unix)]
pub use host::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
#[cfg(unix)]
pub use host::{MailboxHostOperatorSourcesPhase, PreparedMailboxHostOperatorSources};
use reasonbraid_core::{MailboxCommandId, RequestId};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

mod delivery;
pub use delivery::{MailboxDeliveryError, MailboxDeliveryProgress};
mod report_delivery;
pub use report_delivery::{
    MailboxReportDeliveryError, MailboxReportDeliveryPage, MailboxReportDeliveryProgress,
};
mod claim;
mod controller;
#[cfg(unix)]
mod poll_controller;
#[cfg(unix)]
pub use poll_controller::{
    MailboxPollController, MailboxPollProgress, MailboxWorkerController, MailboxWorkerProgress,
};
#[cfg(unix)]
mod prehost_controller;
pub use claim::{MailboxClaimError, MailboxClaimProgress};
#[cfg(unix)]
pub use prehost_controller::{MailboxCycleBuildError, MailboxCycleController, MailboxCyclePhase};
mod preparation;
pub use preparation::{MailboxPreparationError, PreparedMailboxOriginal};
mod closure;
pub(crate) use closure::NeverStartedMailboxOriginal;
pub use closure::{ClosedMailboxOriginal, MailboxBeforeDispatchReason, MailboxCloseError};
mod host;
#[cfg(unix)]
pub(in crate::node) use host::MailboxStartupFrames;
#[cfg(unix)]
pub(in crate::node) use host::MailboxWorkerInputs;
pub(crate) use host::{
    CompletedMailboxControllerRetirement, JoinedMailboxCompletion, NeverStartedMailboxHost,
};
#[cfg(unix)]
pub use host::{
    MailboxHostChannelPhase, MailboxHostEnvironmentPhase, MailboxHostSourcesPhase,
    PreparedMailboxHostChannel, PreparedMailboxHostEnvironment, PreparedMailboxHostSources,
};
#[cfg(unix)]
pub use host::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostLaunchPhase, MailboxHostReadyPhase, PreparedMailboxHostChild,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostLaunch, PreparedMailboxHostReady,
};
mod inspection;
pub use host::{
    MailboxHostAttachError, MailboxHostAttachment, MailboxHostCallLocalIntent,
    MailboxHostCallPhase, MailboxHostError, MailboxHostLocalIntent, MailboxHostLocalPhase,
    MailboxHostStartupCleanupPhase, MailboxHostStartupPhase, MailboxStartupCallData,
    MailboxStartupReadyData, PendingMailboxHostCall, PreparedMailboxHostStartup,
    PreparedSystemMailboxHostStartup,
};
pub use inspection::{
    MailboxInspectionError, MailboxLiveStage, MailboxOriginalHistory, MailboxOriginalObservation,
};

struct Original {
    receive: Arc<MailboxOriginalReceive>,
    delivery: tokio::sync::Mutex<()>,
    preparation: tokio::sync::Mutex<preparation::State>,
    // Retry queue only. It never substitutes for original completion proof.
    retirement_requested: std::sync::atomic::AtomicBool,
    #[cfg(unix)]
    cycle_controller_claimed: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    retirement_pause: Mutex<Option<host::terminal::RetirementPause>>,
}
#[derive(Default)]
struct Entries {
    commands: BTreeMap<MailboxCommandId, Arc<Original>>,
    requests: BTreeMap<RequestId, MailboxCommandId>,
}
#[derive(Default)]
pub(super) struct Runtime {
    entries: Mutex<Entries>,
    report_delivery: tokio::sync::Mutex<()>,
    controller: tokio::sync::Mutex<()>,
}

/// Live alias of the Node's retained actual receive, never a restored execution
/// owner. Dropping this handle does not remove the Node's original. No Clone,
/// serde reader, public constructor, dispatch or release method is supplied.
pub struct RetainedMailboxOriginal {
    runtime: Arc<Runtime>,
    original: Arc<Original>,
}
impl RetainedMailboxOriginal {
    pub fn data(&self) -> &MailboxWireOriginalData {
        self.original.receive.data()
    }
    pub fn request_id(&self) -> RequestId {
        self.data().request_id()
    }
    pub fn command_id(&self) -> MailboxCommandId {
        self.data().command().as_parts().command_id
    }
    /// Live registry provenance, including Node clones. No current lease/state,
    /// permission, journal/hold or producer eligibility follows from this query.
    pub fn is_retained_by(&self, node: &Node) -> bool {
        Arc::ptr_eq(&self.runtime, &node.mailbox)
    }
}
impl std::fmt::Debug for RetainedMailboxOriginal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RetainedMailboxOriginal")
            .field("request_id", &self.request_id())
            .field("command_id", &self.command_id())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxRetainRefusal {
    WrongNode,
    WrongChannel,
    DuplicateCommand,
    DuplicateRequest,
}
/// Refusal retains the actual rejected receive. The caller can recover it with
/// into_original; no implicit drop, row reconstruction or substitute is needed.
#[derive(Debug)]
pub struct MailboxRetainError {
    reason: MailboxRetainRefusal,
    original: MailboxOriginalReceive,
}
impl MailboxRetainError {
    pub fn reason(&self) -> MailboxRetainRefusal {
        self.reason
    }
    pub fn into_original(self) -> MailboxOriginalReceive {
        self.original
    }
}
impl std::fmt::Display for MailboxRetainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use MailboxRetainRefusal::*;
        f.write_str(match self.reason {
            WrongNode => "mailbox original belongs to another node",
            WrongChannel => "mailbox original belongs to another channel family",
            DuplicateCommand => "mailbox command already has a live original",
            DuplicateRequest => "mailbox request already has a live original",
        })
    }
}
impl std::error::Error for MailboxRetainError {}

impl Node {
    /// Synchronously register actual receive custody before any cancelable work.
    /// Offline/expired DATA can be retained; this starts nothing and checks no
    /// current permission. Actual current admission is a separate operation.
    /// Every refusal returns the rejected actual receive inside its error.
    pub fn retain_mailbox_original(
        &self,
        receive: MailboxOriginalReceive,
    ) -> Result<RetainedMailboxOriginal, MailboxRetainError> {
        let refuse = |reason, original| MailboxRetainError { reason, original };
        if receive.node_id() != self.node_id {
            return Err(refuse(MailboxRetainRefusal::WrongNode, receive));
        }
        if !receive.was_received_by(&self.channel) {
            return Err(refuse(MailboxRetainRefusal::WrongChannel, receive));
        }
        let request = receive.data().request_id();
        let command = receive.data().command().as_parts().command_id;
        let mut entries = self
            .mailbox
            .entries
            .lock()
            .expect("the mailbox retention lock is not poisoned");
        if entries.commands.contains_key(&command) {
            return Err(refuse(MailboxRetainRefusal::DuplicateCommand, receive));
        }
        if entries.requests.contains_key(&request) {
            return Err(refuse(MailboxRetainRefusal::DuplicateRequest, receive));
        }
        let original = Arc::new(Original {
            receive: Arc::new(receive),
            delivery: tokio::sync::Mutex::new(()),
            preparation: tokio::sync::Mutex::new(preparation::State::default()),
            retirement_requested: std::sync::atomic::AtomicBool::new(false),
            #[cfg(unix)]
            cycle_controller_claimed: std::sync::atomic::AtomicBool::new(false),
            #[cfg(test)]
            retirement_pause: Mutex::new(None),
        });
        entries.commands.insert(command, original.clone());
        entries.requests.insert(request, command);
        Ok(RetainedMailboxOriginal {
            runtime: self.mailbox.clone(),
            original,
        })
    }

    /// Find only a live original already present in this Node's private registry.
    /// An ID selects that existing object; no stored command/attempt/report or
    /// boolean can populate this registry or manufacture a missing original.
    pub fn pending_mailbox_original(
        &self,
        command: MailboxCommandId,
    ) -> Option<RetainedMailboxOriginal> {
        let original = self
            .mailbox
            .entries
            .lock()
            .expect("the mailbox retention lock is not poisoned")
            .commands
            .get(&command)
            .cloned()?;
        Some(RetainedMailboxOriginal {
            runtime: self.mailbox.clone(),
            original,
        })
    }
}

#[cfg(test)]
mod tests;
