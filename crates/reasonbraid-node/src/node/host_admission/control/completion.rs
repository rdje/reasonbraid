//! Bounded completion data; only the fixed worker owner supplies origin.
use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;

use super::{refused, HOST_CONTROL_FRAME_BYTES, MAX_WAIT};

/// Sanitized independent completion counts, not standalone accounting authority.
/// No public constructor/serde/clone can inject it into an original worker.
/// Unknown byte/time dimensions are not inferred from token counts or exit.
pub struct HostFixtureCompletion {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}
impl std::fmt::Debug for HostFixtureCompletion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostFixtureCompletion { private original-channel data }")
    }
}
impl HostFixtureCompletion {
    pub fn calls(&self) -> u64 {
        1
    }
    pub fn input_tokens(&self) -> Option<u64> {
        self.input_tokens
    }
    pub fn output_tokens(&self) -> Option<u64> {
        self.output_tokens
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    protocol: u8,
    kind: Kind,
    scope_id: String,
    call_id: String,
    calls: u64,
    // Value requires each field to be present, while still admitting explicit
    // null. Missing Option fields would silently become unknown instead.
    input_tokens: Value,
    output_tokens: Value,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Completed,
}

fn count(value: Value) -> io::Result<Option<u64>> {
    match value {
        Value::Null => Ok(None),
        Value::Number(number) => number
            .as_u64()
            .filter(|n| *n <= i64::MAX as u64)
            .map(Some)
            .ok_or_else(|| refused("invalid completion count")),
        _ => Err(refused("invalid completion count")),
    }
}

pub(super) fn read_completion(
    stream: &mut UnixStream,
    scope_id: &str,
    call_id: &str,
    deadline: Instant,
) -> io::Result<HostFixtureCompletion> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() || remaining > MAX_WAIT {
        return Err(refused("finite completion deadline required"));
    }
    // Darwin may reject SO_RCVTIMEO after peer closure despite queued bytes.
    // Local nonblocking mode reads those bytes without treating EOF as liveness.
    stream.set_nonblocking(true)?;
    let mut prefix = [0; 4];
    read_piece(stream, &mut prefix, deadline)?;
    let length = u32::from_be_bytes(prefix) as usize;
    if length == 0 || length > HOST_CONTROL_FRAME_BYTES {
        return Err(refused("invalid completion extent"));
    }
    let mut data = vec![0; length];
    read_piece(stream, &mut data, deadline)?;
    let wire: Wire =
        serde_json::from_slice(&data).map_err(|_| refused("invalid completion frame"))?;
    if wire.protocol != 1
        || !matches!(wire.kind, Kind::Completed)
        || wire.scope_id != scope_id
        || wire.call_id != call_id
        || wire.calls != 1
    {
        return Err(refused("wrong original completion binding"));
    }
    Ok(HostFixtureCompletion {
        input_tokens: count(wire.input_tokens)?,
        output_tokens: count(wire.output_tokens)?,
    })
}

pub(in crate::node::host_admission) fn read_piece(
    stream: &mut UnixStream,
    mut bytes: &mut [u8],
    deadline: Instant,
) -> io::Result<()> {
    while !bytes.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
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
    if Instant::now() >= deadline {
        return Err(io::Error::from(io::ErrorKind::TimedOut));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
