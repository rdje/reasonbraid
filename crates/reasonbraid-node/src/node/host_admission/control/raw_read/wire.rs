//! Private data grammar shared with the fixed helper, never cleanup authority.
use std::io;

use serde::{Deserialize, Serialize};

use super::super::refused;

pub(super) const MAX_READ: usize = super::super::HOST_CONTROL_FRAME_BYTES + 5;
const REQUEST: &[u8] = b"RB-RAW-READ-1\n";
const RESULT: &[u8] = b"RB-RAW-RESULT-1\n";
const MAX_ERRORS: usize = 320;
const MAX_RECORD: usize = 256;
const MAX_DIAGNOSTIC: usize = 2 + MAX_ERRORS * (MAX_RECORD + 1);
pub(super) const MAX_RESULT: usize = RESULT.len() + 5 + MAX_DIAGNOSTIC;
pub(super) const DATA: u8 = 0;
pub(super) const EOF: u8 = 1;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FailureRecord {
    #[serde(rename = "type")]
    kind: String,
    errno: serde_json::Value,
    message: String,
}

pub(super) struct ResultData {
    pub(super) status: u8,
    pub(super) data: Vec<u8>,
    pub(super) records: Vec<FailureRecord>,
}

pub(super) fn request(minimum: usize, maximum: usize) -> io::Result<Vec<u8>> {
    bounds(minimum, maximum)?;
    let mut result = REQUEST.to_vec();
    result.extend_from_slice(&(minimum as u32).to_be_bytes());
    result.extend_from_slice(&(maximum as u32).to_be_bytes());
    Ok(result)
}

fn bounds(minimum: usize, maximum: usize) -> io::Result<()> {
    if minimum == 0 || minimum > maximum || maximum > MAX_READ {
        return Err(refused("bounded private raw read extents required"));
    }
    Ok(())
}

pub(super) fn parse(bytes: &[u8], minimum: usize, maximum: usize) -> io::Result<ResultData> {
    bounds(minimum, maximum)?;
    let header = RESULT.len() + 5;
    if bytes.len() < header || bytes.len() > MAX_RESULT || !bytes.starts_with(RESULT) {
        return Err(refused("fixed bounded raw read result required"));
    }
    let status = bytes[RESULT.len()];
    let length = u32::from_be_bytes(
        bytes[RESULT.len() + 1..header]
            .try_into()
            .map_err(|_| refused("fixed raw read length required"))?,
    ) as usize;
    let payload = &bytes[header..];
    if length != payload.len() {
        return Err(refused("exact private raw read result required"));
    }
    let mut result = ResultData {
        status,
        data: Vec::new(),
        records: Vec::new(),
    };
    match status {
        DATA if (minimum..=maximum).contains(&length) => result.data = payload.to_vec(),
        EOF if length < minimum => result.data = payload.to_vec(),
        2 | 3 if (1..=MAX_DIAGNOSTIC).contains(&length) => {
            let records: Vec<FailureRecord> = serde_json::from_slice(payload)
                .map_err(|_| refused("private raw read failure schema refused"))?;
            if records.is_empty() || records.len() > MAX_ERRORS {
                return Err(refused("bounded private raw read failure count required"));
            }
            for record in &records {
                let name = record.kind.as_bytes();
                let encoded = serde_json::to_string(record)
                    .map_err(|_| refused("private raw read failure encoding refused"))?;
                // Match Python ensure_ascii=True, including surrogate pairs.
                let encoded_length: usize = encoded
                    .chars()
                    .map(|ch| {
                        if (' '..='~').contains(&ch) {
                            1
                        } else if u32::from(ch) <= 0xffff {
                            6
                        } else {
                            12
                        }
                    })
                    .sum();
                if name.is_empty()
                    || name.len() > 64
                    || !(name[0].is_ascii_alphabetic() || name[0] == b'_')
                    || name
                        .iter()
                        .any(|ch| !ch.is_ascii_alphanumeric() && !matches!(ch, b'_' | b'.'))
                    || record.message.len() > 128
                    || encoded_length > MAX_RECORD
                    || !(record.errno.is_null()
                        || record
                            .errno
                            .as_i64()
                            .is_some_and(|value| i32::try_from(value).is_ok()))
                {
                    return Err(refused("bounded private raw read failure record required"));
                }
            }
            result.records = records;
        }
        4 if payload.is_empty() => {}
        _ => return Err(refused("private raw read status or extent refused")),
    }
    Ok(result)
}

pub(super) fn expected_exit(status: u8) -> i32 {
    if matches!(status, 3 | 4) {
        1
    } else {
        0
    }
}

#[derive(Debug)]
pub(super) struct HelperFailure {
    pub(super) status: u8,
    pub(super) records: Vec<FailureRecord>,
}
impl std::fmt::Display for HelperFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "private raw read refused (status {}, {} diagnostic records)",
            self.status,
            self.records.len()
        )
    }
}
impl std::error::Error for HelperFailure {}
