//! Private creator-owned pipes attached only by original fixed managed owners.
//! Only bootstrap sends rights. All later reads/writes use held original pipes.
use std::io::{self, PipeReader, PipeWriter};
use std::os::fd::AsFd;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustix::fs::{fcntl_getfl, fcntl_setfl, fstat, FileType, OFlags, Stat};
use rustix::io::{fcntl_getfd, FdFlags};

mod bootstrap;
use bootstrap::Bootstrap;
mod mailbox_ready;
pub(in crate::node) use mailbox_ready::MailboxSourceReadyData;
mod mailbox_completed;
pub(super) mod mailbox_terminal;
pub(in crate::node) use mailbox_completed::MailboxSourceCompletedData;
#[cfg(test)]
mod tests;

const MAX_BYTES: usize = super::control::HOST_CONTROL_FRAME_BYTES + 4;
const MAX_WAIT: Duration = super::control::MAX_WAIT;

pub(super) struct PipeEnd<T> {
    pub(super) fd: T,
    pin: Stat,
    access: OFlags,
}
impl<T: AsFd> PipeEnd<T> {
    pub(super) fn new(fd: T, access: OFlags) -> io::Result<Self> {
        fcntl_setfl(&fd, fcntl_getfl(&fd)? | OFlags::NONBLOCK)?;
        let end = Self {
            pin: fstat(&fd)?,
            fd,
            access,
        };
        end.check()?;
        Ok(end)
    }
    pub(super) fn check(&self) -> io::Result<()> {
        let held = fstat(&self.fd)?;
        let flags = fcntl_getfl(&self.fd)?;
        if FileType::from_raw_mode(held.st_mode) != FileType::Fifo
            || held.st_uid != rustix::process::geteuid().as_raw()
            || !fcntl_getfd(&self.fd)?.contains(FdFlags::CLOEXEC)
            || !flags.contains(OFlags::NONBLOCK)
            || flags & OFlags::ACCMODE != self.access
            || (held.st_dev, held.st_ino, held.st_mode, held.st_uid)
                != (
                    self.pin.st_dev,
                    self.pin.st_ino,
                    self.pin.st_mode,
                    self.pin.st_uid,
                )
        {
            return Err(refused("original private directional pipe required"));
        }
        Ok(())
    }
}

/// No constructor accepts endpoints, FD numbers or roles. The two pipe calls
/// establish channel association; local differing pins cannot establish it.
pub(super) struct NodePipeControl {
    reader: PipeEnd<PipeReader>,
    writer: Arc<Mutex<Option<PipeEnd<PipeWriter>>>>,
    bootstrap: Option<Bootstrap>,
    published: bool,
    open: Arc<AtomicBool>,
}

/// Separate fixed physical source channel; shape/publication supplies no Node
/// identity, original key/source binding, grant or provider permission.
pub(in crate::node) struct MailboxSourceControl {
    control: NodePipeControl,
    ready_attempted: AtomicBool,
    dispatch_attempted: AtomicBool,
    completed_attempted: AtomicBool,
}
/// Stop only this creator's original writers. Holds no reader, source/root,
/// native job or key; dropping an alias neither stops nor authenticates work.
#[derive(Clone)]
pub(in crate::node) struct MailboxSourceStop {
    writer: Arc<Mutex<Option<PipeEnd<PipeWriter>>>>,
    open: Arc<AtomicBool>,
    bootstrap: bootstrap::BootstrapStop,
}
impl MailboxSourceStop {
    #[cfg(test)]
    pub(in crate::node) fn poison_writer_for_control(&self) {
        std::thread::scope(|scope| {
            let fault = scope.spawn(|| {
                let _held = self.writer.lock().unwrap();
                panic!("controlled original source writer poison");
            });
            assert!(fault.join().is_err());
        });
    }
    pub(in crate::node) fn is_stopped(&self) -> bool {
        !self.open.load(Ordering::SeqCst)
    }
    pub(in crate::node) fn cancel(&self) -> io::Result<()> {
        self.open.store(false, Ordering::SeqCst);
        finish_cancel(&self.writer, self.bootstrap.stop_write())
    }
}
impl MailboxSourceControl {
    /// One terminal metadata frame from this actual held pipe. This physical
    /// DATA read supplies no original completion, source/body or billing proof.
    pub(in crate::node) fn receive_completed(
        &self,
        expected_call: &serde_json::Value,
        cut: Instant,
    ) -> io::Result<MailboxSourceCompletedData> {
        if self.completed_attempted.swap(true, Ordering::AcqRel) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "source completion read already attempted",
            ));
        }
        mailbox_completed::read(&self.control, expected_call, cut)
    }
    /// Once physical read on this creator's actual pipe, including failed reads.
    /// Internal expected labels confer no original source custody or use grant.
    pub(in crate::node) fn receive_ready(
        &self,
        expected_call: &serde_json::Value,
        cut: Instant,
    ) -> io::Result<MailboxSourceReadyData> {
        if self.ready_attempted.swap(true, Ordering::AcqRel) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "source Ready read already attempted",
            ));
        }
        mailbox_ready::read(&self.control, expected_call, cut)
    }
    /// Physical DATA write only. The original grant owner must independently
    /// bind this channel/Ready/current source before invoking it. No public
    /// source-use API or permission follows from these bytes or their success.
    pub(in crate::node) fn send_dispatch(
        &self,
        ready: &MailboxSourceReadyData,
        cut: Instant,
        check: impl Fn() -> io::Result<()>,
    ) -> io::Result<()> {
        if self.dispatch_attempted.swap(true, Ordering::AcqRel) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "source dispatch write already attempted",
            ));
        }
        self.control
            .write_checked_until(&ready.dispatch_frame()?, cut, check)
    }
    pub(in crate::node) fn stop_handle(&self) -> MailboxSourceStop {
        MailboxSourceStop {
            writer: self.control.writer.clone(),
            open: self.control.open.clone(),
            bootstrap: self
                .control
                .bootstrap
                .as_ref()
                .expect("original source bootstrap retained")
                .stop_handle(),
        }
    }
    #[cfg(test)]
    pub(in crate::node) fn publish_generic_for_control(&mut self, cut: Instant) -> io::Result<()> {
        self.control.publish_bootstrap(cut)
    }
    pub(in crate::node) fn create() -> io::Result<Self> {
        Ok(Self {
            control: NodePipeControl::create()?,
            ready_attempted: AtomicBool::new(false),
            dispatch_attempted: AtomicBool::new(false),
            completed_attempted: AtomicBool::new(false),
        })
    }
    pub(in crate::node) fn take_stdin(&mut self) -> io::Result<Stdio> {
        self.control.take_stdin()
    }
    // Called only by the sealed key loan's checked publisher. No raw FD getter
    // or configurable role list is exposed by the public credential interface.
    pub(in crate::node) fn publish_header(
        &mut self,
        header: &PipeReader,
        cut: Instant,
    ) -> io::Result<()> {
        self.control.check_open()?;
        let result = self
            .control
            .bootstrap
            .as_mut()
            .ok_or_else(|| refused("original source bootstrap missing"))?
            .publish_mailbox_source(header, cut);
        if let Err(primary) = result {
            return Err(with_cleanup(primary, self.control.cancel().err()));
        }
        self.control
            .bootstrap
            .as_mut()
            .expect("successful source bootstrap retained")
            .release_published_ends();
        self.control.published = true;
        self.control.check_live()
    }
    pub(in crate::node) fn write_all_until(&self, bytes: &[u8], cut: Instant) -> io::Result<()> {
        self.control.write_all_until(bytes, cut)
    }
    pub(in crate::node) fn read_exact_until(
        &self,
        bytes: &mut [u8],
        cut: Instant,
    ) -> io::Result<()> {
        self.control.read_exact_until(bytes, cut)
    }
}
impl NodePipeControl {
    pub(super) fn create() -> io::Result<Self> {
        if !cfg!(any(target_os = "macos", target_os = "linux")) {
            return Err(io::Error::from(io::ErrorKind::Unsupported));
        }
        // Keep all actual owners on every allocation/inspection failure. This
        // constructor has not consumed any ActiveHostTurn or pending-call loan.
        let (child_read, node_write) = std::io::pipe()?;
        let (node_read, child_write) = std::io::pipe()?;
        Ok(Self {
            reader: PipeEnd::new(node_read, OFlags::RDONLY)?,
            writer: Arc::new(Mutex::new(Some(PipeEnd::new(node_write, OFlags::WRONLY)?))),
            bootstrap: Some(Bootstrap::new(
                PipeEnd::new(child_read, OFlags::RDONLY)?,
                PipeEnd::new(child_write, OFlags::WRONLY)?,
            )?),
            published: false,
            open: Arc::new(AtomicBool::new(true)),
        })
    }

    pub(super) fn take_stdin(&mut self) -> io::Result<Stdio> {
        self.check_open()?;
        self.bootstrap
            .as_mut()
            .ok_or_else(|| refused("original bootstrap missing"))?
            .take_stdin()
    }

    pub(super) fn has_stdin(&self) -> bool {
        self.bootstrap.as_ref().is_some_and(Bootstrap::has_stdin)
    }

    /// Claim before validation/native I/O. Failure retains bootstrap endpoints
    /// and actual error; there is no replay or fallback to active socket reads.
    pub(super) fn publish_bootstrap(&mut self, cut: Instant) -> io::Result<()> {
        self.check_open()?;
        let result = match self.bootstrap.as_mut() {
            Some(bootstrap) => bootstrap.publish(cut),
            None => Err(refused("original bootstrap missing")),
        };
        if let Err(primary) = result {
            return Err(with_cleanup(primary, self.cancel().err()));
        }
        self.bootstrap
            .as_mut()
            .expect("original successful bootstrap retained")
            .release_published_ends();
        self.published = true;
        self.check_open()
    }

    fn check_open(&self) -> io::Result<()> {
        if !self.open.load(Ordering::SeqCst) {
            return Err(refused("original pipe control stopped"));
        }
        Ok(())
    }
    fn check_live(&self) -> io::Result<()> {
        self.check_open()?;
        if !self.published {
            return Err(refused("original pipe bootstrap incomplete"));
        }
        Ok(())
    }

    pub(super) fn read_exact_until(&self, mut bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES + 1 {
            return Err(refused("bounded pipe control read required"));
        }
        while !bytes.is_empty() {
            self.check_live()?;
            remaining(cut)?;
            self.reader.check()?;
            let read = rustix::io::read(&self.reader.fd, &mut *bytes);
            self.check_live()?;
            match read {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                Ok(count) => bytes = &mut bytes[count..],
                Err(rustix::io::Errno::INTR) => continue,
                Err(rustix::io::Errno::AGAIN) => wait_piece(cut)?,
                Err(error) => return Err(error.into()),
            }
        }
        remaining(cut).map(|_| ())
    }

    pub(super) fn write_all_until(&self, bytes: &[u8], cut: Instant) -> io::Result<()> {
        self.write_checked_until(bytes, cut, || Ok(()))
    }

    fn write_checked_until(
        &self,
        mut bytes: &[u8],
        cut: Instant,
        check: impl Fn() -> io::Result<()>,
    ) -> io::Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err(refused("bounded pipe control write required"));
        }
        let cut = cut.min(Instant::now() + MAX_WAIT);
        while !bytes.is_empty() {
            self.check_live()?;
            remaining(cut)?;
            // Check terminal current guards after each prior wait, before the
            // next syscall. Never run file/lease checks under the writer lock.
            check()?;
            remaining(cut)?;
            let write = {
                // Only one nonblocking syscall under the lock. Cancellation
                // never closes/reuses an FD borrowed by an in-progress write.
                let guard = self
                    .writer
                    .lock()
                    .map_err(|_| refused("pipe writer poisoned"))?;
                self.check_live()?;
                let writer = guard
                    .as_ref()
                    .ok_or_else(|| refused("pipe writer closed"))?;
                writer.check()?;
                remaining(cut)?;
                rustix::io::write(&writer.fd, bytes)
            };
            self.check_live()?;
            match write {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(count) => bytes = &bytes[count..],
                Err(rustix::io::Errno::INTR) => continue,
                Err(rustix::io::Errno::AGAIN) => wait_piece(cut)?,
                Err(error) => return Err(error.into()),
            }
        }
        remaining(cut)?;
        check()?;
        remaining(cut).map(|_| ())
    }

    /// Close only the original writer under its syscall lock. Keep the reader
    /// physically held through all shared borrows; exclusive Drop ends it.
    /// Standard owned-FD drop provides no close-status or child-cleanup proof.
    pub(super) fn cancel(&self) -> io::Result<()> {
        self.open.store(false, Ordering::SeqCst);
        let stop = self
            .bootstrap
            .as_ref()
            .map(Bootstrap::stop_write)
            .transpose()
            .map(|_| ());
        finish_cancel(&self.writer, stop)
    }
}

fn finish_cancel(
    writer: &Mutex<Option<PipeEnd<PipeWriter>>>,
    stop: io::Result<()>,
) -> io::Result<()> {
    let close = writer
        .lock()
        .map(|mut writer| writer.take())
        .map_err(|_| refused("pipe writer poisoned"));
    match (stop, close) {
        (Err(primary), Err(cleanup)) => Err(with_cleanup(primary, Some(cleanup))),
        (Err(error), _) | (_, Err(error)) => Err(error),
        _ => Ok(()),
    }
}
impl Drop for NodePipeControl {
    fn drop(&mut self) {
        let _ = self.cancel(); // No descriptor or child-cleanup fact from Drop.
    }
}

fn remaining(cut: Instant) -> io::Result<Duration> {
    let remaining = cut.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        Err(io::Error::from(io::ErrorKind::TimedOut))
    } else {
        Ok(remaining)
    }
}
fn wait_piece(cut: Instant) -> io::Result<()> {
    std::thread::sleep(remaining(cut)?.min(Duration::from_millis(5)));
    remaining(cut).map(|_| ())
}
fn refused(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[derive(Debug)]
struct CleanupFailure {
    primary: io::Error,
    cleanup: io::Error,
}
impl std::fmt::Display for CleanupFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}; control cleanup also failed: {}",
            self.primary, self.cleanup
        )
    }
}
impl std::error::Error for CleanupFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.primary)
    }
}
pub(super) fn with_cleanup(primary: io::Error, cleanup: Option<io::Error>) -> io::Error {
    match cleanup {
        Some(cleanup) => io::Error::new(primary.kind(), CleanupFailure { primary, cleanup }),
        None => primary,
    }
}
