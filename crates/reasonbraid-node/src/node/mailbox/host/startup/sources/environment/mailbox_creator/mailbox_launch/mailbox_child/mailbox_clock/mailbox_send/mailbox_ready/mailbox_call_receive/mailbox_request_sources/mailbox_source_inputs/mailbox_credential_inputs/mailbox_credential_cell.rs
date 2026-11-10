//! Terminal key storage and borrowed scope. No original slot or job backreference.
use super::mailbox_credential_file::HeldMailboxCredential;
use crate::MailboxHostError;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

// Only this terminal cell travels to a native borrower. The original slot keeps
// a separate Arc; neither cell nor borrow retains a slot, Host or native job.
pub(super) struct CredentialCell {
    files: Mutex<Option<HeldMailboxCredential>>,
    closing: AtomicBool,
    closed: AtomicBool,
}
pub(super) struct CredentialBorrow<'cell> {
    cell: &'cell CredentialCell,
    files: MutexGuard<'cell, Option<HeldMailboxCredential>>,
}
impl CredentialCell {
    pub(super) fn new() -> Self {
        Self {
            files: Mutex::new(None),
            closing: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        }
    }
    pub(super) fn is_closing(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }
    pub(super) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
    fn open(&self) -> Result<(), MailboxHostError> {
        if self.is_closing() {
            return Err(MailboxHostError::CredentialInputsClosed);
        }
        Ok(())
    }
    pub(super) fn store(&self, file: HeldMailboxCredential) -> Result<(), MailboxHostError> {
        self.open()?;
        let mut files = self
            .files
            .lock()
            .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        self.open()?; // A close that won while the lock waited forbids storage.
        if files.is_some() {
            return Err(MailboxHostError::CredentialInputsClaimed);
        }
        *files = Some(file);
        Ok(())
    }
    /// Acquire inside the native consumer, retaining this guard through all key
    /// use. Close stops admission before waiting for this actual borrowed scope.
    /// No descriptor, key bytes, original owner or renewed cut is returned.
    pub(super) fn borrow(&self) -> Result<CredentialBorrow<'_>, MailboxHostError> {
        self.open()?;
        let files = self
            .files
            .lock()
            .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        self.open()?; // Also refuse a borrower already waiting when close won.
        let borrowed = CredentialBorrow { cell: self, files };
        borrowed.check()?;
        Ok(borrowed)
    }
    pub(super) fn check(&self) -> Result<(), MailboxHostError> {
        self.borrow().map(drop)
    }
    pub(super) fn close(&self) -> io::Result<()> {
        self.closing.store(true, Ordering::Release);
        let (mut files, poison) = match self.files.lock() {
            Ok(files) => (files, false),
            Err(poison) => (poison.into_inner(), true),
        };
        // An active native borrower holds the same lock. Recover poison only
        // to consume actual storage after its borrowed scope has unwound.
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
impl CredentialBorrow<'_> {
    pub(super) fn check(&self) -> Result<(), MailboxHostError> {
        self.cell.open()?;
        self.files
            .as_ref()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .check()
            .map_err(MailboxHostError::Source)?;
        self.cell.open()
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{mpsc, Arc};
    use std::time::{Duration, Instant};

    fn setup() -> (Fixture, String) {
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
            .unwrap()
            .to_owned();
        (fixture, path)
    }
    fn cell(path: &str, cut: Instant) -> Arc<CredentialCell> {
        let cell = Arc::new(CredentialCell::new());
        cell.store(HeldMailboxCredential::open(path, "v1", b"{}", cut).unwrap())
            .unwrap();
        cell
    }
    #[test]
    fn original_credential_cell_closes_real_file_even_after_bookkeeping_poison() {
        let (_fixture, path) = setup();
        for poison in [false, true] {
            let cell = cell(&path, Instant::now() + Duration::from_secs(5));
            cell.check().unwrap();
            if poison {
                let held = cell.clone();
                let thread = std::thread::spawn(move || {
                    let _borrow = held.borrow().unwrap();
                    panic!("controlled credential bookkeeping poison");
                });
                assert!(thread.join().is_err());
            }
            assert_eq!(cell.close().is_err(), poison);
            assert!(cell.is_closed());
            assert!(cell
                .files
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_none());
            assert!(matches!(
                cell.check(),
                Err(MailboxHostError::CredentialInputsClosed)
            ));
            assert_eq!(cell.close().is_err(), poison);
        }
        println!("mailbox credential close witness: actual private file cell dropped once on normal and poisoned cleanup; native borrower panic joined before poisoned storage consumption, original poison stays error. No original Node/Call/factory/provider/refund/zeroization proof");
    }
    #[test]
    fn terminal_native_key_borrow_keeps_actual_storage_after_slot_loss_and_blocks_close() {
        let (_fixture, path) = setup();
        let cell = cell(&path, Instant::now() + Duration::from_secs(5));
        let slot = Arc::new(super::super::CredentialSlot {
            files: cell.clone(),
            version: "v1".into(),
            held: AtomicBool::new(false),
        });
        let weak_slot = Arc::downgrade(&slot);
        let weak_cell = Arc::downgrade(&cell);
        std::thread::scope(|scope| {
            let (ready_tx, ready_rx) = mpsc::channel();
            let (inspect_tx, inspect_rx) = mpsc::channel();
            let (observed_tx, observed_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let (closed_tx, closed_rx) = mpsc::channel();
            let native_cell = slot.files.clone(); // Terminal cell only, no slot.
            let borrower = scope.spawn(move || {
                let borrowed = native_cell.borrow().unwrap();
                borrowed.check().unwrap();
                ready_tx.send(()).unwrap();
                if inspect_rx.recv().is_err() {
                    return;
                }
                assert!(matches!(
                    borrowed.check(),
                    Err(MailboxHostError::CredentialInputsClosed)
                ));
                // Actual File still belongs to this guard while close waits.
                borrowed.files.as_ref().unwrap().check().unwrap();
                observed_tx.send(()).unwrap();
                let _ = release_rx.recv();
                drop(borrowed);
            });
            ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            drop(slot);
            assert!(weak_slot.upgrade().is_none());
            let closing_cell = cell.clone();
            let closer = scope.spawn(move || {
                let result = closing_cell.close();
                closed_tx.send(()).unwrap();
                result
            });
            let wait_cut = Instant::now() + Duration::from_secs(2);
            while !cell.is_closing() {
                assert!(
                    Instant::now() < wait_cut,
                    "close did not enter terminal cell"
                );
                std::thread::yield_now();
            }
            assert!(!cell.is_closed());
            assert!(matches!(
                cell.borrow(),
                Err(MailboxHostError::CredentialInputsClosed)
            ));
            inspect_tx.send(()).unwrap();
            observed_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(matches!(
                closed_rx.try_recv(),
                Err(mpsc::TryRecvError::Empty)
            ));
            release_tx.send(()).unwrap();
            borrower.join().unwrap();
            closer.join().unwrap().unwrap();
            closed_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        });
        assert!(cell.is_closed());
        assert!(cell.files.lock().unwrap().is_none());
        drop(cell);
        assert!(weak_cell.upgrade().is_none());
        println!("mailbox terminal native key-borrow witness: same actual private cell/File survives original private slot loss, close stops new/current borrow admission and blocks storage retirement until actual native guard releases; both native threads joined, no retained slot/cell cycle. No original Node/Call, producer/grant/provider/paid/refund/zeroization proof");
    }
    #[test]
    fn terminal_borrow_rechecks_first_key_cut_without_renewal() {
        let (_fixture, path) = setup();
        let cut = Instant::now() + Duration::from_millis(100);
        let cell = cell(&path, cut);
        let borrowed = cell.borrow().unwrap();
        borrowed.check().unwrap();
        std::thread::sleep(
            cut.saturating_duration_since(Instant::now()) + Duration::from_millis(1),
        );
        assert!(matches!(borrowed.check(), Err(MailboxHostError::Source(_))));
        drop(borrowed);
        assert!(matches!(cell.borrow(), Err(MailboxHostError::Source(_))));
        cell.close().unwrap();
        assert!(cell.is_closed());
    }
}
