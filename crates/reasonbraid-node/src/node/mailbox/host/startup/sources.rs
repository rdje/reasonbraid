//! Original-host retained source files; no interpreter, launch or paid permit.
use super::{MailboxHostError, PreparedMailboxHostStartup};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

mod environment;
mod files;
#[cfg(test)]
pub(super) use environment::{assert_original_channel, assert_original_environment};
pub use environment::{
    MailboxHostChannelPhase, MailboxHostEnvironmentPhase, PreparedMailboxHostChannel,
    PreparedMailboxHostEnvironment,
};
pub use environment::{MailboxHostLaunchPhase, PreparedMailboxHostLaunch};

// No Host/Startup backreference. The original startup retains this slot, while
// returned handles retain the actual startup and this same private slot.
pub(super) struct SourceSlot {
    files: OnceLock<files::WorkerSources>,
    held: AtomicBool,
    environment: OnceLock<Arc<environment::EnvironmentSlot>>,
}

/// As-of source-file observation, never runtime readiness or permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostSourcesPhase {
    Unclaimed,
    Claimed,
    Held,
}

/// Actual original-host file custody. No constructor from DATA/rows/phase,
/// Clone or serde. Interpreter/work/channel/Call and paid gates remain separate.
#[must_use = "retain original mailbox source custody through its consumer's cleanup"]
pub struct PreparedMailboxHostSources {
    startup: PreparedMailboxHostStartup,
    slot: Arc<SourceSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedMailboxHostSources { original files; no launch permit }")
    }
}
fn alias(
    startup: &PreparedMailboxHostStartup,
    slot: Arc<SourceSlot>,
) -> PreparedMailboxHostSources {
    PreparedMailboxHostSources {
        startup: PreparedMailboxHostStartup {
            host: startup.host.clone(),
            startup: startup.startup.clone(),
        },
        slot,
    }
}
async fn check(
    startup: &PreparedMailboxHostStartup,
    slot: &Arc<SourceSlot>,
) -> Result<(), MailboxHostError> {
    if !startup
        .startup
        .sources
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::SourcesIncomplete);
    }
    let files = slot
        .files
        .get()
        .ok_or(MailboxHostError::SourcesIncomplete)?;
    startup
        .startup
        .check_source_and_cut(&startup.host.context)?;
    files.check().map_err(MailboxHostError::Source)?;
    startup.check_local().await?;
    // Source and profile reads plus all SQL/state waits retain the first cut.
    files.check().map_err(MailboxHostError::Source)?;
    startup.startup.check_source_and_cut(&startup.host.context)
}

impl PreparedMailboxHostStartup {
    pub fn local_sources_phase(&self) -> MailboxHostSourcesPhase {
        match self.startup.sources.get() {
            None => MailboxHostSourcesPhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => MailboxHostSourcesPhase::Held,
            Some(_) => MailboxHostSourcesPhase::Claimed,
        }
    }

    /// Alias only an actual complete retained slot, including after handle loss.
    /// The returned owner still requires fresh original local/source checks.
    pub fn retained_source_files(&self) -> Option<PreparedMailboxHostSources> {
        let slot = self.startup.sources.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }

    /// Claim before the first await; open only the fixed compiled source set.
    /// Error/cancel retains the original claim and any stored files. This opens
    /// no interpreter/work, process, channel, provider or ordinary Node root.
    pub async fn prepare_source_files(
        &self,
    ) -> Result<PreparedMailboxHostSources, MailboxHostError> {
        let slot = Arc::new(SourceSlot {
            files: OnceLock::new(),
            held: AtomicBool::new(false),
            environment: OnceLock::new(),
        });
        self.startup
            .sources
            .set(slot.clone())
            .map_err(|_| MailboxHostError::SourcesClaimed)?;
        self.check_local().await?;
        let opened = files::WorkerSources::open(self.monotonic_deadline());
        self.startup.check_source_and_cut(&self.host.context)?;
        slot.files
            .set(opened.map_err(MailboxHostError::Source)?)
            .map_err(|_| MailboxHostError::SourcesIncomplete)?;
        check(self, &slot).await?;
        slot.held.store(true, Ordering::Release);
        Ok(alias(self, slot))
    }
}
impl PreparedMailboxHostSources {
    /// Current local/profile/file observation only, not server/Call permission.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::SourcesIncomplete);
        }
        check(&self.startup, &self.slot).await
    }
    /// Actual held file count DATA, excluding the two retained directories.
    pub fn source_count(&self) -> usize {
        self.slot
            .files
            .get()
            .expect("sealed complete source slot")
            .count()
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.startup.monotonic_deadline()
    }
    pub fn is_same_sources(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
}

#[cfg(test)]
pub(super) async fn assert_original_sources(
    startup: &PreparedMailboxHostStartup,
    writer: &sqlx::SqlitePool,
) -> PreparedMailboxHostSources {
    use std::time::Duration;
    assert_eq!(
        startup.local_sources_phase(),
        MailboxHostSourcesPhase::Unclaimed
    );
    assert!(startup.retained_source_files().is_none());
    let original_cut = startup.monotonic_deadline();
    let (left, right) = tokio::join!(
        startup.prepare_source_files(),
        startup.prepare_source_files()
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let (sources, error) = if let Ok(sources) = left {
        (sources, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::SourcesClaimed));
    assert_eq!(sources.source_count(), 80);
    assert_eq!(startup.local_sources_phase(), MailboxHostSourcesPhase::Held);
    assert_eq!(sources.monotonic_deadline(), original_cut);
    let alias = startup.retained_source_files().unwrap();
    assert!(sources.is_same_sources(&alias));
    drop(sources);
    assert_eq!(
        Arc::strong_count(&alias.slot),
        2,
        "only retained slot and actual returned alias"
    );
    alias.check_local().await.unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut waiting = Box::pin(alias.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut waiting)
            .await
            .is_err(),
        "actual original source check must reach the SQL wait"
    );
    drop(waiting); // Cancel only the waiting operation; it must not close sources.
    drop(alias);
    block.rollback().await.unwrap();
    let recovered = startup.retained_source_files().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.source_count(), 80);
    assert_eq!(recovered.monotonic_deadline(), original_cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    println!("mailbox source-file witness: {} actual compiled-snapshot source files and root/script directories retained on original startup; concurrent claim, actual lookup/handle loss and canceled current-check SQL wait preserve the same slot and first cut. No interpreter/work/worker/channel/Call/source-origin, paid permission or completion/accounting proof", recovered.source_count());
    recovered
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use environment::assert_original_launch;
