//! Exact original transport selection, never caller-supplied descriptor roles.
use std::io;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::Stdio;
use std::time::Instant;

use super::super::data_control::NodePipeControl;
use super::super::guest_control::SerialChannels;
use super::refused;

mod raw;
use raw::RawControl;

pub(in crate::node::host_admission) enum ControlChannel {
    Legacy(Box<RawControl>),
    Pipes(Box<NodePipeControl>),
    Serial(Box<SerialChannels>),
}
impl ControlChannel {
    pub(in crate::node::host_admission) fn legacy(stream: UnixStream) -> Self {
        Self::Legacy(Box::new(RawControl::new(stream)))
    }
    pub(in crate::node::host_admission) fn has_pending_read(&self) -> bool {
        matches!(self, Self::Legacy(control) if control.has_pending_read())
    }

    pub(in crate::node::host_admission) fn pipes() -> io::Result<Self> {
        NodePipeControl::create().map(Box::new).map(Self::Pipes)
    }
    pub(in crate::node::host_admission) fn serial(
        original_maximum: Option<u64>,
    ) -> io::Result<Self> {
        SerialChannels::create(original_maximum)
            .map(Box::new)
            .map(Self::Serial)
    }
    pub(in crate::node::host_admission) fn has_pipe_stdin(&self) -> bool {
        match self {
            Self::Pipes(control) => control.has_stdin(),
            Self::Serial(control) => control.has_stdin(),
            Self::Legacy(_) => false,
        }
    }
    pub(in crate::node::host_admission) fn take_pipe_stdin(&mut self) -> io::Result<Stdio> {
        match self {
            Self::Pipes(control) => control.take_stdin(),
            Self::Serial(control) => control.take_stdin(),
            Self::Legacy(_) => Err(refused("original pipe controller required")),
        }
    }
    pub(in crate::node::host_admission) fn publish_bootstrap(
        &mut self,
        cut: Instant,
    ) -> io::Result<()> {
        match self {
            Self::Pipes(control) => control.publish_bootstrap(cut),
            Self::Serial(control) => control.publish(cut),
            Self::Legacy(_) => Ok(()),
        }
    }
    pub(in crate::node::host_admission) fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.shutdown(how),
            Self::Pipes(control) => control.cancel(),
            Self::Serial(control) => control.cancel(),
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
            Self::Pipes(_) | Self::Serial(_) if value => Ok(()),
            Self::Pipes(_) | Self::Serial(_) => {
                Err(refused("fixed control pipes stay nonblocking"))
            }
        }
    }
    fn read_startup(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.read_startup(bytes, cut),
            Self::Pipes(control) => control.read_exact_until(bytes, cut),
            Self::Serial(control) => control.read_exact_until(bytes, cut),
        }
    }
    fn read_shared(&self, bytes: &mut [u8], cut: Instant) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.read_shared(bytes, cut),
            Self::Pipes(control) => control.read_exact_until(bytes, cut),
            Self::Serial(control) => control.read_exact_until(bytes, cut),
        }
    }
    fn write_startup(&self, bytes: &[u8], cut: Instant) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.write_startup(bytes, cut),
            Self::Pipes(control) => control.write_all_until(bytes, cut),
            Self::Serial(control) => control.write_all_until(bytes, cut),
        }
    }
    fn write_shared(&self, bytes: &[u8], cut: Instant) -> io::Result<()> {
        match self {
            Self::Legacy(stream) => stream.write_shared(bytes, cut),
            Self::Pipes(control) => control.write_all_until(bytes, cut),
            Self::Serial(control) => control.write_all_until(bytes, cut),
        }
    }
}

fn check_cut(cut: Instant, message: &'static str) -> io::Result<()> {
    if Instant::now() >= cut {
        Err(io::Error::new(io::ErrorKind::TimedOut, message))
    } else {
        Ok(())
    }
}
