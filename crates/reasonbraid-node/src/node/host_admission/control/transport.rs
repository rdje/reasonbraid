//! Exact original transport selection, never caller-supplied descriptor roles.
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::Stdio;
use std::time::{Duration, Instant};

use super::super::data_control::NodePipeControl;
use super::{refused, MAX_WAIT};

pub(in crate::node::host_admission) enum ControlChannel {
    Legacy(UnixStream),
    Pipes(Box<NodePipeControl>),
}
impl ControlChannel {
    pub(in crate::node::host_admission) fn pipes() -> io::Result<Self> {
        NodePipeControl::create().map(Box::new).map(Self::Pipes)
    }
    pub(in crate::node::host_admission) fn has_pipe_stdin(&self) -> bool {
        matches!(self, Self::Pipes(control) if control.has_stdin())
    }
    pub(in crate::node::host_admission) fn take_pipe_stdin(&mut self) -> io::Result<Stdio> {
        match self {
            Self::Pipes(control) => control.take_stdin(),
            Self::Legacy(_) => Err(refused("original pipe controller required")),
        }
    }
    pub(in crate::node::host_admission) fn publish_bootstrap(
        &mut self,
        cut: Instant,
    ) -> io::Result<()> {
        match self {
            Self::Pipes(control) => control.publish_bootstrap(cut),
            Self::Legacy(_) => Ok(()),
        }
    }
    pub(in crate::node::host_admission) fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.shutdown(how),
            Self::Pipes(control) => control.cancel(),
        }
    }
}

/// Private helpers preserve socket startup/shared semantics for existing callers.
/// Actual original controllers store only the exact enum above; this trait is
/// not a constructor, process identity, dispatch permit or public SDK extension.
pub(in crate::node::host_admission) trait ControlIo {
    fn set_nonblocking(&self, value: bool) -> io::Result<()>;
    fn read_startup(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()>;
    fn read_shared(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()>;
    fn write_startup(&self, bytes: &[u8], cut: Instant) -> io::Result<()>;
    fn write_shared(&self, bytes: &[u8], cut: Instant) -> io::Result<()>;
}

impl ControlIo for ControlChannel {
    fn set_nonblocking(&self, value: bool) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.set_nonblocking(value),
            Self::Pipes(_) if value => Ok(()),
            Self::Pipes(_) => Err(refused("fixed control pipes stay nonblocking")),
        }
    }
    fn read_startup(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.read_startup(bytes, cut),
            Self::Pipes(control) => control.read_exact_until(bytes, cut),
        }
    }
    fn read_shared(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.read_shared(bytes, cut),
            Self::Pipes(control) => control.read_exact_until(bytes, cut),
        }
    }
    fn write_startup(&self, bytes: &[u8], cut: Instant) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.write_startup(bytes, cut),
            Self::Pipes(control) => control.write_all_until(bytes, cut),
        }
    }
    fn write_shared(&self, bytes: &[u8], cut: Instant) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.write_shared(bytes, cut),
            Self::Pipes(control) => control.write_all_until(bytes, cut),
        }
    }
}

impl ControlIo for UnixStream {
    fn set_nonblocking(&self, value: bool) -> io::Result<()> {
        UnixStream::set_nonblocking(self, value)
    }
    fn read_startup(&self, mut bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        let mut stream = self;
        while !bytes.is_empty() {
            let remaining = cut.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "host control deadline",
                ));
            }
            stream.set_read_timeout(Some(remaining))?;
            match stream.read(bytes) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                Ok(count) => bytes = &mut bytes[count..],
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        check_cut(cut, "host control deadline")
    }
    fn read_shared(&self, mut bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        let mut stream = self;
        while !bytes.is_empty() {
            let remaining = cut.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            match stream.read(bytes) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                Ok(count) => bytes = &mut bytes[count..],
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(remaining.min(Duration::from_millis(5)));
                }
                Err(error) => return Err(error),
            }
        }
        check_cut(cut, "host control deadline")
    }
    fn write_startup(&self, mut bytes: &[u8], cut: Instant) -> io::Result<()> {
        let mut stream = self;
        while !bytes.is_empty() {
            let remaining = cut.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "host prepare deadline",
                ));
            }
            stream.set_write_timeout(Some(remaining))?;
            match stream.write(bytes) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(count) => bytes = &bytes[count..],
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        check_cut(cut, "host prepare deadline")
    }
    fn write_shared(&self, mut bytes: &[u8], cut: Instant) -> io::Result<()> {
        let mut stream = self;
        stream.set_nonblocking(true)?;
        let cut = cut.min(Instant::now() + MAX_WAIT);
        while !bytes.is_empty() {
            let remaining = cut.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            match stream.write(bytes) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(count) => bytes = &bytes[count..],
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(remaining.min(Duration::from_millis(5)));
                }
                Err(error) => return Err(error),
            }
        }
        check_cut(cut, "host control deadline")
    }
}

fn check_cut(cut: Instant, message: &'static str) -> io::Result<()> {
    if Instant::now() >= cut {
        Err(io::Error::new(io::ErrorKind::TimedOut, message))
    } else {
        Ok(())
    }
}
