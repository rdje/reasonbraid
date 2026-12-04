//! Explicit original evidence resolution after direct-child cleanup.
use reasonbraid_core::UtcTimestamp;

use super::StoppedHostFixture;
use crate::{HostBudgetError, HostCallFact, HostCallUsage};

pub(super) struct FrozenResolution {
    usage: Option<HostCallUsage>,
    never_granted: bool,
    at: UtcTimestamp,
}
impl StoppedHostFixture<'_> {
    /// The original committed resolution record, not new spend permission or
    /// local/root settlement. Another actor's later proof may supersede it.
    pub fn resolved_fact(&self) -> Option<&HostCallFact> {
        self.resolved.as_ref()
    }

    /// Explicitly resolve this original stopped call, with no caller-supplied
    /// usage/receipt/reason. Freeze evidence/time before awaiting storage; a
    /// failed/canceled future leaves this owner available for the same retry.
    /// No potentially sent grant becomes Unused, and exit alone proves no usage.
    /// The canonical transaction checks original binding and marker atomically;
    /// late closed/expired proof renews no admission. Local root stays held.
    pub async fn resolve(&mut self) -> Result<&HostCallFact, HostBudgetError> {
        if self.resolved.is_none() {
            if self.resolution.is_none() {
                let usage = self
                    .owner
                    .completion
                    .as_ref()
                    .map(|completion| HostCallUsage {
                        input_tokens: completion.input_tokens(),
                        output_tokens: completion.output_tokens(),
                        ..HostCallUsage::default()
                    });
                let never_granted = !self.owner.grant_write_started;
                if usage.is_none() && never_granted && self.owner.started {
                    // No-grant proof needs the original fixed code/runtime
                    // throughout the stopped lifetime, not just an exit code.
                    self.owner
                        .files
                        .check()
                        .map_err(|_| HostBudgetError::Refused("stopped source custody changed"))?;
                    self.owner
                        .program
                        .as_ref()
                        .ok_or(HostBudgetError::Refused("stopped interpreter missing"))?
                        .check()
                        .map_err(|_| {
                            HostBudgetError::Refused("stopped interpreter custody changed")
                        })?;
                    if let Some(source) = &self.owner.source {
                        source.check_custody(&self.owner.control).map_err(|_| {
                            HostBudgetError::Refused("stopped original source custody changed")
                        })?;
                    }
                }
                self.resolution = Some(Box::new(FrozenResolution {
                    usage,
                    never_granted,
                    at: UtcTimestamp::now(),
                }));
            }
            let frozen = self
                .resolution
                .as_ref()
                .ok_or(HostBudgetError::Refused("original resolution missing"))?;
            let fact = self
                .owner
                .control
                .turn
                .node
                .journal
                .resolve_bound_host_call(
                    self.owner.control.turn.scope(),
                    self.owner.hold(),
                    frozen.usage.as_ref(),
                    frozen.never_granted,
                    frozen.at,
                )
                .await?;
            self.resolved = Some(fact);
        }
        self.resolved.as_ref().ok_or(HostBudgetError::Refused(
            "original resolution not committed",
        ))
    }
}
