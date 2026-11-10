//! Actual original private credential custody. No key getter or source grant.
use super::{alias as input_alias, current, MailboxHostError, PreparedMailboxHostSourceInputs};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
mod mailbox_credential_file;
use mailbox_credential_file::HeldMailboxCredential;

pub(super) struct CredentialSlot {
    files: Mutex<Option<HeldMailboxCredential>>,
    version: String,
    held: AtomicBool,
    closing: AtomicBool,
    closed: AtomicBool,
}
impl CredentialSlot {
    fn check(&self) -> Result<(), MailboxHostError> {
        if self.closing.load(Ordering::Acquire) {
            return Err(MailboxHostError::CredentialInputsClosed);
        }
        let files = self
            .files
            .lock()
            .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        files
            .as_ref()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .check()
            .map_err(MailboxHostError::Source)
    }
    pub(super) fn close(&self) -> io::Result<()> {
        self.closing.store(true, Ordering::Release);
        let (mut files, poison) = match self.files.lock() {
            Ok(files) => (files, false),
            Err(poison) => (poison.into_inner(), true),
        };
        // Recover only to drop actual key/FD storage, never for continuing use.
        drop(files.take());
        self.closed.store(true, Ordering::Release);
        if poison {
            return Err(io::Error::other(
                "original mailbox credential bookkeeping poisoned",
            ));
        }
        Ok(())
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
            Some(slot) if slot.closed.load(Ordering::Acquire) => {
                MailboxHostCredentialInputsPhase::Closed
            }
            Some(slot) if slot.closing.load(Ordering::Acquire) => {
                MailboxHostCredentialInputsPhase::Closing
            }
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
    /// Claim before SQL waits. The actual original validated request/operator/
    /// budget/certificate guards and first cut choose every input. No caller
    /// path, key, DATA owner, replacement deadline or reservation is accepted.
    pub async fn prepare_credential_inputs(
        &self,
    ) -> Result<PreparedMailboxHostCredentialInputs, MailboxHostError> {
        let child = &self.request.received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let (_, version) = self.request.slot.operator.credential_reference()?;
        let slot = Arc::new(CredentialSlot {
            files: Mutex::new(None),
            version: version.into(),
            held: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        });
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
            if slot.closing.load(Ordering::Acquire) {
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
            let mut files = slot
                .files
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            if slot.closing.load(Ordering::Acquire) {
                return Err(MailboxHostError::CredentialInputsClosed);
            }
            *files = Some(key); // Actual guard retained before final SQL waits.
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
impl PreparedMailboxHostCredentialInputs {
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
    /// Stop this actual lease without admission/cut checks. Drops actual retained
    /// key/FD only; no native join, zeroization, known-unused or refund proof.
    pub fn close_credential_inputs(&self) -> Result<(), MailboxHostError> {
        self.slot.close().map_err(MailboxHostError::Source)
    }
    /// Original child/direct wait and registered native jobs join; their cleanup
    /// also closes actual credential cells, including incomplete preparations.
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.inputs.finish_child_cleanup().await
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};
    #[test]
    fn original_credential_cell_closes_real_file_even_after_bookkeeping_poison() {
        let fixture = Fixture::create("mailbox-credential-tests", "actual-cell").unwrap();
        fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let named = fixture.join("credential.json");
        fs::write(
            &named,
            b"{\"version\":\"v1\",\"kind\":\"api-key\",\"value\":\"synthetic-mailbox-only\"}",
        )
        .unwrap();
        fs::set_permissions(&named, fs::Permissions::from_mode(0o600)).unwrap();
        let path = named
            .strip_prefix(reasonbraid_core::repository_root().unwrap())
            .unwrap()
            .to_str()
            .unwrap();
        for poison in [false, true] {
            let file = HeldMailboxCredential::open(
                path,
                "v1",
                b"{}",
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
            let slot = Arc::new(CredentialSlot {
                files: Mutex::new(Some(file)),
                version: "v1".into(),
                held: AtomicBool::new(false),
                closing: AtomicBool::new(false),
                closed: AtomicBool::new(false),
            });
            slot.check().unwrap();
            if poison {
                let held = slot.clone();
                let thread = std::thread::spawn(move || {
                    let _guard = held.files.lock().unwrap();
                    panic!("controlled credential bookkeeping poison");
                });
                assert!(thread.join().is_err());
            }
            assert_eq!(slot.close().is_err(), poison);
            assert!(slot.closed.load(Ordering::Acquire));
            assert!(slot
                .files
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_none());
            assert!(matches!(
                slot.check(),
                Err(MailboxHostError::CredentialInputsClosed)
            ));
            assert_eq!(slot.close().is_err(), poison);
            // Actual private cell/file only: no public original guard is forged.
        }
        println!("mailbox credential close witness: actual private file cell dropped once on normal and poisoned cleanup; original poison stays error, closed cannot grant current use. No original Node/Call/factory/native join/refund/zeroization proof");
    }
}
