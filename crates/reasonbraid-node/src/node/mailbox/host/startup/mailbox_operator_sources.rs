//! Original startup-retained private operator files, no key or work read.
use super::{MailboxHostError, PreparedMailboxHostStartup};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
pub(super) mod operator_files;
pub(super) use operator_files::OperatorFiles;

pub(super) struct OperatorSlot {
    files: OnceLock<Arc<OperatorFiles>>,
    held: AtomicBool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostOperatorSourcesPhase {
    Unclaimed,
    Claimed,
    Held,
}

/// Original selected operator file custody; no referenced key/work/asset opened.
/// No public constructor, Clone, serde or owner from copied settings/rows.
#[must_use = "retain original operator sources through their consumer's cleanup"]
pub struct PreparedMailboxHostOperatorSources {
    startup: PreparedMailboxHostStartup,
    slot: Arc<OperatorSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostOperatorSources {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .write_str("PreparedMailboxHostOperatorSources { held files; no key or source permit }")
    }
}
fn alias(
    startup: &PreparedMailboxHostStartup,
    slot: Arc<OperatorSlot>,
) -> PreparedMailboxHostOperatorSources {
    PreparedMailboxHostOperatorSources {
        startup: PreparedMailboxHostStartup {
            host: startup.host.clone(),
            startup: startup.startup.clone(),
        },
        slot,
    }
}
pub(super) async fn check(
    startup: &PreparedMailboxHostStartup,
    slot: &Arc<OperatorSlot>,
) -> Result<(), MailboxHostError> {
    if !startup
        .startup
        .operator
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::OperatorSourcesIncomplete);
    }
    let files = slot
        .files
        .get()
        .ok_or(MailboxHostError::OperatorSourcesIncomplete)?;
    startup
        .startup
        .check_source_and_cut(&startup.host.context)?;
    files.check().map_err(MailboxHostError::Source)?;
    startup.check_local().await?;
    files.check().map_err(MailboxHostError::Source)?;
    startup.startup.check_source_and_cut(&startup.host.context)
}
impl PreparedMailboxHostStartup {
    pub fn local_operator_sources_phase(&self) -> MailboxHostOperatorSourcesPhase {
        match self.startup.operator.get() {
            None => MailboxHostOperatorSourcesPhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => {
                MailboxHostOperatorSourcesPhase::Held
            }
            Some(_) => MailboxHostOperatorSourcesPhase::Claimed,
        }
    }
    /// Complete-only actual alias; no current/source-use permission.
    pub fn retained_operator_sources(&self) -> Option<PreparedMailboxHostOperatorSources> {
        let slot = self.startup.operator.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim before awaits; read only the original startup's selected two private
    /// operator files, never a supplied profile, credential/work path or cut.
    pub async fn prepare_operator_sources(
        &self,
    ) -> Result<PreparedMailboxHostOperatorSources, MailboxHostError> {
        let slot = Arc::new(OperatorSlot {
            files: OnceLock::new(),
            held: AtomicBool::new(false),
        });
        {
            let _gate = self.startup.lifecycle.preparing()?;
            self.startup
                .operator
                .set(slot.clone())
                .map_err(|_| MailboxHostError::OperatorSourcesClaimed)?;
        }
        self.check_local().await?;
        {
            let _gate = self.startup.lifecycle.preparing()?;
            let files = OperatorFiles::open(self.profile()).map_err(MailboxHostError::Source)?;
            slot.files
                .set(Arc::new(files))
                .map_err(|_| MailboxHostError::OperatorSourcesIncomplete)?;
        }
        check(self, &slot).await?;
        {
            let _gate = self.startup.lifecycle.preparing()?;
            self.startup.check_source_and_cut(&self.host.context)?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}
impl PreparedMailboxHostOperatorSources {
    pub(super) fn source_slot(
        &self,
        startup: &PreparedMailboxHostStartup,
    ) -> Result<Arc<OperatorSlot>, MailboxHostError> {
        if !Arc::ptr_eq(&self.startup.host, &startup.host)
            || !Arc::ptr_eq(&self.startup.startup, &startup.startup)
        {
            return Err(MailboxHostError::ForeignOriginal);
        }
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::OperatorSourcesIncomplete);
        }
        Ok(self.slot.clone())
    }
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::OperatorSourcesIncomplete);
        }
        check(&self.startup, &self.slot).await
    }
    fn files(&self) -> &OperatorFiles {
        self.slot.files.get().expect("sealed held operator sources")
    }
    /// Immutable references only; no named directory or key has been opened.
    pub fn runtime_attempts(&self) -> &str {
        self.files().runtime_attempts()
    }
    pub fn provider_attempts(&self) -> &str {
        self.files().provider_attempts()
    }
    pub fn credential_reference(&self) -> (&str, &str) {
        self.files().credential_reference()
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.startup.monotonic_deadline()
    }
    pub fn is_same_operator_sources(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
}
impl OperatorSlot {
    pub(super) fn terminal_files(&self) -> Result<Arc<OperatorFiles>, MailboxHostError> {
        if !self.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::OperatorSourcesIncomplete);
        }
        let files = self
            .files
            .get()
            .ok_or(MailboxHostError::OperatorSourcesIncomplete)?;
        files.check().map_err(MailboxHostError::Source)?;
        Ok(files.clone())
    }

    pub(super) fn credential_reference(&self) -> Result<(&str, &str), MailboxHostError> {
        if !self.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::OperatorSourcesIncomplete);
        }
        Ok(self
            .files
            .get()
            .ok_or(MailboxHostError::OperatorSourcesIncomplete)?
            .credential_reference())
    }

    pub(super) fn certificate_references(&self) -> Result<(&str, &str), MailboxHostError> {
        if !self.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::OperatorSourcesIncomplete);
        }
        let files = self
            .files
            .get()
            .ok_or(MailboxHostError::OperatorSourcesIncomplete)?;
        Ok((files.provider_attempts(), files.credential_reference().0))
    }

    pub(super) fn request_settings(&self) -> Result<(&str, &str), MailboxHostError> {
        if !self.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::OperatorSourcesIncomplete);
        }
        let files = self
            .files
            .get()
            .ok_or(MailboxHostError::OperatorSourcesIncomplete)?;
        Ok((files.provider_attempts(), files.model()))
    }
}

#[cfg(test)]
pub(super) async fn assert_original_operator_sources(
    startup: &PreparedMailboxHostStartup,
    writer: &sqlx::SqlitePool,
) {
    use std::time::Duration;
    let cut = startup.monotonic_deadline();
    let (left, right) = tokio::join!(
        startup.prepare_operator_sources(),
        startup.prepare_operator_sources()
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let (held, error) = if let Ok(held) = left {
        (held, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::OperatorSourcesClaimed));
    assert_eq!(
        startup.local_operator_sources_phase(),
        MailboxHostOperatorSourcesPhase::Held
    );
    let recovered = startup.retained_operator_sources().unwrap();
    assert!(held.is_same_operator_sources(&recovered));
    drop(held);
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(recovered.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    drop(checking);
    drop(recovered);
    block.rollback().await.unwrap();
    let recovered = startup.retained_operator_sources().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.monotonic_deadline(), cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    assert!(recovered.credential_reference().0.ends_with("unopened.key"));
    println!("mailbox operator-source witness: same actual original startup retains two private read-only runtime/provider files; concurrent claim/complete alias/handle loss/canceled current SQL check preserve original source/cut. Referenced attempts/key/asset/certificate are DATA only here, no key/work/VM/provider/source-use/paid/accounting permit");
}
