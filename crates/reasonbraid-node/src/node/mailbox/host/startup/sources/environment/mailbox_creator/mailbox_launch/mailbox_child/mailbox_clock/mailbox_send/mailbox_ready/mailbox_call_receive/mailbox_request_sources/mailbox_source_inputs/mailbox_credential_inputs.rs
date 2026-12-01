//! Actual original private credential custody. No key getter or source grant.
use super::{alias as input_alias, current, MailboxHostError, PreparedMailboxHostSourceInputs};
use crate::node::host_admission::MailboxSourceEnvironment;
use crate::node::mailbox::host::startup::sources::files::WorkerSources;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
mod mailbox_credential_file;
use mailbox_credential_file::HeldMailboxCredential;

mod mailbox_credential_cell;
use mailbox_credential_cell::CredentialCell;
mod mailbox_source_jobs;
mod mailbox_source_registry;
use mailbox_source_registry::SourceRegistry;
mod mailbox_consumer;
mod system_input_files;
pub use mailbox_consumer::PreparedMailboxHostConsumer;

pub(super) struct CredentialSlot {
    // Registry requests original stop before the slot releases its key alias.
    source_jobs: Arc<SourceRegistry>,
    files: Arc<CredentialCell>,
    version: String,
    held: AtomicBool,
    consumer_held: AtomicBool,
    consumer_clock_held: AtomicBool,
    consumer_preparation_held: AtomicBool,
    consumer_certificate: OnceLock<Arc<mailbox_consumer::certificate::CertificateSlot>>,
    consumer_sources: OnceLock<Arc<ConsumerSources>>,
    system_input_files: OnceLock<system_input_files::SystemInputFilesSlot>,
}
// Terminal source FDs only; no Host, key, Call or native-job backreference.
struct ConsumerSources {
    files: OnceLock<Arc<WorkerSources>>,
    held: AtomicBool,
    environment: OnceLock<Arc<ConsumerEnvironment>>,
}
// The untouched actual builder and terminal resources, no original slot/root.
struct ConsumerEnvironment {
    resource: OnceLock<Arc<MailboxSourceEnvironment>>,
    command: Mutex<Option<crate::node::host_admission::MailboxSourceBuilder>>,
    held: AtomicBool,
}
impl ConsumerEnvironment {
    fn check(&self) -> Result<(), MailboxHostError> {
        let resource = self
            .resource
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        resource.check().map_err(MailboxHostError::Source)?;
        self.command
            .lock()
            .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?
            .as_ref()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .check()
            .map_err(MailboxHostError::Source)?;
        resource.check().map_err(MailboxHostError::Source)
    }
}
impl CredentialSlot {
    fn new(files: Arc<CredentialCell>, version: &str) -> Self {
        Self {
            source_jobs: SourceRegistry::new(files.clone()),
            files,
            version: version.into(),
            held: AtomicBool::new(false),
            consumer_certificate: OnceLock::new(),
            consumer_sources: OnceLock::new(),
            system_input_files: OnceLock::new(),
            consumer_held: AtomicBool::new(false),
            consumer_clock_held: AtomicBool::new(false),
            consumer_preparation_held: AtomicBool::new(false),
        }
    }

    fn check(&self) -> Result<(), MailboxHostError> {
        self.files.check()
    }
    pub(super) fn close(&self) -> io::Result<()> {
        let stopped = self.source_jobs.request_stop();
        if !self.source_jobs.cleanup_joined() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "original source jobs must join before credential storage closes",
            ));
        }
        let closed = self.files.close();
        stopped
            .map_err(|error| io::Error::new(error.kind(), error))
            .and(closed)
    }
    pub(super) fn stop_source_jobs(&self) -> Result<(), Arc<io::Error>> {
        self.source_jobs.request_stop()
    }
    pub(super) async fn join_source_jobs(&self) -> Result<(), Arc<io::Error>> {
        self.source_jobs.cleanup().await
    }
    pub(super) fn cleanup_joined(&self) -> bool {
        self.source_jobs_joined() && self.files.is_closed()
    }
    pub(super) fn source_jobs_joined(&self) -> bool {
        self.source_jobs.cleanup_joined()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostCredentialInputsPhase {
    Unclaimed,
    Claimed,
    Held,
    Closing,
    Closed,
}

/// Original validated input slot and its actual private key lease. No Clone,
/// serde, DATA constructor, key content getter, source-use or paid permission.
#[must_use = "retain original credential lease through actual consumer cleanup"]
pub struct PreparedMailboxHostCredentialInputs {
    inputs: PreparedMailboxHostSourceInputs,
    slot: Arc<CredentialSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostCredentialInputs {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .write_str("PreparedMailboxHostCredentialInputs { original private lease; redacted }")
    }
}
fn alias(
    inputs: &PreparedMailboxHostSourceInputs,
    slot: Arc<CredentialSlot>,
) -> PreparedMailboxHostCredentialInputs {
    PreparedMailboxHostCredentialInputs {
        inputs: input_alias(&inputs.request, inputs.slot.clone()),
        slot,
    }
}
async fn check(
    inputs: &PreparedMailboxHostSourceInputs,
    slot: &Arc<CredentialSlot>,
) -> Result<(), MailboxHostError> {
    if !inputs
        .slot
        .credential
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::CredentialInputsIncomplete);
    }
    slot.check()?;
    inputs.check_local().await?;
    slot.check()?;
    current(inputs.monotonic_deadline())
}
impl PreparedMailboxHostSourceInputs {
    pub fn local_credential_inputs_phase(&self) -> MailboxHostCredentialInputsPhase {
        match self.slot.credential.get() {
            None => MailboxHostCredentialInputsPhase::Unclaimed,
            Some(slot) if slot.files.is_closed() => MailboxHostCredentialInputsPhase::Closed,
            Some(slot) if slot.files.is_closing() => MailboxHostCredentialInputsPhase::Closing,
            Some(slot) if slot.held.load(Ordering::Acquire) => {
                MailboxHostCredentialInputsPhase::Held
            }
            Some(_) => MailboxHostCredentialInputsPhase::Claimed,
        }
    }
    /// Alias only complete actual custody, including a later closed lease. Its
    /// phase/version is DATA; current use always requires the original checks.
    pub fn retained_credential_inputs(&self) -> Option<PreparedMailboxHostCredentialInputs> {
        let slot = self.slot.credential.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim the original fixture key before SQL waits. The validated request/operator/
    /// budget/certificate guards and first cut choose every input. No caller
    /// path, key, DATA owner, replacement deadline or reservation is accepted.
    pub async fn prepare_credential_inputs(
        &self,
    ) -> Result<PreparedMailboxHostCredentialInputs, MailboxHostError> {
        self.slot.fixture_certificate()?;
        self.prepare_credential().await
    }

    /// Claim the original protected system key from its certificate-free input.
    /// Key location, version, request and cut come from that same original.
    pub async fn prepare_system_credential_inputs(
        &self,
    ) -> Result<PreparedMailboxHostCredentialInputs, MailboxHostError> {
        if !matches!(self.slot.certificate.get(), Some(None)) {
            return Err(MailboxHostError::SourceInputsIncomplete);
        }
        self.prepare_credential().await
    }

    async fn prepare_credential(
        &self,
    ) -> Result<PreparedMailboxHostCredentialInputs, MailboxHostError> {
        let child = &self.request.received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let (_, version) = self.request.slot.operator.credential_reference()?;
        let files = Arc::new(CredentialCell::new());
        let slot = Arc::new(CredentialSlot::new(files, version));
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            self.slot
                .credential
                .set(slot.clone())
                .map_err(|_| MailboxHostError::CredentialInputsClaimed)?;
        }
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            current(self.monotonic_deadline())?;
            if slot.files.is_closing() {
                return Err(MailboxHostError::CredentialInputsClosed);
            }
            let (path, version) = self.request.slot.operator.credential_reference()?;
            let body = self
                .slot
                .body
                .get()
                .ok_or(MailboxHostError::SourceInputsIncomplete)?;
            let key = HeldMailboxCredential::open(path, version, body, self.monotonic_deadline())
                .map_err(MailboxHostError::Source)?;
            slot.files.store(key)?; // Actual guard retained before final SQL waits.
        }
        check(self, &slot).await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            slot.check()?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(self.monotonic_deadline())?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}
/// Actual one-shot anonymous key stdin tied to its original terminal borrow.
/// No Clone/serde, public key bytes/FD getter or native consumer permission.
#[must_use = "retain the key-stdin loan through the actual fixed consumer cleanup"]
pub struct PreparedMailboxHostCredentialStdin<'cell> {
    // Declaration order closes the private pipe before releasing key storage.
    reader: std::io::PipeReader,
    borrowed: mailbox_credential_cell::CredentialBorrow<'cell>,
}
impl std::fmt::Debug for PreparedMailboxHostCredentialStdin<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .write_str("PreparedMailboxHostCredentialStdin { private borrowed pipe; redacted }")
    }
}
impl PreparedMailboxHostCredentialStdin<'_> {
    /// Internal fixed publisher, never a header/FD getter or a grant. The
    /// actual original factory must derive and retain both owners before use.
    pub(in crate::node) fn publish_source_control(
        &self,
        control: &mut crate::node::host_admission::MailboxSourceControl,
        cut: std::time::Instant,
    ) -> Result<(), MailboxHostError> {
        self.check()?;
        control
            .publish_header(&self.reader, cut)
            .map_err(MailboxHostError::Source)?;
        self.check()
    }
    /// Physical key/cut/closing and actual pipe flags only, not Node admission.
    pub fn check(&self) -> Result<(), MailboxHostError> {
        use rustix::fs::{fcntl_getfl, OFlags};
        use rustix::io::{fcntl_getfd, FdFlags};
        self.borrowed.check()?;
        let flags = fcntl_getfl(&self.reader).map_err(|e| MailboxHostError::Source(e.into()))?;
        let descriptor =
            fcntl_getfd(&self.reader).map_err(|e| MailboxHostError::Source(e.into()))?;
        if flags & OFlags::ACCMODE != OFlags::RDONLY || !descriptor.contains(FdFlags::CLOEXEC) {
            return Err(MailboxHostError::CredentialInputsIncomplete);
        }
        self.borrowed.check()
    }
}

impl PreparedMailboxHostCredentialInputs {
    /// Retain the fixed actual source-main closure on this original credential
    /// slot before final SQL waits. No caller record/path/main/cut is accepted.
    /// The returned count is observation DATA, never source-use permission.
    /// Cancellation leaves an unreissuable claim and any opened guards retained.
    pub async fn prepare_consumer_sources(&self) -> Result<usize, MailboxHostError> {
        let child = &self.inputs.request.received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let slot = Arc::new(ConsumerSources {
            files: OnceLock::new(),
            held: AtomicBool::new(false),
            environment: OnceLock::new(),
        });
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            self.slot.consumer_sources.set(slot.clone()).map_err(|_| {
                MailboxHostError::Source(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "original mailbox consumer sources already claimed",
                ))
            })?;
        }
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            self.slot.check()?;
            let files = WorkerSources::open_consumer(self.monotonic_deadline())
                .map_err(MailboxHostError::Source)?;
            slot.files
                .set(Arc::new(files))
                .map_err(|_| MailboxHostError::CredentialInputsClaimed)?;
        }
        let files = slot
            .files
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        files.check().map_err(MailboxHostError::Source)?;
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            self.slot.check()?;
            files.check().map_err(MailboxHostError::Source)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(self.monotonic_deadline())?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(files.count())
    }
    /// Check the same completed claim and actual original inputs after waits.
    /// This checks retained custody; it starts no child and grants no dispatch.
    pub async fn check_consumer_sources(&self) -> Result<(), MailboxHostError> {
        let slot = self
            .slot
            .consumer_sources
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        let files = slot
            .files
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        files.check().map_err(MailboxHostError::Source)?;
        self.check_local().await?;
        files.check().map_err(MailboxHostError::Source)?;
        current(self.monotonic_deadline())
    }

    /// Claim the fixed source environment and untouched builder before waits.
    /// Actual resources stay on this original source claim if the caller is
    /// canceled. No command/stdio/path/cut argument, native Child or dispatch.
    pub async fn prepare_consumer_environment(&self) -> Result<(), MailboxHostError> {
        let sources = self
            .slot
            .consumer_sources
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        let child = &self.inputs.request.received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let slot = Arc::new(ConsumerEnvironment {
            resource: OnceLock::new(),
            command: Mutex::new(None),
            held: AtomicBool::new(false),
        });
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            sources.environment.set(slot.clone()).map_err(|_| {
                MailboxHostError::Source(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "original mailbox consumer environment already claimed",
                ))
            })?;
        }
        self.check_consumer_sources().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            self.slot.check()?;
            let resource = MailboxSourceEnvironment::open(self.monotonic_deadline())
                .map_err(MailboxHostError::Source)?;
            slot.resource
                .set(Arc::new(resource))
                .map_err(|_| MailboxHostError::CredentialInputsClaimed)?;
            let command = slot
                .resource
                .get()
                .ok_or(MailboxHostError::CredentialInputsIncomplete)?
                .prepare_builder()
                .map_err(MailboxHostError::Source)?;
            *slot
                .command
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)? = Some(command);
        }
        slot.check()?;
        self.check_consumer_sources().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::open(&child.slot)?;
            self.slot.check()?;
            sources
                .files
                .get()
                .ok_or(MailboxHostError::CredentialInputsIncomplete)?
                .check()
                .map_err(MailboxHostError::Source)?;
            slot.check()?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(self.monotonic_deadline())?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(())
    }
    /// Current original inputs plus the same untouched prepared builder.
    /// Neither the resource nor Command is exposed; this creates no source use.
    pub async fn check_consumer_environment(&self) -> Result<(), MailboxHostError> {
        let sources = self
            .slot
            .consumer_sources
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        let slot = sources
            .environment
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        slot.check()?;
        self.check_consumer_sources().await?;
        slot.check()?;
        current(self.monotonic_deadline())
    }

    /// Prepare physical secret stdin once from this actual held cell. This
    /// synchronous borrowed scope starts no child and grants no source use.
    /// Drop the loan before same-thread close; close otherwise returns WouldBlock.
    pub fn prepare_credential_stdin(
        &self,
    ) -> Result<PreparedMailboxHostCredentialStdin<'_>, MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::CredentialInputsIncomplete);
        }
        self.slot.files.prepare_stdin()
    }
    pub fn credential_version(&self) -> &str {
        &self.slot.version
    }
    pub fn monotonic_deadline(&self) -> std::time::Instant {
        self.inputs.monotonic_deadline()
    }
    pub fn is_same_credential_inputs(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::CredentialInputsIncomplete);
        }
        check(&self.inputs, &self.slot).await
    }
    /// Stop original key use without a current admission check, waiting for a
    /// native loan, or retiring storage. Coordinated cleanup must next request
    /// source EOF and join actual native jobs before closing the stored key.
    pub fn stop_credential_inputs(&self) {
        self.slot.files.stop();
    }
    /// Stop this actual lease without admission/cut checks. Waits for active
    /// terminal borrowed scopes before dropping actual key/FD storage. Native
    /// Source jobs must join first, otherwise returns WouldBlock with storage
    /// retained. No zeroization/unused/refund proof.
    pub fn close_credential_inputs(&self) -> Result<(), MailboxHostError> {
        self.slot.close().map_err(MailboxHostError::Source)
    }
    /// Original child/direct wait and registered native jobs join; their cleanup
    /// also closes actual credential cells, including incomplete preparations.
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.inputs.finish_child_cleanup().await
    }
}
