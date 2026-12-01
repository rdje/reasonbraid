//! Original local profile preparation; no worker/channel or producer permission.
use super::{
    Context, Host, LocalStage, MailboxHostAttachment, MailboxHostError, MailboxHostLocalIntent,
};
use crate::{
    GuestMailboxProfile, GuestSystemMailboxProfile, HeldGuestMailboxProfile,
    HeldGuestSystemMailboxProfile,
};
#[cfg(unix)]
pub use sources::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
#[cfg(unix)]
pub use sources::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

mod frame;
pub use frame::{MailboxStartupCallData, MailboxStartupReadyData};
mod mailbox_cleanup;
pub(in crate::node::mailbox) use mailbox_cleanup::JoinedMailboxStartup;
pub use mailbox_cleanup::MailboxHostStartupCleanupPhase;
#[cfg(unix)]
mod mailbox_operator_sources;
#[cfg(unix)]
pub use mailbox_operator_sources::{
    MailboxHostOperatorSourcesPhase, PreparedMailboxHostOperatorSources,
};
#[cfg(unix)]
mod sources;
#[cfg(unix)]
pub(in crate::node) use sources::MailboxStartupFrames;
#[cfg(unix)]
pub(in crate::node) use sources::MailboxWorkerInputs;
#[cfg(unix)]
pub use sources::{
    MailboxHostChannelPhase, MailboxHostEnvironmentPhase, MailboxHostSourcesPhase,
    PreparedMailboxHostChannel, PreparedMailboxHostEnvironment, PreparedMailboxHostSources,
};
#[cfg(unix)]
pub use sources::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostLaunchPhase, MailboxHostReadyPhase, PreparedMailboxHostChild,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostLaunch, PreparedMailboxHostReady,
};

/// As-of local observation. ProfileHeld authenticates no worker or readiness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostStartupPhase {
    Unclaimed,
    Claimed,
    ProfileHeld,
}

#[derive(Clone)]
enum StartupProfile {
    Fixture(Arc<HeldGuestMailboxProfile>),
    System(Arc<HeldGuestSystemMailboxProfile>),
}

impl StartupProfile {
    fn binding(&self) -> (&str, &str, Duration) {
        match self {
            Self::Fixture(held) => {
                let profile = held.profile();
                (
                    profile.runtime_profile(),
                    profile.provider_profile(),
                    profile.startup_lifetime(),
                )
            }
            Self::System(held) => {
                let profile = held.profile();
                (
                    profile.runtime_profile(),
                    profile.provider_profile(),
                    profile.startup_lifetime(),
                )
            }
        }
    }

    fn check_source(&self) -> io::Result<()> {
        match self {
            Self::Fixture(held) => held.check_source(),
            Self::System(held) => held.check_source(),
        }
    }

    fn call_lifetime(&self) -> Duration {
        match self {
            Self::Fixture(held) => held.profile().call_lifetime(),
            Self::System(held) => held.profile().call_lifetime(),
        }
    }
}

// Retained by the original Host before the first await. No strong Host/Node
// backreference: losing a caller keeps custody without a registry cycle.
pub(super) struct Startup {
    lifecycle: mailbox_cleanup::Lifecycle,
    claimed_at: Instant,
    profile: OnceLock<StartupProfile>,
    cut: OnceLock<Instant>,
    prepared: AtomicBool,
    #[cfg(unix)]
    sources: OnceLock<Arc<sources::SourceSlot>>,
    #[cfg(unix)]
    operator: OnceLock<Arc<mailbox_operator_sources::OperatorSlot>>,
}

impl Startup {
    fn new() -> Self {
        Self {
            lifecycle: mailbox_cleanup::Lifecycle::default(),
            claimed_at: Instant::now(),
            profile: OnceLock::new(),
            cut: OnceLock::new(),
            prepared: AtomicBool::new(false),
            #[cfg(unix)]
            sources: OnceLock::new(),
            #[cfg(unix)]
            operator: OnceLock::new(),
        }
    }

    fn check_source_and_cut(&self, context: &Context) -> Result<(), MailboxHostError> {
        self.lifecycle.check_open()?;
        let cut = self.cut.get().ok_or(MailboxHostError::StartupIncomplete)?;
        let profile = self
            .profile
            .get()
            .ok_or(MailboxHostError::StartupIncomplete)?;
        profile.check_source().map_err(MailboxHostError::Source)?;
        if Instant::now() >= *cut {
            return Err(MailboxHostError::Expired);
        }
        if context.runtime.upgrade().is_none() {
            return Err(MailboxHostError::RuntimeGone);
        }
        Ok(())
    }

    async fn check_local(&self, context: &Context) -> Result<(), MailboxHostError> {
        self.check_source_and_cut(context)?;
        context.check_local(LocalStage::Dispatched).await?;
        // The SQL/state waits and filesystem reads cannot renew either cut.
        self.check_source_and_cut(context)
    }

    fn fixture_profile(&self) -> Result<&Arc<HeldGuestMailboxProfile>, MailboxHostError> {
        match self.profile.get() {
            Some(StartupProfile::Fixture(held)) => Ok(held),
            _ => Err(MailboxHostError::StartupIncomplete),
        }
    }

    async fn check_prepared(self: &Arc<Self>, host: &Host) -> Result<(), MailboxHostError> {
        if !host
            .startup
            .get()
            .is_some_and(|held| Arc::ptr_eq(held, self))
            || !self.prepared.load(Ordering::Acquire)
        {
            return Err(MailboxHostError::StartupIncomplete);
        }
        self.check_local(&host.context).await
    }
}

// Both typed startup handles lead to the same retained producer lifecycle.
#[cfg(unix)]
#[derive(Clone)]
struct OriginalStartup {
    host: Arc<Host>,
    startup: Arc<Startup>,
}

#[cfg(unix)]
impl OriginalStartup {
    fn new(host: &Arc<Host>, startup: &Arc<Startup>) -> Self {
        Self {
            host: host.clone(),
            startup: startup.clone(),
        }
    }

    fn attachment(&self) -> MailboxHostAttachment {
        MailboxHostAttachment {
            host: self.host.clone(),
        }
    }

    fn monotonic_deadline(&self) -> Instant {
        *self.startup.cut.get().expect("sealed original startup cut")
    }

    fn call_lifetime(&self) -> Result<Duration, MailboxHostError> {
        self.startup
            .profile
            .get()
            .map(StartupProfile::call_lifetime)
            .ok_or(MailboxHostError::StartupIncomplete)
    }

    fn fixture_profile(&self) -> Result<&GuestMailboxProfile, MailboxHostError> {
        Ok(self.startup.fixture_profile()?.profile())
    }

    async fn check_local(&self) -> Result<(), MailboxHostError> {
        self.startup.check_prepared(&self.host).await
    }
}

/// One returned preparation for this original host's retained profile slot.
/// No public constructor, Clone, serde or factory from observations/rows.
/// This owns no worker, runtime, channel, Ready/Call or provider credential.
#[must_use = "retain the original startup preparation through its consumer's cleanup"]
pub struct PreparedMailboxHostStartup {
    host: Arc<Host>,
    startup: Arc<Startup>,
}

impl std::fmt::Debug for PreparedMailboxHostStartup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedMailboxHostStartup { original profile custody; no launch permit }")
    }
}

/// Original system-trust profile preparation for one actual mailbox host.
#[must_use = "retain the original system startup through its consumer's cleanup"]
pub struct PreparedSystemMailboxHostStartup {
    host: Arc<Host>,
    startup: Arc<Startup>,
}

impl std::fmt::Debug for PreparedSystemMailboxHostStartup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedSystemMailboxHostStartup { original system profile custody }")
    }
}

impl MailboxHostAttachment {
    /// Phase DATA only. Failed/canceled claims stay retained, never reset.
    pub fn local_startup_phase(&self) -> MailboxHostStartupPhase {
        match self.host.startup.get() {
            None => MailboxHostStartupPhase::Unclaimed,
            Some(startup) if startup.prepared.load(Ordering::Acquire) => {
                MailboxHostStartupPhase::ProfileHeld
            }
            Some(_) => MailboxHostStartupPhase::Claimed,
        }
    }
}

impl MailboxHostLocalIntent {
    /// Claim once before local/SQL waits; use only trusted operator input.
    /// Error/cancel keeps the original slot/full hold. No implicit retry,
    /// source launch, fresh server admission or known-unused proof follows.
    pub async fn prepare_local_startup(
        &self,
        profile_file: &str,
    ) -> Result<PreparedMailboxHostStartup, MailboxHostError> {
        let startup = self
            .prepare_startup(profile_file, |name| {
                GuestMailboxProfile::hold_file(name)
                    .map(|held| StartupProfile::Fixture(Arc::new(held)))
            })
            .await?;
        Ok(PreparedMailboxHostStartup {
            host: self.host.clone(),
            startup,
        })
    }

    /// Select the version 2 system profile through the same original startup slot.
    pub async fn prepare_local_system_startup(
        &self,
        profile_file: &str,
    ) -> Result<PreparedSystemMailboxHostStartup, MailboxHostError> {
        let startup = self
            .prepare_startup(profile_file, |name| {
                GuestSystemMailboxProfile::hold_file(name)
                    .map(|held| StartupProfile::System(Arc::new(held)))
            })
            .await?;
        Ok(PreparedSystemMailboxHostStartup {
            host: self.host.clone(),
            startup,
        })
    }

    async fn prepare_startup(
        &self,
        profile_file: &str,
        hold: fn(&str) -> io::Result<StartupProfile>,
    ) -> Result<Arc<Startup>, MailboxHostError> {
        crate::configuration_path::relative(profile_file).map_err(MailboxHostError::Source)?;
        self.host.context.check_open()?;
        let startup = Arc::new(Startup::new());
        self.host
            .startup
            .set(startup.clone())
            .map_err(|_| MailboxHostError::StartupClaimed)?;
        self.check_local().await?;
        {
            let _gate = startup.lifecycle.preparing()?;
            let profile = hold(profile_file).map_err(MailboxHostError::Source)?;
            let (runtime, provider, lifetime) = profile.binding();
            let policy = &self.host.context.hold.policy;
            if runtime != policy.runtime_profile() || provider != policy.provider_profile() {
                return Err(MailboxHostError::ProfileMismatch);
            }
            // Include all time already spent awaiting initial admission and reading
            // the profile; loading/rechecking never starts another lifetime.
            let cut = startup
                .claimed_at
                .checked_add(lifetime)
                .ok_or(MailboxHostError::Expired)?
                .min(self.host.context.cut);
            startup
                .profile
                .set(profile)
                .map_err(|_| MailboxHostError::StartupIncomplete)?;
            startup
                .cut
                .set(cut)
                .map_err(|_| MailboxHostError::StartupIncomplete)?;
        }
        startup.check_local(&self.host.context).await?;
        {
            let _gate = startup.lifecycle.preparing()?;
            startup.prepared.store(true, Ordering::Release);
        }
        Ok(startup)
    }
}

impl PreparedMailboxHostStartup {
    /// Alias the same original host, never another intent or preparation.
    pub fn attachment(&self) -> MailboxHostAttachment {
        MailboxHostAttachment {
            host: self.host.clone(),
        }
    }

    /// Immutable operator DATA; no current attestation or execution permission.
    pub fn profile(&self) -> &GuestMailboxProfile {
        self.startup
            .fixture_profile()
            .expect("sealed held fixture profile")
            .profile()
    }

    pub fn monotonic_deadline(&self) -> Instant {
        *self.startup.cut.get().expect("sealed original startup cut")
    }

    /// As-of original local/policy/source checks only. Actual server, fixed
    /// worker/Call/credential, native joins and paid admission remain separate.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        self.startup.check_prepared(&self.host).await
    }
}

impl PreparedSystemMailboxHostStartup {
    /// Alias the same original mailbox host.
    pub fn attachment(&self) -> MailboxHostAttachment {
        MailboxHostAttachment {
            host: self.host.clone(),
        }
    }

    /// Immutable version 2 settings for the original startup.
    pub fn profile(&self) -> &GuestSystemMailboxProfile {
        match self.startup.profile.get() {
            Some(StartupProfile::System(held)) => held.profile(),
            _ => unreachable!("sealed held system profile"),
        }
    }

    pub fn monotonic_deadline(&self) -> Instant {
        *self.startup.cut.get().expect("sealed original startup cut")
    }

    /// Recheck the retained source and the actual original local policy.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        self.startup.check_prepared(&self.host).await
    }
}

#[cfg(test)]
fn profile_file(
    intent: &MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
    name: &str,
) -> String {
    use std::os::unix::fs::PermissionsExt;
    let root = reasonbraid_core::repository_root().unwrap();
    let base = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let policy = &intent.host.context.hold.policy;
    let data = serde_json::json!({
        "version":1,"profile":"darwin_arm64_serial_mailbox",
        "runtime_profile":policy.runtime_profile(),"provider_profile":policy.provider_profile(),
        "artifacts":format!("{base}/artifacts"),"certificate":format!("{base}/certificate.pem"),
        "host_control_port":4312,"fixture_port":4313,
        "startup_lifetime_ms":25000,"call_lifetime_ms":1000
    });
    let path = fixture.join(name);
    std::fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    path.strip_prefix(&root).unwrap().to_str().unwrap().into()
}

// Called only by the existing actual original HTTP/SQLite preparation control.
// No synthetic row, copied profile or private helper constructs a host owner.
#[cfg(test)]
pub(in crate::node::mailbox) async fn assert_original_startup_profile(
    intent: &MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
    writer: &sqlx::SqlitePool,
    policy_path: &std::path::Path,
    policy_data: &serde_json::Value,
) {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;
    let name = profile_file(intent, fixture, "startup-profile.json");
    let host = intent.attachment();
    let first_cut = host.monotonic_deadline();
    assert_eq!(
        host.local_startup_phase(),
        MailboxHostStartupPhase::Unclaimed
    );
    let before = Instant::now();
    let (left, right) = tokio::join!(
        intent.prepare_local_startup(&name),
        intent.prepare_local_startup(&name)
    );
    assert_ne!(left.is_ok(), right.is_ok());
    let (startup, refusal) = if let Ok(startup) = left {
        (startup, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(refusal, MailboxHostError::StartupClaimed));
    let cut = startup.monotonic_deadline();
    assert!(cut <= first_cut);
    assert!(cut >= before && cut <= Instant::now() + startup.profile().startup_lifetime());
    assert!(startup.attachment().is_same_host(&host));
    assert_eq!(
        host.local_startup_phase(),
        MailboxHostStartupPhase::ProfileHeld
    );
    assert!(matches!(
        intent.prepare_local_system_startup(&name).await,
        Err(MailboxHostError::StartupClaimed)
    ));
    startup.check_local().await.unwrap();
    startup.check_local().await.unwrap();
    frame::assert_startup_wire(&startup, fixture, writer).await;
    #[cfg(unix)]
    let sources = sources::assert_original_sources(&startup, writer).await;
    #[cfg(unix)]
    let environment = sources::assert_original_environment(sources, writer).await;
    #[cfg(unix)]
    let channel = sources::assert_original_channel(environment, writer).await;
    #[cfg(unix)]
    let launch = sources::assert_original_launch(channel, writer).await;
    #[cfg(unix)]
    let child = sources::assert_original_child(launch, writer).await;
    #[cfg(unix)]
    let clock = sources::assert_original_clock(child, writer).await;
    #[cfg(unix)]
    let input = sources::assert_original_input(clock, writer).await;
    assert_eq!(startup.monotonic_deadline(), cut);
    assert_eq!(host.monotonic_deadline(), first_cut);

    let mut disabled = policy_data.clone();
    disabled["enabled"] = serde_json::json!(false);
    std::fs::write(policy_path, serde_json::to_vec(&disabled).unwrap()).unwrap();
    #[cfg(unix)]
    let denied = input.check_local().await;
    #[cfg(not(unix))]
    let denied = startup.check_local().await;
    std::fs::write(policy_path, serde_json::to_vec(policy_data).unwrap()).unwrap();
    assert!(matches!(denied, Err(MailboxHostError::Budget(_))));
    startup.check_local().await.unwrap();

    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    #[cfg(unix)]
    let mut checking = Box::pin(input.check_local());
    #[cfg(not(unix))]
    let mut checking = Box::pin(startup.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err(),
        "original SQL wait must be reached"
    );
    let path = reasonbraid_core::repository_root().unwrap().join(&name);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::rename(&path, fixture.join("original-startup-profile.json")).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    block.rollback().await.unwrap();
    assert!(
        matches!(checking.await, Err(MailboxHostError::Source(_))),
        "changed name must be checked again after the SQL wait"
    );
    assert_eq!(
        host.local_startup_phase(),
        MailboxHostStartupPhase::ProfileHeld
    );
    assert_eq!(host.monotonic_deadline(), first_cut);
    assert!(matches!(
        intent.prepare_local_startup(&name).await,
        Err(MailboxHostError::StartupClaimed)
    ));
    assert_eq!(startup.profile().fixture_port(), 4313);
    #[cfg(unix)]
    input.finish_child_cleanup().await.unwrap();
    host.finish_local_startup_cleanup().await.unwrap();
    assert_eq!(
        host.local_startup_cleanup_phase(),
        MailboxHostStartupCleanupPhase::Joined
    );
    assert!(matches!(
        startup.check_local().await,
        Err(MailboxHostError::StartupClosed)
    ));
    #[cfg(unix)]
    assert!(matches!(
        startup.prepare_source_files().await,
        Err(MailboxHostError::StartupClosed)
    ));
    host.finish_local_startup_cleanup().await.unwrap();
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) async fn assert_canceled_mailbox_child_startup(
    intent: &MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
) {
    sources::assert_canceled_child_startup(intent, fixture).await;
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) async fn assert_canceled_mailbox_input_send(
    intent: &MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
) {
    sources::assert_canceled_input_send(intent, fixture).await;
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) async fn assert_missing_mailbox_ready(
    intent: &MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
) {
    let name = profile_file(intent, fixture, "missing-ready-profile.json");
    let startup = intent.prepare_local_startup(&name).await.unwrap();
    let sources = startup.prepare_source_files().await.unwrap();
    let environment = sources.prepare_environment().await.unwrap();
    let channel = environment.prepare_channel().await.unwrap();
    let launch = channel.prepare_launch().await.unwrap();
    let child = launch.start_child().await.unwrap();
    let clock = child.receive_startup_clock().await.unwrap();
    let input = clock.send_startup_input().await.unwrap();
    sources::assert_missing_ready(input).await;
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) async fn assert_native_mailbox_ready(
    input: crate::PreparedMailboxHostInput,
    writer: &sqlx::SqlitePool,
) -> crate::PreparedMailboxHostReady {
    sources::assert_actual_ready(input, writer).await
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) async fn assert_native_mailbox_ready_refusal(
    input: crate::PreparedMailboxHostInput,
) {
    sources::assert_missing_ready(input).await;
}

#[cfg(test)]
pub(in crate::node::mailbox) async fn assert_canceled_startup_profile(
    intent: &Arc<MailboxHostLocalIntent>,
    fixture: &reasonbraid_core::fixture::Fixture,
    writer: &sqlx::SqlitePool,
) {
    use std::time::Duration;
    let name = profile_file(intent, fixture, "canceled-startup-profile.json");
    let host = intent.attachment();
    let first_cut = host.monotonic_deadline();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let preparing = intent.clone();
    let chosen_name = name.clone();
    let task = tokio::spawn(async move { preparing.prepare_local_startup(&chosen_name).await });
    tokio::time::timeout(Duration::from_secs(5), async {
        while host.local_startup_phase() == MailboxHostStartupPhase::Unclaimed {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    // No complete startup/profile alias exists, and cleanup cannot need SQL.
    host.finish_local_startup_cleanup().await.unwrap();
    assert_eq!(
        host.local_startup_cleanup_phase(),
        MailboxHostStartupCleanupPhase::Joined
    );
    block.rollback().await.unwrap();
    assert_eq!(host.local_startup_phase(), MailboxHostStartupPhase::Claimed);
    assert!(
        host.host.startup.get().unwrap().profile.get().is_none(),
        "cancellation during the first local SQL check precedes profile I/O"
    );
    assert_eq!(host.monotonic_deadline(), first_cut);
    assert!(matches!(
        intent.prepare_local_startup(&name).await,
        Err(MailboxHostError::StartupClaimed)
    ));
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) async fn assert_canceled_mailbox_sources(
    intent: &MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
    writer: &sqlx::SqlitePool,
) {
    use std::time::Duration;
    let name = profile_file(intent, fixture, "canceled-source-profile.json");
    let startup = intent.prepare_local_startup(&name).await.unwrap();
    let cut = startup.monotonic_deadline();
    let host = startup.attachment();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut preparing = Box::pin(startup.prepare_source_files());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut preparing)
            .await
            .is_err()
    );
    assert_eq!(
        startup.local_sources_phase(),
        MailboxHostSourcesPhase::Claimed
    );
    assert!(startup.retained_source_files().is_none());
    assert!(!startup.startup.sources.get().unwrap().has_files_for_test());
    // Close while the actual factory still awaits original SQL, without any
    // returned source owner. No current/SQL wait is permitted in cleanup.
    host.finish_local_startup_cleanup().await.unwrap();
    assert_eq!(
        host.local_startup_cleanup_phase(),
        MailboxHostStartupCleanupPhase::Joined
    );
    block.rollback().await.unwrap();
    assert!(matches!(
        preparing.await,
        Err(MailboxHostError::StartupClosed)
    ));
    assert!(!startup.startup.sources.get().unwrap().has_files_for_test());
    assert!(startup.retained_source_files().is_none());
    assert!(matches!(
        startup.prepare_source_files().await,
        Err(MailboxHostError::StartupClosed)
    ));
    assert_eq!(startup.monotonic_deadline(), cut);
    drop(startup);
    host.finish_local_startup_cleanup().await.unwrap();
    println!("mailbox incomplete-source cleanup witness: same original attachment closes retained Claimed/no-file source factory while actual SQL is blocked; no complete alias or new factory, resumed factory refuses before file I/O, repeated attachment-only cleanup needs no admission/cut. Full original hold/cut unchanged, Joined DATA grants no dropped-FD/unused/paid/accounting proof");
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) async fn assert_native_canceled_mailbox_call_read(
    ready: PreparedMailboxHostReady,
    host: &MailboxHostAttachment,
) {
    sources::assert_canceled_call_read(ready, host).await;
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) async fn assert_native_operator_sources(
    startup: &PreparedMailboxHostStartup,
    writer: &sqlx::SqlitePool,
) {
    mailbox_operator_sources::assert_original_operator_sources(startup, writer).await;
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use sources::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
