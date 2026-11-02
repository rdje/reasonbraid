//! Complete answer/nonpublishable DATA records. No original completion proof.
use super::{
    input::{context, CHUNK_BYTES, FRAME_BYTES},
    GuestMailboxAnswer,
};
use reasonbraid_core::{MailboxNonpublishableReason, MAX_MAILBOX_BODY_BYTES};
use serde::{Deserialize, Serialize};
use std::io;

pub const MAILBOX_ANSWER_MAX_FRAMES: usize = MAX_MAILBOX_BODY_BYTES.div_ceil(CHUNK_BYTES);
pub const MAILBOX_ANSWER_MAX_STREAM_BYTES: usize = MAILBOX_ANSWER_MAX_FRAMES * (FRAME_BYTES + 4);

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bounded mailbox answer records refused",
    )
}
fn valid_context(scope: &str, source: u64) -> bool {
    context(scope) && (1..=i64::MAX as u64).contains(&source)
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Record {
    GuestMailboxAnswer {
        protocol: u8,
        scope_id: String,
        source_sequence: u64,
        chunk_sequence: usize,
        offset: usize,
        total_bytes: usize,
        data_hex: String,
    },
    GuestMailboxNonpublishable {
        protocol: u8,
        scope_id: String,
        source_sequence: u64,
        reason: MailboxNonpublishableReason,
    },
}
fn frame(record: Record) -> io::Result<Vec<u8>> {
    let payload = serde_json::to_vec(&record).map_err(|_| refused())?;
    if payload.len() > FRAME_BYTES {
        return Err(refused());
    }
    let mut result = Vec::with_capacity(payload.len() + 4);
    result.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    result.extend_from_slice(&payload);
    Ok(result)
}

impl GuestMailboxAnswer {
    /// Encode only complete outcome DATA, not a provider/cleanup observation.
    /// Invalid output is named without copying it into a substitute answer.
    /// Scope/source labels supply correlation only and cannot create custody.
    pub fn frames(&self, scope: &str, source: u64) -> io::Result<Vec<Vec<u8>>> {
        if !valid_context(scope, source) {
            return Err(refused());
        }
        match self {
            Self::Nonpublishable(reason) => Ok(vec![frame(Record::GuestMailboxNonpublishable {
                protocol: 5,
                scope_id: scope.into(),
                source_sequence: source,
                reason: *reason,
            })?]),
            Self::Answer(body) => {
                let bytes = body.as_str().as_bytes();
                let mut result = Vec::with_capacity(bytes.len().div_ceil(CHUNK_BYTES));
                const HEX: &[u8; 16] = b"0123456789abcdef";
                for (index, chunk) in bytes.chunks(CHUNK_BYTES).enumerate() {
                    let mut data_hex = String::with_capacity(chunk.len() * 2);
                    for byte in chunk {
                        data_hex.push(HEX[(byte >> 4) as usize] as char);
                        data_hex.push(HEX[(byte & 15) as usize] as char);
                    }
                    result.push(frame(Record::GuestMailboxAnswer {
                        protocol: 5,
                        scope_id: scope.into(),
                        source_sequence: source,
                        chunk_sequence: index + 1,
                        offset: index * CHUNK_BYTES,
                        total_bytes: bytes.len(),
                        data_hex,
                    })?);
                }
                Ok(result)
            }
        }
    }
}

/// Decode one complete finite data stream. Missing/partial/extra/malformed data
/// refuses, never becoming empty output or a known outcome. Actual transport
/// must separately bound its receive buffers, retain original source/cut/cancel
/// and establish completion/usage/cleanup through its real joined owner.
pub fn decode_mailbox_answer_frames(
    scope: &str,
    source: u64,
    stream: &[u8],
) -> io::Result<GuestMailboxAnswer> {
    if !valid_context(scope, source)
        || stream.is_empty()
        || stream.len() > MAILBOX_ANSWER_MAX_STREAM_BYTES
    {
        return Err(refused());
    }
    let mut cursor = 0;
    let mut data: Option<Vec<u8>> = None;
    let mut total = None;
    for sequence in 1..=MAILBOX_ANSWER_MAX_FRAMES {
        let prefix = stream.get(cursor..cursor + 4).ok_or_else(refused)?;
        let length = u32::from_be_bytes(prefix.try_into().map_err(|_| refused())?) as usize;
        if length == 0 || length > FRAME_BYTES {
            return Err(refused());
        }
        cursor += 4;
        let payload = stream.get(cursor..cursor + length).ok_or_else(refused)?;
        cursor += length;
        let record: Record = serde_json::from_slice(payload).map_err(|_| refused())?;
        match record {
            Record::GuestMailboxNonpublishable {
                protocol,
                scope_id,
                source_sequence,
                reason,
            } => {
                if protocol != 5
                    || scope_id != scope
                    || source_sequence != source
                    || sequence != 1
                    || cursor != stream.len()
                {
                    return Err(refused());
                }
                return Ok(GuestMailboxAnswer::Nonpublishable(reason));
            }
            Record::GuestMailboxAnswer {
                protocol,
                scope_id,
                source_sequence,
                chunk_sequence,
                offset,
                total_bytes,
                data_hex,
            } => {
                if protocol != 5
                    || scope_id != scope
                    || source_sequence != source
                    || chunk_sequence != sequence
                    || offset != (sequence - 1) * CHUNK_BYTES
                    || total_bytes == 0
                    || total_bytes > MAX_MAILBOX_BODY_BYTES
                    || total.is_some_and(|total| total != total_bytes)
                {
                    return Err(refused());
                }
                let remaining = total_bytes.checked_sub(offset).ok_or_else(refused)?;
                if remaining == 0 || data_hex.len() != remaining.min(CHUNK_BYTES) * 2 {
                    return Err(refused());
                }
                let buffer = data.get_or_insert_with(|| Vec::with_capacity(total_bytes));
                if buffer.len() != offset {
                    return Err(refused());
                }
                for pair in data_hex.as_bytes().as_chunks::<2>().0 {
                    fn nibble(byte: u8) -> io::Result<u8> {
                        match byte {
                            b'0'..=b'9' => Ok(byte - b'0'),
                            b'a'..=b'f' => Ok(byte - b'a' + 10),
                            _ => Err(refused()),
                        }
                    }
                    buffer.push(nibble(pair[0])? * 16 + nibble(pair[1])?);
                }
                total = Some(total_bytes);
                if buffer.len() == total_bytes {
                    if cursor != stream.len() {
                        return Err(refused());
                    }
                    // Validate UTF-8/NUL only after complete assembly; a chunk
                    // may split a multi-byte scalar. An invalid Answer claim
                    // is malformed wire DATA, not an invented named outcome.
                    let answer = GuestMailboxAnswer::from_bytes(buffer);
                    if matches!(answer, GuestMailboxAnswer::Nonpublishable(_)) {
                        return Err(refused());
                    }
                    return Ok(answer);
                }
            }
        }
    }
    Err(refused())
}

#[cfg(test)]
mod tests;
