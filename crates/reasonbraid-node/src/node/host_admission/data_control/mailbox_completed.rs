//! Closed terminal message DATA, never original response or completion custody.
use super::{mailbox_ready::RESPONSE_BYTES, remaining, NodePipeControl};
use crate::{MailboxStartupCallData, HOST_CONTROL_FRAME_BYTES};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::io;
use std::time::Instant;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    protocol: u8,
    kind: String,
    call: MailboxStartupCallData,
    response_bytes: u64,
    response_sha256: String,
    calls: u8,
    // Required fields: missing is not the same observation as explicit null.
    input_tokens: Box<RawValue>,
    output_tokens: Box<RawValue>,
}

pub(in crate::node) struct MailboxSourceCompletedData {
    call: MailboxStartupCallData,
    response_bytes: u64,
    response_sha256: String,
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}
impl std::fmt::Debug for MailboxSourceCompletedData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxSourceCompletedData { physical labels; no original completion proof }")
    }
}
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bounded matching mailbox source completion required",
    )
}
fn count(raw: &RawValue) -> io::Result<Option<u64>> {
    let token = raw.get();
    if token == "null" {
        return Ok(None);
    }
    // JSON -0 is an integer zero; -0.0 and 0e0 are floating-point values in
    // the existing Python codec. Do not erase that distinction through f64.
    if token == "-0" {
        return Ok(Some(0));
    }
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(refused());
    }
    token
        .parse::<u64>()
        .ok()
        .filter(|value| *value <= i64::MAX as u64)
        .map(Some)
        .ok_or_else(refused)
}
impl MailboxSourceCompletedData {
    fn parse(payload: &[u8], expected: &serde_json::Value) -> io::Result<Self> {
        if !(1..=HOST_CONTROL_FRAME_BYTES).contains(&payload.len()) {
            return Err(refused());
        }
        let wire: Wire = serde_json::from_slice(payload).map_err(|_| refused())?;
        if wire.protocol != 5
            || wire.kind != "mailbox_source_completed"
            || wire.calls != 1
            || !(1..=RESPONSE_BYTES).contains(&wire.response_bytes)
            || wire.response_sha256.len() != 64
            || !wire
                .response_sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(refused());
        }
        let data = Self {
            input_tokens: count(&wire.input_tokens)?,
            output_tokens: count(&wire.output_tokens)?,
            call: wire.call,
            response_bytes: wire.response_bytes,
            response_sha256: wire.response_sha256,
        };
        data.check_call(expected)?;
        Ok(data)
    }
    pub(in crate::node) fn check_call(&self, expected: &serde_json::Value) -> io::Result<()> {
        if self.call.source_labels().map_err(|_| refused())? != *expected {
            return Err(refused());
        }
        Ok(())
    }
    pub(in crate::node) fn response_bytes(&self) -> u64 {
        self.response_bytes
    }
    pub(in crate::node) fn response_sha256(&self) -> &str {
        &self.response_sha256
    }
    pub(in crate::node) fn calls(&self) -> u64 {
        1 // The closed wire requires exactly one reported call.
    }
    pub(in crate::node) fn input_tokens(&self) -> Option<u64> {
        self.input_tokens
    }
    pub(in crate::node) fn output_tokens(&self) -> Option<u64> {
        self.output_tokens
    }
}
pub(super) fn read(
    control: &NodePipeControl,
    expected: &serde_json::Value,
    cut: Instant,
) -> io::Result<MailboxSourceCompletedData> {
    let mut prefix = [0; 4];
    control.read_exact_until(&mut prefix, cut)?;
    let count = u32::from_be_bytes(prefix) as usize;
    if !(1..=HOST_CONTROL_FRAME_BYTES).contains(&count) {
        return Err(refused());
    }
    let mut payload = vec![0; count];
    control.read_exact_until(&mut payload, cut)?;
    let data = MailboxSourceCompletedData::parse(&payload, expected)?;
    // Completion is terminal on this source's control direction. A valid
    // prefix followed by extra bytes or a still-open writer cannot qualify.
    match control.read_exact_until(&mut [0; 1], cut) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {}
        Err(error) => return Err(error),
        Ok(()) => return Err(refused()),
    }
    remaining(cut)?;
    Ok(data)
}
