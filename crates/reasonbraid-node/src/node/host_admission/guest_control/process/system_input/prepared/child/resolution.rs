//! Freeze original joined system-source evidence before metadata storage waits.
use super::*;
use crate::{HostBudgetError, HostCallUsage};
use reasonbraid_core::UtcTimestamp;

pub(super) struct FrozenResolution {
    usage: Option<HostCallUsage>,
    never_granted: bool,
    at: UtcTimestamp,
}

impl StoppedGuestSystemSource<'_> {
    /// Saved original canonical fact, possibly Unknown. This grants no root
    /// settlement, successful retirement or permission for another call.
    pub fn resolved_fact(&self) -> Option<&HostCallFact> {
        self.resolved.as_ref()
    }

    /// Resolve only this actual joined source with no caller usage or reason.
    /// Freeze evidence/time before awaiting the atomic original-scope/hold and
    /// marker transaction; cancellation/failure retries the same metadata intent.
    /// Any durable marker without completion remains conservatively Unknown.
    pub async fn resolve(&mut self) -> Result<&HostCallFact, HostBudgetError> {
        if self.resolved.is_none() {
            if self.resolution.is_none() {
                let usage = self.owner.completion().map(|data| HostCallUsage {
                    input_tokens: data.input_tokens(),
                    output_tokens: data.output_tokens(),
                    ..HostCallUsage::default()
                });
                let never_granted = !self.owner.grant_write_started;
                if usage.is_none() && never_granted && self.owner.started {
                    // Actual stopped fixed-code/interpreter/input custody is
                    // required; copied flags or a successful exit cannot prove
                    // that the original producer never received a grant.
                    let p = self.owner.prepared();
                    p.input.check_custody().map_err(|_| {
                        HostBudgetError::Refused("stopped original system input custody changed")
                    })?;
                    p.files.check().map_err(|_| {
                        HostBudgetError::Refused("stopped original system source custody changed")
                    })?;
                    self.owner
                        .program
                        .as_ref()
                        .ok_or(HostBudgetError::Refused(
                            "stopped system interpreter missing",
                        ))?
                        .check()
                        .map_err(|_| {
                            HostBudgetError::Refused("stopped system interpreter custody changed")
                        })?;
                }
                self.resolution = Some(Box::new(FrozenResolution {
                    usage,
                    never_granted,
                    at: UtcTimestamp::now(),
                }));
            }
            let frozen = self.resolution.as_ref().ok_or(HostBudgetError::Refused(
                "original system resolution missing",
            ))?;
            let p = self.owner.prepared();
            let turn = p.input.custody.turn();
            let fact = turn
                .node
                .journal
                .resolve_bound_host_call(
                    turn.scope(),
                    self.hold(),
                    frozen.usage.as_ref(),
                    frozen.never_granted,
                    frozen.at,
                )
                .await?;
            self.resolved = Some(fact);
        }
        self.resolved.as_ref().ok_or(HostBudgetError::Refused(
            "original system resolution not committed",
        ))
    }
}
