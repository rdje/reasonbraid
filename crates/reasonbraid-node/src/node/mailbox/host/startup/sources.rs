//! Original-host retained source files; no interpreter, launch or paid permit.
use super::{
    MailboxHostError, OriginalStartup, PreparedMailboxHostStartup, PreparedSystemMailboxHostStartup,
};
#[cfg(unix)]
pub use environment::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
#[cfg(unix)]
pub use environment::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

mod environment;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use environment::assert_original_clock;
#[cfg(unix)]
pub(in crate::node) use environment::MailboxStartupFrames;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use environment::{
    assert_actual_ready, assert_missing_ready,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use environment::{
    assert_canceled_child_startup, assert_original_child,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use environment::{
    assert_canceled_input_send, assert_original_input,
};
mod files;
#[cfg(test)]
pub(super) use environment::{assert_original_channel, assert_original_environment};
pub use environment::{
    MailboxHostChannelPhase, MailboxHostEnvironmentPhase, PreparedMailboxHostChannel,
    PreparedMailboxHostEnvironment,
};
pub use environment::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostLaunchPhase, MailboxHostReadyPhase, PreparedMailboxHostChild,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostLaunch, PreparedMailboxHostReady,
};

// No Host/Startup backreference. The original startup retains this slot, while
// returned handles retain the actual startup and this same private slot.
pub(super) struct SourceSlot {
    files: OnceLock<Arc<files::WorkerSources>>,
    held: AtomicBool,
    environment: OnceLock<Arc<environment::EnvironmentSlot>>,
}
#[cfg(test)]
impl SourceSlot {
    pub(super) fn has_files_for_test(&self) -> bool {
        self.files.get().is_some()
    }
}

/// Actual terminal resources only. No Host/Startup/slot backreference, original
/// receive, budget, current local admission or source-origin permission.
pub(in crate::node) struct MailboxWorkerInputs {
    files: Arc<files::WorkerSources>,
    environment: Arc<crate::node::host_admission::MailboxWorkerEnvironment>,
    cut: Instant,
}
impl MailboxWorkerInputs {
    pub(in crate::node) fn matches_cut(&self, cut: Instant) -> bool {
        self.cut == cut
    }
    pub(in crate::node) fn check(&self) -> std::io::Result<()> {
        self.files.check()?;
        self.environment.check(self.cut)?;
        self.files.check()
    }
    pub(in crate::node) fn matches_launch(
        &self,
        environment: &crate::node::host_admission::MailboxWorkerEnvironment,
        cut: Instant,
    ) -> bool {
        std::ptr::eq(self.environment.as_ref(), environment) && self.cut == cut
    }
    #[cfg(test)]
    pub(in crate::node) fn is_same_inputs(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.files, &other.files)
            && Arc::ptr_eq(&self.environment, &other.environment)
            && self.cut == other.cut
    }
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
    startup: OriginalStartup,
    slot: Arc<SourceSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedMailboxHostSources { original files; no launch permit }")
    }
}
fn alias(startup: &OriginalStartup, slot: Arc<SourceSlot>) -> PreparedMailboxHostSources {
    PreparedMailboxHostSources {
        startup: startup.clone(),
        slot,
    }
}
async fn check(startup: &OriginalStartup, slot: &Arc<SourceSlot>) -> Result<(), MailboxHostError> {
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

impl OriginalStartup {
    fn local_sources_phase(&self) -> MailboxHostSourcesPhase {
        match self.startup.sources.get() {
            None => MailboxHostSourcesPhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => MailboxHostSourcesPhase::Held,
            Some(_) => MailboxHostSourcesPhase::Claimed,
        }
    }

    fn retained_source_files(&self) -> Option<PreparedMailboxHostSources> {
        let slot = self.startup.sources.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }

    async fn prepare_source_files(&self) -> Result<PreparedMailboxHostSources, MailboxHostError> {
        let slot = Arc::new(SourceSlot {
            files: OnceLock::new(),
            held: AtomicBool::new(false),
            environment: OnceLock::new(),
        });
        {
            let _gate = self.startup.lifecycle.preparing()?;
            self.startup
                .sources
                .set(slot.clone())
                .map_err(|_| MailboxHostError::SourcesClaimed)?;
        }
        self.check_local().await?;
        {
            let _gate = self.startup.lifecycle.preparing()?;
            let opened = files::WorkerSources::open(self.monotonic_deadline());
            self.startup.check_source_and_cut(&self.host.context)?;
            slot.files
                .set(Arc::new(opened.map_err(MailboxHostError::Source)?))
                .map_err(|_| MailboxHostError::SourcesIncomplete)?;
        }
        check(self, &slot).await?;
        {
            let _gate = self.startup.lifecycle.preparing()?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}

impl PreparedMailboxHostStartup {
    pub fn local_sources_phase(&self) -> MailboxHostSourcesPhase {
        OriginalStartup::new(&self.host, &self.startup).local_sources_phase()
    }

    /// Alias the completed original slot, including after handle loss.
    /// The returned owner still requires fresh original local/source checks.
    pub fn retained_source_files(&self) -> Option<PreparedMailboxHostSources> {
        OriginalStartup::new(&self.host, &self.startup).retained_source_files()
    }

    /// Claim once before any wait and open the fixed compiled source set.
    /// The original startup retains the claim and stored files on error.
    pub async fn prepare_source_files(
        &self,
    ) -> Result<PreparedMailboxHostSources, MailboxHostError> {
        OriginalStartup::new(&self.host, &self.startup)
            .prepare_source_files()
            .await
    }
}

impl PreparedSystemMailboxHostStartup {
    pub fn local_sources_phase(&self) -> MailboxHostSourcesPhase {
        OriginalStartup::new(&self.host, &self.startup).local_sources_phase()
    }

    /// Alias the system startup's completed original source slot.
    pub fn retained_source_files(&self) -> Option<PreparedMailboxHostSources> {
        OriginalStartup::new(&self.host, &self.startup).retained_source_files()
    }

    /// Claim the once-only original source slot and open its fixed files.
    pub async fn prepare_source_files(
        &self,
    ) -> Result<PreparedMailboxHostSources, MailboxHostError> {
        OriginalStartup::new(&self.host, &self.startup)
            .prepare_source_files()
            .await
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
    assert_eq!(sources.source_count(), files::reviewed_source_count());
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
    assert_eq!(recovered.source_count(), files::reviewed_source_count());
    assert_eq!(recovered.monotonic_deadline(), original_cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    println!("mailbox source-file witness: {} actual compiled-snapshot source files and root/script directories retained on original startup; concurrent claim, actual lookup/handle loss and canceled current-check SQL wait preserve the same slot and first cut. No interpreter/work/worker/channel/Call/source-origin, paid permission or completion/accounting proof", recovered.source_count());
    recovered
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod terminal_input_tests {
    use super::*;
    use crate::node::host_admission::{MailboxChannel, MailboxWorkerEnvironment};
    use std::time::Duration;

    fn fixed_child(lifetime: Duration) -> (MailboxChannel, Instant) {
        fixed_child_calls(lifetime, 1)
    }

    fn fixed_child_calls(lifetime: Duration, calls: u64) -> (MailboxChannel, Instant) {
        let cut = Instant::now() + lifetime;
        let environment = Arc::new(MailboxWorkerEnvironment::open(cut).unwrap());
        let inputs = MailboxWorkerInputs {
            files: Arc::new(files::WorkerSources::open(cut).unwrap()),
            environment: environment.clone(),
            cut,
        };
        let physical = MailboxChannel::create(calls, cut).unwrap();
        physical.bind_inputs(inputs).unwrap();
        physical.prepare_launch(&environment, cut).unwrap();
        (physical, cut)
    }

    #[test]
    fn actual_fixed_mailbox_child_is_once_owned_and_reaped_after_original_eof() {
        let (physical, cut) = fixed_child(Duration::from_secs(1));
        physical.start_child(cut).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        physical.native_child_for_test();
        physical.check_child(cut).unwrap();
        assert!(physical.start_child(cut).is_err());
        std::thread::sleep(
            cut.saturating_duration_since(Instant::now()) + Duration::from_millis(1),
        );
        assert_eq!(
            physical.check_child(cut).unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
        physical.finish_child().unwrap();
        physical.assert_native_cleanup_for_test(true);
        assert!(physical.check_child(cut).is_err());
        physical.finish_child().unwrap();
        println!("mailbox native-child witness: actual fixed installed Python/mailbox main stays unwaited before original bootstrap EOF, once-only spawn retains exact Child; EOF consumes direct wait/status1, cleanup still works after expired operation cut; no bootstrap/clock/Ready/Call/VM/provider/accounting proof");
    }

    #[test]
    fn actual_fixed_mailbox_clock_requires_original_transfer_exact_preface_and_first_cut() {
        for calls in [1, 8] {
            let (physical, cut) = fixed_child_calls(Duration::from_secs(25), calls);
            physical.start_child(cut).unwrap();
            assert!(physical.check_clock(cut).is_err());
            physical.bootstrap_clock(cut).unwrap();
            physical.assert_clock_for_test();
            assert_eq!(physical.capacity().unwrap(), calls as usize);
            assert!(physical.bootstrap_clock(cut).is_err());
            physical.check_clock(cut).unwrap();
            physical.set_inheritable_for_test(true);
            assert!(physical.check_clock(cut).is_err());
            physical.set_inheritable_for_test(false);
            physical.check_clock(cut).unwrap();
            assert!(physical.check_clock(Instant::now()).is_err());
            physical.finish_child().unwrap();
            physical.assert_native_cleanup_for_test(true);
        }
        let (physical, cut) = fixed_child(Duration::from_secs(5));
        physical.start_child(cut).unwrap();
        // Inject a deliberately wrong preface through the creator's still-held
        // actual pipe writer before its transfer. Never a fake positive clock.
        physical.inject_bad_clock_for_test();
        let error = physical.bootstrap_clock(cut).unwrap_err();
        assert!(error.to_string().contains("exact original mailbox clock"));
        assert!(physical.check_clock(cut).is_err());
        assert!(physical.bootstrap_clock(cut).is_err());
        physical.finish_child().unwrap();
        physical.assert_native_cleanup_for_test(true);
        println!("mailbox native-clock witness: real fixed child imports actual one/eight-slot creator transfer and emits exact mailbox clock; actual read retires publisher copies, repeat/cut/changed flags refuse. Wrong-preface native pipe injection refuses and actual EOF/direct wait closes same child; no fabricated positive, input/Ready/Call or paid/loaded-source qualification");
    }

    #[test]
    fn actual_mailbox_spawn_failure_keeps_original_builder_stdin_and_cause_until_cleanup() {
        let (physical, cut) = fixed_child(Duration::from_secs(5));
        let missing = reasonbraid_core::repository_root()
            .unwrap()
            .join("target")
            .join(format!("missing-mailbox-cwd-{}", uuid::Uuid::now_v7()));
        physical.inject_missing_cwd_for_test(&missing);
        let error = physical.start_child(cut).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(std::error::Error::source(&error).is_some());
        physical.assert_stdin_peer_for_test(true);
        assert!(physical.start_child(cut).is_err());
        physical.assert_stdin_peer_for_test(true);
        let (joined, result) = physical.finish_preparation();
        assert!(joined);
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::NotFound);
        physical.assert_stdin_peer_for_test(false);
        physical.assert_native_cleanup_for_test(false);
        println!("mailbox native-failure witness: actual missing-cwd spawn returns NotFound/no child; original cause and builder/stdin stay held through repeat refusal, exclusive cleanup releases stdin to EOF; no alternate spawn or paid authority");
    }

    #[test]
    fn exclusive_mailbox_drop_reaps_only_its_actual_direct_child() {
        let (physical, cut) = fixed_child(Duration::from_secs(5));
        physical.start_child(cut).unwrap();
        let id = physical.native_child_for_test();
        drop(physical);
        // This native observer never supplies ownership or signals a PID. The
        // original Child above supplied the only actual wait and was consumed.
        let pid = rustix::process::Pid::from_raw(i32::try_from(id).unwrap()).unwrap();
        assert_eq!(
            rustix::process::waitpid(Some(pid), rustix::process::WaitOptions::NOHANG).unwrap_err(),
            rustix::io::Errno::CHILD
        );
        println!("mailbox exclusive-drop witness: actual direct Child receives original bootstrap EOF and is reaped before terminal guard release; native parent observer ECHILD after exclusive Drop, no PID signal or descendant/accounting proof");
    }

    #[test]
    fn physical_mailbox_owner_retains_actual_terminal_guards_without_original_slot_backrefs() {
        let cut = Instant::now() + Duration::from_secs(5);
        let files = Arc::new(files::WorkerSources::open(cut).unwrap());
        let environment = Arc::new(MailboxWorkerEnvironment::open(cut).unwrap());
        let file_pin = Arc::downgrade(&files);
        let environment_pin = Arc::downgrade(&environment);
        let inputs = MailboxWorkerInputs {
            files: files.clone(),
            environment: environment.clone(),
            cut,
        };
        inputs.check().unwrap();
        assert!(inputs.matches_launch(&environment, cut));
        assert!(!inputs.matches_launch(&environment, cut + Duration::from_secs(1)));
        let foreign = MailboxWorkerEnvironment::open(cut).unwrap();
        assert!(!inputs.matches_launch(&foreign, cut));
        let physical = Arc::new(MailboxChannel::create(1, cut).unwrap());
        physical.bind_inputs(inputs).unwrap();
        let observer = physical.clone();
        drop(files);
        drop(environment);
        assert!(file_pin.upgrade().is_some());
        assert!(environment_pin.upgrade().is_some());
        physical.check(cut).unwrap();
        assert!(physical.prepare_launch(&foreign, cut).is_err());
        physical.check(cut).unwrap();
        drop(physical);
        assert!(file_pin.upgrade().is_some());
        assert!(environment_pin.upgrade().is_some());
        observer.check(cut).unwrap();
        drop(observer);
        assert!(file_pin.upgrade().is_none());
        assert!(environment_pin.upgrade().is_none());
        println!("mailbox terminal-input witness: last actual physical owner pins original source-file and installed-environment guards after outer guard aliases drop; foreign environment/renewed cut refuse; no Host/Startup/slot backreference or child/spending proof");
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use environment::assert_original_launch;

// Called only after original startup registration is closed.
pub(super) async fn finish_cleanup(slot: &SourceSlot) -> (bool, Result<(), MailboxHostError>) {
    match slot.environment.get() {
        Some(child) => environment::finish_cleanup(child).await,
        None => (true, Ok(())),
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use environment::assert_canceled_call_read;

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use environment::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
