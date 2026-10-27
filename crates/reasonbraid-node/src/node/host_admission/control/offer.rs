//! Fixed preparation data from original Node call custody, never a spend grant.
use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use super::{refused, HostCallControl, HOST_CONTROL_FRAME_BYTES, MAX_WAIT};

/// Immutable host configuration for the fixed fixture worker. Scope/call ids,
/// commands, programs, credentials, endpoints and model choices are not inputs.
/// Paths are only data here; the protected worker validates actual file custody.
#[derive(Clone)]
pub struct HostFixtureConfig {
    profile: String,
    work: String,
    port: u16,
    lifetime_ms: u64,
}
impl std::fmt::Debug for HostFixtureConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostFixtureConfig { private preparation data }")
    }
}
impl HostFixtureConfig {
    /// Require canonical bounded repository-relative paths, a nonzero loopback
    /// fixture port and whole lifetime milliseconds in 1..=30000. No file opens.
    pub fn new(profile: &str, work: &str, port: u16, lifetime_ms: u64) -> io::Result<Self> {
        relative(profile)?;
        relative(work)?;
        if profile == work || port == 0 || !(1..=30000).contains(&lifetime_ms) {
            return Err(refused("invalid fixed preparation configuration"));
        }
        Ok(Self {
            profile: profile.into(),
            work: work.into(),
            port,
            lifetime_ms,
        })
    }
    pub(in crate::node::host_admission) fn check_hold(
        &self,
        hold: &crate::HostCallHold,
    ) -> io::Result<()> {
        if Duration::from_millis(self.lifetime_ms)
            > Duration::from_secs(hold.maximum.dimensions().wall_clock_seconds.unwrap_or(0))
        {
            return Err(refused(
                "preparation lifetime exceeds original call wall bound",
            ));
        }
        Ok(())
    }
    pub fn profile(&self) -> &str {
        &self.profile
    }
    pub fn work(&self) -> &str {
        &self.work
    }
    pub fn port(&self) -> u16 {
        self.port
    }
    pub fn lifetime_ms(&self) -> u64 {
        self.lifetime_ms
    }
}

impl HostCallControl<'_> {
    /// Claim one private prepare offer before validation/I/O. The original scope
    /// and call are taken from this controller's pending custody, never config.
    /// This is blocking I/O; async callers must use a blocking task. Failure
    /// poisons/closes the channel and retains all conservative holds. No child,
    /// Dispatch, provider grant, usage or cleanup/origin proof is produced here.
    pub fn send_prepare(
        &mut self,
        config: &HostFixtureConfig,
        deadline: Instant,
    ) -> io::Result<()> {
        let prior = self.offered;
        self.offered = true;
        let result = self.write_prepare(config, deadline, prior);
        if result.is_err() {
            self.close_channel();
        }
        result
    }

    fn write_prepare(
        &mut self,
        config: &HostFixtureConfig,
        deadline: Instant,
        prior: bool,
    ) -> io::Result<()> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let hold = self.hold();
        if prior
            || self.received
            || self.worker.is_some()
            || remaining.is_zero()
            || remaining > MAX_WAIT
        {
            return Err(refused("invalid original-call preparation state or bound"));
        }
        config.check_hold(hold)?;
        let bytes = serde_json::to_vec(&serde_json::json!({
            "protocol": 1, "kind": "prepare", "scope_id": hold.scope_id,
            "call_id": hold.call_id, "profile": config.profile,
            "work": config.work, "port": config.port, "lifetime_ms": config.lifetime_ms,
        }))
        .map_err(|_| refused("invalid fixed preparation frame"))?;
        if bytes.is_empty() || bytes.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(refused("invalid fixed preparation extent"));
        }
        let stream = self
            .controller
            .as_mut()
            .ok_or_else(|| refused("closed host controller"))?;
        write_until(stream, &(bytes.len() as u32).to_be_bytes(), deadline)?;
        write_until(stream, &bytes, deadline)
    }
}

pub(in crate::node::host_admission) fn relative(value: &str) -> io::Result<()> {
    if value.is_empty() || value.len() > 1024 || value.split('/').count() > 16 {
        return Err(refused("bounded relative preparation path required"));
    }
    for part in value.split('/') {
        if part.is_empty()
            || part.len() > 255
            || matches!(part, "." | ".." | ".git")
            || !part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
        {
            return Err(refused("canonical relative preparation path required"));
        }
    }
    Ok(())
}

pub(in crate::node::host_admission) fn write_until(
    stream: &mut UnixStream,
    mut bytes: &[u8],
    deadline: Instant,
) -> io::Result<()> {
    while !bytes.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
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
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "host prepare deadline",
        ));
    }
    Ok(())
}
