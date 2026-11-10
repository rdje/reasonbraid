//! Original Rust read attempt. No native socket receive in Node.
//! The original controller must install this owner before run and retain it
//! through pending cleanup. Standard owned-FD drop is no close-status receipt.
use std::io::{self, PipeReader, PipeWriter};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustix::fs::{fcntl_getfl, fcntl_setfl, fstat, FileType, OFlags, Stat};
use rustix::io::{fcntl_getfd, FdFlags};

use super::super::data_control::PipeEnd;
use super::{refused, GuestWork, WorkerProgram, WorkerSource, MAX_WAIT};

#[cfg(test)]
mod tests;
mod wire;

/// Actual exclusive child/source/work/borrow owner, never an admitted call.
#[must_use = "retain original raw read attempt through explicit cleanup"]
pub(super) struct RawReadAttempt {
    borrow: Option<UnixStream>,
    pin: Stat,
    flags: OFlags,
    extent: usize,
    cut: Instant,
    source: Option<WorkerSource>,
    work: Option<GuestWork>,
    program: Option<WorkerProgram>,
    request_child: Option<PipeReader>,
    result_child: Option<PipeWriter>,
    request: Option<PipeEnd<PipeWriter>>,
    result: Option<PipeEnd<PipeReader>>,
    command: Option<Command>,
    child: Option<Child>,
    status: Option<ExitStatus>,
    attempted: bool,
    wait_lost: bool,
    cleaned: bool,
    errors: Vec<Arc<io::Error>>,
}

impl RawReadAttempt {
    /// Borrow the original endpoint without reading it or starting a process.
    pub(super) fn new(stream: &UnixStream, extent: usize, cut: Instant) -> io::Result<Self> {
        wire::request(extent, extent)?;
        remaining(cut)?;
        if cut.saturating_duration_since(Instant::now()) > MAX_WAIT {
            return Err(refused("finite original raw read cut required"));
        }
        let borrow = stream.try_clone()?;
        let owner = Self {
            pin: fstat(&borrow)?,
            flags: fcntl_getfl(&borrow)?,
            borrow: Some(borrow),
            extent,
            cut,
            source: None,
            work: None,
            program: None,
            request_child: None,
            result_child: None,
            request: None,
            result: None,
            command: None,
            child: None,
            status: None,
            attempted: false,
            wait_lost: false,
            cleaned: false,
            errors: Vec::new(),
        };
        owner.check_borrow(false)?;
        Ok(owner)
    }

    fn check_borrow(&self, receiving: bool) -> io::Result<()> {
        let borrow = self
            .borrow
            .as_ref()
            .ok_or_else(|| refused("original raw read borrow missing"))?;
        let held = fstat(borrow)?;
        let flags = fcntl_getfl(borrow)?;
        if FileType::from_raw_mode(held.st_mode) != FileType::Socket
            || held.st_uid != rustix::process::geteuid().as_raw()
            || (held.st_dev, held.st_ino, held.st_uid)
                != (self.pin.st_dev, self.pin.st_ino, self.pin.st_uid)
            || !fcntl_getfd(borrow)?.contains(FdFlags::CLOEXEC)
            || !(flags == self.flags || receiving && flags == self.flags | OFlags::NONBLOCK)
        {
            return Err(refused("original raw read borrow or flags changed"));
        }
        Ok(())
    }

    fn check_resources(&self) -> io::Result<()> {
        self.check_borrow(true)?;
        self.source
            .as_ref()
            .ok_or_else(|| refused("held fixed raw read source missing"))?
            .check()?;
        self.program
            .as_ref()
            .ok_or_else(|| refused("held raw read interpreter missing"))?
            .check()?;
        self.work
            .as_ref()
            .ok_or_else(|| refused("held private raw read work missing"))?
            .check()?;
        self.work
            .as_ref()
            .ok_or_else(|| refused("held private raw read work missing"))?
            .cache_argument()?;
        Ok(())
    }

    fn launch(&mut self) -> io::Result<()> {
        remaining(self.cut)?;
        self.source = Some(WorkerSource::raw_read()?);
        self.program = Some(WorkerProgram::find()?);
        self.work = Some(GuestWork::create()?);
        self.work
            .as_mut()
            .expect("owned work installed")
            .prepare_cache()?;
        let (read, write) = std::io::pipe()?;
        self.request_child = Some(read);
        self.request = Some(PipeEnd::new(write, OFlags::WRONLY)?);
        let (read, write) = std::io::pipe()?;
        self.result_child = Some(write);
        self.result = Some(PipeEnd::new(read, OFlags::RDONLY)?);
        let request = wire::request(self.extent, self.extent)?;
        let writer = self.request.as_ref().expect("owned request installed");
        writer.check()?;
        if rustix::io::write(&writer.fd, &request)? != request.len() {
            return Err(refused("complete private raw read request required"));
        }
        self.check_resources()?;
        let root = reasonbraid_core::repository_root()?;
        let work = root.join(self.work.as_ref().expect("owned work installed").relative());
        let program = self.program.as_ref().expect("held program installed");
        let source = self.source.as_ref().expect("held source installed");
        let mut command = Command::new(&program.path);
        command
            .args(["-I", "-B", "-S"])
            .arg("-X")
            .arg(
                self.work
                    .as_ref()
                    .expect("owned work installed")
                    .cache_argument()?,
            )
            .arg(root.join("scripts").join(source.script()))
            .current_dir(&work)
            .env_clear()
            .env("PATH", &program.path_environment)
            .env("LANG", "C")
            .env("HOME", &work)
            .env("TMPDIR", &work);
        self.command = Some(command); // Before moving any original stdio.
        let input = OwnedFd::from(
            self.borrow
                .as_ref()
                .expect("original borrow installed")
                .try_clone()?,
        );
        self.command
            .as_mut()
            .expect("original builder installed")
            .stdin(Stdio::from(input))
            .stdout(Stdio::from(
                self.result_child.take().expect("result end held"),
            ))
            .stderr(Stdio::from(
                self.request_child.take().expect("request end held"),
            ));
        self.check_resources()?;
        remaining(self.cut)?;
        super::spawn_command(&mut self.command, &mut self.child)?;
        self.check_resources()
    }

    #[cfg(test)]
    fn collect(&self) -> io::Result<Vec<u8>> {
        self.collect_while(&|| Ok(()))
    }

    fn collect_while(&self, check: &impl Fn() -> io::Result<()>) -> io::Result<Vec<u8>> {
        let reader = self.result.as_ref().expect("owned result reader installed");
        let mut output = Vec::new();
        loop {
            check()?;
            remaining(self.cut)?;
            reader.check()?;
            let mut piece = [0; 4096];
            let available = piece.len().min(wire::MAX_RESULT + 1 - output.len());
            match rustix::io::read(&reader.fd, &mut piece[..available]) {
                Ok(0) => return Ok(output),
                Ok(count) => {
                    output.extend_from_slice(&piece[..count]);
                    if output.len() > wire::MAX_RESULT {
                        return Err(refused("private raw read result exceeds bound"));
                    }
                }
                Err(rustix::io::Errno::INTR) => continue,
                Err(rustix::io::Errno::AGAIN) => wait_piece(self.cut)?,
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn observe_until_exit(&mut self, check: &impl Fn() -> io::Result<()>) -> io::Result<()> {
        loop {
            check()?;
            remaining(self.cut)?;
            match self.child.as_mut().expect("actual child held").try_wait() {
                Ok(Some(status)) => {
                    self.status = Some(status);
                    return Ok(());
                }
                Ok(None) => wait_piece(self.cut)?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    self.wait_lost = true;
                    return Err(error);
                }
            }
        }
    }

    /// No data unless resources, actual exit and the original cut all pass.
    #[cfg(test)]
    pub(super) fn run(&mut self) -> io::Result<Vec<u8>> {
        self.run_while(|| Ok(()))
    }

    pub(super) fn run_while(&mut self, check: impl Fn() -> io::Result<()>) -> io::Result<Vec<u8>> {
        if self.cleaned || std::mem::replace(&mut self.attempted, true) {
            return Err(refused("original raw read attempt cannot replay"));
        }
        let mut bytes = None;
        let result = (|| {
            check()?;
            self.launch()?;
            check()?;
            let response = self.collect_while(&check)?; // Drain before wait/backpressure.
            self.observe_until_exit(&check)?;
            self.check_resources()?;
            let result = wire::parse(&response, self.extent, self.extent)?;
            let expected = wire::expected_exit(result.status);
            match result.status {
                wire::DATA => bytes = Some(result.data),
                wire::EOF => self.remember(io::Error::from(io::ErrorKind::UnexpectedEof)),
                status => self.remember(io::Error::new(
                    io::ErrorKind::InvalidData,
                    wire::HelperFailure {
                        status,
                        records: result.records,
                    },
                )),
            }
            if self.status.and_then(|status| status.code()) != Some(expected) {
                return Err(refused(
                    "private raw read response and actual exit disagree",
                ));
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.remember(error);
        }
        self.finish_cleanup()?;
        if let Err(error) = check() {
            self.remember(error);
        }
        if let Err(error) = remaining(self.cut) {
            self.remember(error);
        }
        if !self.errors.is_empty() {
            return Err(self.failure());
        }
        bytes.ok_or_else(|| refused("original raw read produced no data"))
    }

    pub(super) fn is_cleaned(&self) -> bool {
        self.cleaned
    }

    fn remember(&mut self, error: io::Error) {
        self.errors.push(Arc::new(error));
    }

    fn failure(&self) -> io::Error {
        let kind = self
            .errors
            .first()
            .map_or(io::ErrorKind::Other, |error| error.kind());
        io::Error::new(kind, RetainedFailures(self.errors.clone()))
    }

    /// End the original request and wait for only the exact direct helper.
    /// Cleanup may outlive the I/O cut. No PID signals, detached reaper, wait
    /// after loss or successful data from a late cleanup. The caller retains
    /// this owner when cleanup returns Err; no resource is released under a
    /// helper whose consumption remains unconfirmed.
    pub(super) fn finish_cleanup(&mut self) -> io::Result<()> {
        if self.cleaned {
            return Ok(());
        }
        self.request.take();
        if self.wait_lost {
            return Err(self.failure());
        }
        if self.status.is_none() {
            if let Some(child) = self.child.as_mut() {
                loop {
                    match child.wait() {
                        Ok(status) => {
                            self.status = Some(status);
                            break;
                        }
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                        Err(error) => {
                            self.wait_lost = true;
                            self.remember(error);
                            return Err(self.failure());
                        }
                    }
                }
            }
        }
        let restore = (|| {
            self.check_borrow(true)?;
            let borrow = self.borrow.as_ref().expect("original borrow retained");
            if fcntl_getfl(borrow)? != self.flags {
                fcntl_setfl(borrow, self.flags)?;
            }
            self.check_borrow(false)
        })();
        if let Err(error) = restore {
            self.remember(error);
            return Err(self.failure());
        }
        self.command.take();
        self.request_child.take();
        self.result_child.take();
        self.result.take();
        self.child.take();
        self.program.take();
        self.source.take();
        self.work.take();
        self.borrow.take();
        self.cleaned = true;
        Ok(())
    }
}

impl Drop for RawReadAttempt {
    fn drop(&mut self) {
        // Best effort only, never a receipt or a replacement for retaining an
        // errored explicit owner. No wait retry after ownership loss.
        let _ = self.finish_cleanup();
    }
}

#[derive(Debug)]
struct RetainedFailures(Vec<Arc<io::Error>>);
impl std::fmt::Display for RetainedFailures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "original raw read refused ({} retained causes)",
            self.0.len()
        )
    }
}
impl std::error::Error for RetainedFailures {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.first().map(|error| error.as_ref() as _)
    }
}

fn remaining(cut: Instant) -> io::Result<Duration> {
    let value = cut.saturating_duration_since(Instant::now());
    if value.is_zero() {
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "original raw read deadline",
        ))
    } else {
        Ok(value)
    }
}

fn wait_piece(cut: Instant) -> io::Result<()> {
    std::thread::sleep(remaining(cut)?.min(Duration::from_millis(5)));
    remaining(cut).map(|_| ())
}
