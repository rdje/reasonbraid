//! Actual original call slots, retained before local/SQL waits. No source permit.
use super::{Host, LocalStage, MailboxHostError, MailboxHostLocalIntent};
use crate::{HostBudgetLimits, MailboxHostCallHold};
use chrono::{DateTime, Utc};
use reasonbraid_core::MailboxCallId;
use std::collections::hash_map::Entry;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
mod call_source_binding;
pub(super) use call_source_binding::BoundCallSource;
#[cfg(test)]
pub(in crate::node::mailbox) use call_source_binding::{
    assert_canceled_source_binding, assert_original_source_binding,
};
pub use call_source_binding::{MailboxHostCallSourcePhase, PreparedMailboxHostCallSource};

// A practical retained-object ceiling in addition to the original call budget.
// This is an operational bound, not a measured byte-exact RAM guarantee.
const MAX_RETAINED_CALLS: usize = 1024;

/// As-of private slot observation, never a paid-start or usage receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostCallPhase {
    Allocating,
    Held,
    IntentClaimed,
    IntentRecorded,
}

// The host retains every unresolved slot. The slot owns no strong Host/Node
// reference, so handles can retain both without creating a registry cycle.
pub(super) struct Call {
    id: MailboxCallId,
    maximum: HostBudgetLimits,
    phase: Mutex<MailboxHostCallPhase>,
    held: OnceLock<MailboxHostCallHold>,
    intent_at: OnceLock<DateTime<Utc>>,
    cut: Instant,
    source: OnceLock<Arc<call_source_binding::SourceSlot>>,
}

/// One actual returned pending call, not a snapshot-derived replacement owner.
/// Dropping/canceling it leaves the original slot and maximum retained.
#[must_use = "retain original pending call until separate lifecycle resolution"]
pub struct PendingMailboxHostCall {
    host: Arc<Host>,
    call: Arc<Call>,
    data: MailboxHostCallHold,
}
impl std::fmt::Debug for PendingMailboxHostCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PendingMailboxHostCall { original retained slot; no source permit }")
    }
}

/// One original local possible-dispatch intent. No Clone/serde/public constructor
/// or lookup from data. Actual source/current admission/join proof remains separate.
#[must_use = "retain original call intent through actual source/lifecycle resolution"]
pub struct MailboxHostCallLocalIntent {
    host: Arc<Host>,
    call: Arc<Call>,
    data: MailboxHostCallHold,
    recorded_at: DateTime<Utc>,
}
impl std::fmt::Debug for MailboxHostCallLocalIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostCallLocalIntent { original local intent; no paid-start permit }")
    }
}

impl MailboxHostLocalIntent {
    /// Count all retained allocations, including canceled/failed/uncertain ones.
    /// This observation supplies no remaining budget or slot-release permission.
    pub async fn retained_call_count(&self) -> usize {
        self.host.calls.lock().await.len()
    }

    /// Retain a private slot/key/maximum before the first local or SQL wait.
    /// No new root reservation, generic host scope or source is created. Failed
    /// or uncertain allocation remains counted until separate trusted proof.
    pub async fn reserve_local_call(
        &self,
        maximum: HostBudgetLimits,
    ) -> Result<PendingMailboxHostCall, MailboxHostError> {
        let claimed_at = Instant::now();
        let requested = MailboxHostCallHold::checked_maximum(maximum)?;
        let limit = MailboxHostCallHold::checked_root(&self.host.context.hold)?;
        let call = {
            let mut calls = self.host.calls.lock().await;
            self.host.context.check_open()?;
            if std::time::Instant::now() >= self.host.context.cut {
                return Err(MailboxHostError::Expired);
            }
            if self.host.context.runtime.upgrade().is_none() {
                return Err(MailboxHostError::RuntimeGone);
            }
            let cut = claimed_at
                .checked_add(Duration::from_secs(
                    maximum
                        .dimensions()
                        .wall_clock_seconds
                        .ok_or(MailboxHostError::CallCapacity)?,
                ))
                .ok_or(MailboxHostError::Expired)?
                .min(self.host.context.cut);
            if Instant::now() >= cut {
                return Err(MailboxHostError::Expired);
            }
            let count = u64::try_from(calls.len()).map_err(|_| MailboxHostError::CallCapacity)?;
            if calls.len() >= MAX_RETAINED_CALLS || count >= self.host.context.hold.held.calls {
                return Err(MailboxHostError::CallCapacity);
            }
            let mut total = requested;
            for retained in calls.values() {
                for (total, amount) in total
                    .iter_mut()
                    .zip(MailboxHostCallHold::checked_maximum(retained.maximum)?)
                {
                    *total = total
                        .checked_add(amount)
                        .ok_or(MailboxHostError::CallCapacity)?;
                }
            }
            if total.iter().zip(limit).any(|(total, limit)| *total > limit) {
                return Err(MailboxHostError::CallCapacity);
            }
            let id = MailboxCallId::new();
            let Entry::Vacant(entry) = calls.entry(id) else {
                return Err(MailboxHostError::CallConflict);
            };
            let call = Arc::new(Call {
                id,
                maximum,
                phase: Mutex::new(MailboxHostCallPhase::Allocating),
                held: OnceLock::new(),
                intent_at: OnceLock::new(),
                cut,
                source: OnceLock::new(),
            });
            entry.insert(call.clone());
            call
        };
        self.check_local().await?;
        let c = &self.host.context;
        let data = c
            .journal
            .reserve_mailbox_host_call(&c.hold, call.id, &c.policy_file, call.maximum)
            .await?;
        if data.call_id() != call.id || data.maximum() != call.maximum {
            return Err(MailboxHostError::CallConflict);
        }
        // Retain returned data before another awaited check can be canceled.
        call.held
            .set(data.clone())
            .map_err(|_| MailboxHostError::CallConflict)?;
        let mut phase = call.phase.lock().await;
        if *phase != MailboxHostCallPhase::Allocating {
            return Err(MailboxHostError::CallConflict);
        }
        self.check_local().await?;
        *phase = MailboxHostCallPhase::Held;
        Ok(PendingMailboxHostCall {
            host: self.host.clone(),
            call: call.clone(),
            data,
        })
    }
}

impl PendingMailboxHostCall {
    pub fn hold(&self) -> &MailboxHostCallHold {
        &self.data
    }
    pub async fn local_phase(&self) -> MailboxHostCallPhase {
        *self.call.phase.lock().await
    }

    /// Consume this pending handle, claiming the exact slot before any further
    /// wait. Error/cancel retains the slot/maximum/observed data and grants no
    /// retry, refund, native source start or inferred completion.
    pub async fn record_local_intent(self) -> Result<MailboxHostCallLocalIntent, MailboxHostError> {
        {
            let mut phase = self.call.phase.lock().await;
            if *phase != MailboxHostCallPhase::Held || self.call.held.get() != Some(&self.data) {
                return Err(MailboxHostError::CallConflict);
            }
            *phase = MailboxHostCallPhase::IntentClaimed;
        }
        let c = &self.host.context;
        c.check_local(LocalStage::Dispatched).await?;
        let recorded_at = c
            .journal
            .record_mailbox_host_call_dispatch(&c.hold, &c.policy_file, &self.data)
            .await?;
        self.call
            .intent_at
            .set(recorded_at)
            .map_err(|_| MailboxHostError::CallConflict)?;
        let mut phase = self.call.phase.lock().await;
        if *phase != MailboxHostCallPhase::IntentClaimed {
            return Err(MailboxHostError::CallConflict);
        }
        c.check_local(LocalStage::Dispatched).await?;
        *phase = MailboxHostCallPhase::IntentRecorded;
        Ok(MailboxHostCallLocalIntent {
            host: self.host.clone(),
            call: self.call.clone(),
            data: self.data,
            recorded_at,
        })
    }
}

impl MailboxHostCallLocalIntent {
    pub fn hold(&self) -> &MailboxHostCallHold {
        &self.data
    }
    pub fn recorded_at(&self) -> DateTime<Utc> {
        self.recorded_at
    }
    pub async fn local_phase(&self) -> MailboxHostCallPhase {
        *self.call.phase.lock().await
    }
    /// As-of original local check only; current source/server/producer admission
    /// must run separately at its actual irreversible boundary.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        let phase = self.call.phase.lock().await;
        if *phase != MailboxHostCallPhase::IntentRecorded
            || self.call.held.get() != Some(&self.data)
            || self.call.intent_at.get() != Some(&self.recorded_at)
        {
            return Err(MailboxHostError::CallConflict);
        }
        self.host.context.check_local(LocalStage::Dispatched).await
    }
}
