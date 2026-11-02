//! Task-only answer record data; no channel, original owner or execution permit.
use std::io;

use serde::{Deserialize, Serialize};

pub const MAX_TASK_ANSWER_BYTES: usize = 32768;
// Fixed wire contract, usable as data even on hosts without Unix control I/O.
const MAX_FRAME_BYTES: usize = 4096;
const CHUNK_BYTES: usize = 1500;
const MAX_RECORDS: usize = MAX_TASK_ANSWER_BYTES.div_ceil(CHUNK_BYTES);

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bounded task answer record refused",
    )
}

fn context(scope: &str, source: u64) -> bool {
    !scope.is_empty()
        && scope.len() <= 256
        && scope
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        && (1..=i64::MAX as u64).contains(&source)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireAnswer {
    protocol: u8,
    kind: AnswerKind,
    scope_id: String,
    source_sequence: u64,
    chunk_sequence: usize,
    offset: usize,
    total_bytes: usize,
    data_hex: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum AnswerKind {
    GuestTaskAnswer,
}

/// Complete bounded UTF-8 answer data, including empty text. Clone, matching
/// labels and successful decoding create no original source, receive claim,
/// cleanup, SDK acknowledgement, host outcome or settlement authority.
#[derive(Clone, PartialEq, Eq)]
pub struct GuestTaskAnswer {
    bytes: Vec<u8>,
}
impl std::fmt::Debug for GuestTaskAnswer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("GuestTaskAnswer { bounded untrusted UTF-8 data }")
    }
}

impl GuestTaskAnswer {
    /// Validate complete data only; partial chunks must be assembled first.
    pub fn from_bytes(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > MAX_TASK_ANSWER_BYTES || std::str::from_utf8(bytes).is_err() {
            return Err(refused());
        }
        Ok(Self {
            bytes: bytes.to_vec(),
        })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Encode length-prefixed records only. No channel is read or written and
    /// caller-provided context labels establish no original scope/source proof.
    pub fn frames(&self, scope: &str, source: u64) -> io::Result<Vec<Vec<u8>>> {
        if !context(scope, source) {
            return Err(refused());
        }
        let mut frames = Vec::new();
        for index in 0..self.bytes.len().div_ceil(CHUNK_BYTES).max(1) {
            let offset = index * CHUNK_BYTES;
            let chunk = &self.bytes[offset..(offset + CHUNK_BYTES).min(self.bytes.len())];
            let mut data_hex = String::with_capacity(chunk.len() * 2);
            const HEX: &[u8; 16] = b"0123456789abcdef";
            for byte in chunk {
                data_hex.push(HEX[(byte >> 4) as usize] as char);
                data_hex.push(HEX[(byte & 15) as usize] as char);
            }
            let payload = serde_json::to_vec(&WireAnswer {
                protocol: 4,
                kind: AnswerKind::GuestTaskAnswer,
                scope_id: scope.into(),
                source_sequence: source,
                chunk_sequence: index + 1,
                offset,
                total_bytes: self.bytes.len(),
                data_hex,
            })
            .map_err(|_| refused())?;
            if payload.len() > MAX_FRAME_BYTES {
                return Err(refused());
            }
            let mut frame = Vec::with_capacity(payload.len() + 4);
            frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            frame.extend_from_slice(&payload);
            frames.push(frame);
        }
        Ok(frames)
    }

    /// Decode one expected ordered payload, returning raw bytes and total.
    /// UTF-8 is checked only on complete assembly via from_bytes. Callers must
    /// retain actual source/receive/cut custody separately; these are data checks.
    pub fn parse_chunk(
        scope: &str,
        source: u64,
        sequence: usize,
        offset: usize,
        total: Option<usize>,
        payload: &[u8],
    ) -> io::Result<(Vec<u8>, usize)> {
        if !context(scope, source)
            || !(1..=MAX_RECORDS).contains(&sequence)
            || offset != (sequence - 1) * CHUNK_BYTES
            || sequence > 1 && total.is_none()
            || payload.is_empty()
            || payload.len() > MAX_FRAME_BYTES
        {
            return Err(refused());
        }
        let row: WireAnswer = serde_json::from_slice(payload).map_err(|_| refused())?;
        if row.protocol != 4
            || row.scope_id != scope
            || row.source_sequence != source
            || row.chunk_sequence != sequence
            || row.offset != offset
            || row.total_bytes > MAX_TASK_ANSWER_BYTES
            || total.is_some_and(|expected| expected != row.total_bytes)
        {
            return Err(refused());
        }
        let remaining = row.total_bytes.checked_sub(offset).ok_or_else(refused)?;
        if remaining == 0 && !(row.total_bytes == 0 && sequence == 1) {
            return Err(refused());
        }
        let count = CHUNK_BYTES.min(remaining);
        if row.data_hex.len() != count * 2 {
            return Err(refused());
        }
        fn nibble(byte: u8) -> io::Result<u8> {
            match byte {
                b'0'..=b'9' => Ok(byte - b'0'),
                b'a'..=b'f' => Ok(byte - b'a' + 10),
                _ => Err(refused()),
            }
        }
        let (pairs, _) = row.data_hex.as_bytes().as_chunks::<2>();
        let bytes = pairs
            .iter()
            .map(|pair| Ok(nibble(pair[0])? * 16 + nibble(pair[1])?))
            .collect::<io::Result<Vec<u8>>>()?;
        Ok((bytes, row.total_bytes))
    }
}

#[cfg(test)]
mod tests;
