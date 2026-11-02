//! Pure mailbox input record DATA. No channel, original scope or startup claim.
use super::{decode_envelope, MAX_MAILBOX_RUN_JSON_BYTES};
use serde::{Deserialize, Serialize};
use std::io;

pub(super) const CHUNK_BYTES: usize = 1500;
pub(super) const FRAME_BYTES: usize = 4096;
pub const MAILBOX_INPUT_MAX_FRAMES: usize = MAX_MAILBOX_RUN_JSON_BYTES.div_ceil(CHUNK_BYTES);
pub const MAILBOX_INPUT_MAX_STREAM_BYTES: usize = MAILBOX_INPUT_MAX_FRAMES * (FRAME_BYTES + 4);

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bounded mailbox input records refused",
    )
}
pub(super) fn context(scope: &str) -> bool {
    !scope.is_empty()
        && scope.len() <= 256
        && scope
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    GuestMailboxInput,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    protocol: u8,
    kind: Kind,
    scope_id: String,
    sequence: usize,
    offset: usize,
    total_bytes: usize,
    data_hex: String,
}

fn validate_input(data: &[u8]) -> io::Result<()> {
    let envelope = decode_envelope(data).map_err(|_| refused())?;
    let original: serde_json::Value = serde_json::from_slice(data).map_err(|_| refused())?;
    let canonical = serde_json::to_value(&envelope).map_err(|_| refused())?;
    // Canonical PRODUCER values, independent of JSON key order/whitespace or
    // string escape spelling. General core serde accepts additional UUID/time
    // spellings/defaults; records do not silently normalize their original bytes.
    if original != canonical {
        return Err(refused());
    }
    Ok(())
}

/// Validate the complete envelope and encode data only. No channel write or
/// actual scope/cut/cancel/admission/source ownership is implied by these labels.
pub fn encode_mailbox_input_frames(scope: &str, data: &[u8]) -> io::Result<Vec<Vec<u8>>> {
    if !context(scope) {
        return Err(refused());
    }
    validate_input(data)?;
    let mut frames = Vec::with_capacity(data.len().div_ceil(CHUNK_BYTES));
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for (index, chunk) in data.chunks(CHUNK_BYTES).enumerate() {
        let mut data_hex = String::with_capacity(chunk.len() * 2);
        for byte in chunk {
            data_hex.push(HEX[(byte >> 4) as usize] as char);
            data_hex.push(HEX[(byte & 15) as usize] as char);
        }
        let payload = serde_json::to_vec(&Record {
            protocol: 5,
            kind: Kind::GuestMailboxInput,
            scope_id: scope.into(),
            sequence: index + 1,
            offset: index * CHUNK_BYTES,
            total_bytes: data.len(),
            data_hex,
        })
        .map_err(|_| refused())?;
        if payload.len() > FRAME_BYTES {
            return Err(refused());
        }
        let mut frame = Vec::with_capacity(payload.len() + 4);
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&payload);
        frames.push(frame);
    }
    Ok(frames)
}

/// Decode a complete finite framed stream, preserving every original JSON byte.
/// Each prefix/extent is checked before its serde or output allocation. Full
/// envelope validation precedes return. This reads no socket or file, constructs
/// no original owner and pins no current permission; actual transport must bound
/// its own receive buffer before calling this pure data reader.
pub fn decode_mailbox_input_frames(scope: &str, stream: &[u8]) -> io::Result<Vec<u8>> {
    if !context(scope) || stream.is_empty() || stream.len() > MAILBOX_INPUT_MAX_STREAM_BYTES {
        return Err(refused());
    }
    let mut offset = 0;
    let mut data: Option<Vec<u8>> = None;
    let mut total = None;
    for sequence in 1..=MAILBOX_INPUT_MAX_FRAMES {
        let prefix = stream.get(offset..offset + 4).ok_or_else(refused)?;
        let length = u32::from_be_bytes(prefix.try_into().map_err(|_| refused())?) as usize;
        if length == 0 || length > FRAME_BYTES {
            return Err(refused());
        }
        offset += 4;
        let payload = stream.get(offset..offset + length).ok_or_else(refused)?;
        offset += length;
        let row: Record = serde_json::from_slice(payload).map_err(|_| refused())?;
        if row.protocol != 5
            || row.scope_id != scope
            || row.sequence != sequence
            || row.offset != (sequence - 1) * CHUNK_BYTES
            || row.total_bytes == 0
            || row.total_bytes > MAX_MAILBOX_RUN_JSON_BYTES
            || total.is_some_and(|total| total != row.total_bytes)
        {
            return Err(refused());
        }
        let remaining = row
            .total_bytes
            .checked_sub(row.offset)
            .ok_or_else(refused)?;
        if remaining == 0 {
            return Err(refused());
        }
        let count = remaining.min(CHUNK_BYTES);
        if row.data_hex.len() != count * 2 {
            return Err(refused());
        }
        // Only after total/offset/count have been checked allocate one finite
        // complete buffer. Ordered records cannot extend it beyond that total.
        let buffer = data.get_or_insert_with(|| Vec::with_capacity(row.total_bytes));
        if buffer.len() != row.offset {
            return Err(refused());
        }
        for pair in row.data_hex.as_bytes().as_chunks::<2>().0 {
            fn nibble(byte: u8) -> io::Result<u8> {
                match byte {
                    b'0'..=b'9' => Ok(byte - b'0'),
                    b'a'..=b'f' => Ok(byte - b'a' + 10),
                    _ => Err(refused()),
                }
            }
            buffer.push(nibble(pair[0])? * 16 + nibble(pair[1])?);
        }
        total = Some(row.total_bytes);
        if buffer.len() == row.total_bytes {
            if offset != stream.len() {
                return Err(refused());
            }
            validate_input(buffer)?;
            return Ok(data.expect("complete mailbox buffer retained"));
        }
    }
    Err(refused())
}

#[cfg(test)]
mod tests;
