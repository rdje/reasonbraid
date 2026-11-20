//! Original once source-preparation budget binding, never a source-use grant.
use super::{Call, Host, MailboxHostCallLocalIntent, MailboxHostError};
use crate::MailboxHostCallHold;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

// Retained by actual Call. No Host/Call backreference or credential/source owner.
pub(super) struct SourceSlot {
    held: AtomicBool,
    cut: Instant,
    associated: OnceLock<()>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostCallSourcePhase {
    Unclaimed,
    Claimed,
    Held,
}

/// Same actual original local call intent and its once binding. No Clone,
/// serde, DATA/row constructor, native source or credential/paid permission.
#[must_use = "retain original budget/source binding through actual source resolution"]
pub struct PreparedMailboxHostCallSource {
    intent: MailboxHostCallLocalIntent,
    slot: Arc<SourceSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostCallSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostCallSource { original binding; no source permit }")
    }
}
fn alias(
    intent: &MailboxHostCallLocalIntent,
    slot: Arc<SourceSlot>,
) -> PreparedMailboxHostCallSource {
    PreparedMailboxHostCallSource {
        intent: MailboxHostCallLocalIntent {
            host: intent.host.clone(),
            call: intent.call.clone(),
            data: intent.data.clone(),
            recorded_at: intent.recorded_at,
        },
        slot,
    }
}
async fn check(
    intent: &MailboxHostCallLocalIntent,
    slot: &Arc<SourceSlot>,
) -> Result<(), MailboxHostError> {
    if !intent
        .call
        .source
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::CallSourceIncomplete);
    }
    if Instant::now() >= slot.cut {
        return Err(MailboxHostError::Expired);
    }
    {
        let calls = intent.host.calls.lock().await;
        if !calls
            .get(&intent.call.id)
            .is_some_and(|actual| Arc::ptr_eq(actual, &intent.call))
        {
            return Err(MailboxHostError::CallSourceIncomplete);
        }
    }
    intent.check_local().await?;
    // Current local checks follow the registry wait; no wait renews the cut.
    if Instant::now() >= slot.cut {
        return Err(MailboxHostError::Expired);
    }
    if intent.host.context.runtime.upgrade().is_none() {
        return Err(MailboxHostError::RuntimeGone);
    }
    Ok(())
}
impl MailboxHostCallLocalIntent {
    pub fn local_source_phase(&self) -> MailboxHostCallSourcePhase {
        match self.call.source.get() {
            None => MailboxHostCallSourcePhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => MailboxHostCallSourcePhase::Held,
            Some(_) => MailboxHostCallSourcePhase::Claimed,
        }
    }
    /// Alias a complete actual source-preparation binding, not a row/phase.
    pub fn retained_source_binding(&self) -> Option<PreparedMailboxHostCallSource> {
        let slot = self.call.source.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim before current/SQL waits. The cut was captured at call reservation
    /// invocation; no fresh clock/root/hold/source or credential is created here.
    pub async fn prepare_source_binding(
        &self,
    ) -> Result<PreparedMailboxHostCallSource, MailboxHostError> {
        let slot = Arc::new(SourceSlot {
            held: AtomicBool::new(false),
            cut: self.call.cut,
            associated: OnceLock::new(),
        });
        self.call
            .source
            .set(slot.clone())
            .map_err(|_| MailboxHostError::CallSourceClaimed)?;
        check(self, &slot).await?;
        slot.held.store(true, Ordering::Release);
        Ok(alias(self, slot))
    }
}
impl PreparedMailboxHostCallSource {
    /// Actual retained hold DATA, never a native/source-use grant or usage proof.
    pub fn hold(&self) -> &MailboxHostCallHold {
        &self.intent.data
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.slot.cut
    }
    pub fn is_same_source_binding(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::CallSourceIncomplete);
        }
        check(&self.intent, &self.slot).await
    }
}

#[cfg(test)]
pub(in crate::node::mailbox) async fn assert_original_source_binding(
    intent: &MailboxHostCallLocalIntent,
    writer: &sqlx::SqlitePool,
) {
    use std::time::Duration;
    let cut = intent.call.cut;
    assert_eq!(
        intent.local_source_phase(),
        MailboxHostCallSourcePhase::Unclaimed
    );
    let (left, right) = tokio::join!(
        intent.prepare_source_binding(),
        intent.prepare_source_binding()
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let (held, error) = if let Ok(held) = left {
        (held, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::CallSourceClaimed));
    assert_eq!(held.hold(), intent.hold());
    assert_eq!(held.monotonic_deadline(), cut);
    let alias = intent.retained_source_binding().unwrap();
    assert!(held.is_same_source_binding(&alias));
    drop(held);
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(alias.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    drop(checking);
    drop(alias);
    block.rollback().await.unwrap();
    let alias = intent.retained_source_binding().unwrap();
    alias.check_local().await.unwrap();
    assert_eq!(alias.monotonic_deadline(), cut);
    assert_eq!(Arc::strong_count(&alias.slot), 2);
    assert_eq!(
        intent.local_source_phase(),
        MailboxHostCallSourcePhase::Held
    );
    let bound = alias.original_binding(&intent.host).unwrap();
    assert!(bound.permits(1024, 2));
    assert!(!bound.permits(1025, 2));
    assert!(!bound.permits(1, 3));
    bound.claim().unwrap();
    assert!(matches!(
        bound.claim(),
        Err(MailboxHostError::CallSourceClaimed)
    ));
    bound.check(&intent.host).await.unwrap();
    assert_eq!(bound.cut(), cut);
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(bound.check(&intent.host));
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    tokio::time::sleep_until(tokio::time::Instant::from_std(
        cut + Duration::from_millis(1),
    ))
    .await;
    block.rollback().await.unwrap();
    assert!(matches!(checking.await, Err(MailboxHostError::Expired)));
    assert_eq!(alias.monotonic_deadline(), cut);
    assert!(intent
        .retained_source_binding()
        .unwrap()
        .is_same_source_binding(&alias));
    println!("mailbox original-call source-binding witness: actual retained original call/hold/intent once binding, complete aliases/handle loss/canceled current SQL check preserve real slot/full hold/call cut captured before reservation waits. Actual SQL held until after first call cut refuses on return, no renewal/current grant from Held DATA. Terminal actual budget association once claim/duplicate/max request/output checks and same-host current SQL expiry pass, no Host ref retained by terminal binding. No key/native request/source-use/producer/paid/accounting proof");
}
#[cfg(test)]
pub(in crate::node::mailbox) async fn assert_canceled_source_binding(
    intent: Arc<MailboxHostCallLocalIntent>,
    writer: &sqlx::SqlitePool,
) {
    use std::time::Duration;
    let cut = intent.call.cut;
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let preparing = intent.clone();
    let pending = tokio::spawn(async move { preparing.prepare_source_binding().await });
    tokio::time::timeout(Duration::from_secs(5), async {
        while intent.local_source_phase() == MailboxHostCallSourcePhase::Unclaimed {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    block.rollback().await.unwrap();
    assert_eq!(
        intent.local_source_phase(),
        MailboxHostCallSourcePhase::Claimed
    );
    assert!(intent.retained_source_binding().is_none());
    assert!(matches!(
        intent.prepare_source_binding().await,
        Err(MailboxHostError::CallSourceClaimed)
    ));
    assert_eq!(intent.call.cut, cut);
    assert_eq!(intent.call.held.get(), Some(intent.hold()));
    println!("mailbox canceled-call source-binding witness: actual original claimed slot survives factory cancellation during original SQL, no complete alias/retry/new hold/source/key; same first call cut/whole hold retained");
}

// Terminal actual references retained by the request input slot, never Host.
// The reverse association is a once marker only, so no ownership cycle exists.
pub(in crate::node::mailbox::host) struct BoundCallSource {
    call: Arc<Call>,
    slot: Arc<SourceSlot>,
}
impl PreparedMailboxHostCallSource {
    pub(in crate::node::mailbox::host) fn original_binding(
        &self,
        host: &Arc<Host>,
    ) -> Result<BoundCallSource, MailboxHostError> {
        if !Arc::ptr_eq(host, &self.intent.host) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::CallSourceIncomplete);
        }
        Ok(BoundCallSource {
            call: self.intent.call.clone(),
            slot: self.slot.clone(),
        })
    }
}
impl BoundCallSource {
    pub(in crate::node::mailbox::host) fn is_same_call(&self, call: &Arc<Call>) -> bool {
        Arc::ptr_eq(&self.call, call)
    }
    pub(in crate::node::mailbox::host) fn claim(&self) -> Result<(), MailboxHostError> {
        self.slot
            .associated
            .set(())
            .map_err(|_| MailboxHostError::CallSourceClaimed)
    }
    pub(in crate::node::mailbox::host) fn cut(&self) -> Instant {
        self.slot.cut
    }
    pub(in crate::node::mailbox::host) fn permits(&self, request_bytes: u64, output: u64) -> bool {
        request_bytes <= self.call.maximum.request_bytes()
            && self
                .call
                .maximum
                .dimensions()
                .output_tokens
                .is_some_and(|cap| output <= cap)
    }
    pub(in crate::node::mailbox::host) async fn check(
        &self,
        host: &Arc<Host>,
    ) -> Result<(), MailboxHostError> {
        if self.slot.associated.get().is_none() {
            return Err(MailboxHostError::CallSourceIncomplete);
        }
        // Alias the same actual retained objects; never reconstruct from rows.
        let intent = MailboxHostCallLocalIntent {
            host: host.clone(),
            call: self.call.clone(),
            data: self
                .call
                .held
                .get()
                .ok_or(MailboxHostError::CallSourceIncomplete)?
                .clone(),
            recorded_at: *self
                .call
                .intent_at
                .get()
                .ok_or(MailboxHostError::CallSourceIncomplete)?,
        };
        check(&intent, &self.slot).await
    }
    /// Pure report bounds against this retained original maximum. Unknown
    /// counts remain unknown; this supplies no settlement/refund authority.
    pub(in crate::node::mailbox::host) fn permits_completion_report(
        &self,
        calls: u64,
        input: Option<u64>,
        output: Option<u64>,
        response_bytes: u64,
    ) -> bool {
        let maximum = self.call.maximum.dimensions();
        calls == 1
            && maximum.calls.is_some_and(|cap| calls <= cap)
            && input.is_none_or(|count| maximum.input_tokens.is_some_and(|cap| count <= cap))
            && output.is_none_or(|count| maximum.output_tokens.is_some_and(|cap| count <= cap))
            && response_bytes > 0
            && response_bytes <= self.call.maximum.response_bytes()
    }
}
