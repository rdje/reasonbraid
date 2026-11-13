//! Bounded physical worker terminal DATA; no original channel/join authority.
use super::remaining;
use crate::{
    decode_mailbox_answer_frames, decode_mailbox_lifecycle_frame, GuestMailboxAnswer,
    GuestMailboxLifecycleData, HOST_CONTROL_FRAME_BYTES, MAILBOX_ANSWER_MAX_FRAMES,
    MAILBOX_ANSWER_MAX_STREAM_BYTES,
};
use std::io;
use std::time::Instant;

pub(in crate::node::host_admission) struct MailboxWorkerTerminalData {
    answer: Option<GuestMailboxAnswer>,
    lifecycle: GuestMailboxLifecycleData,
}
impl std::fmt::Debug for MailboxWorkerTerminalData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxWorkerTerminalData { physical records; no original completion proof }")
    }
}
impl MailboxWorkerTerminalData {
    pub(in crate::node::host_admission) fn answer(&self) -> Option<&GuestMailboxAnswer> {
        self.answer.as_ref()
    }
    pub(in crate::node::host_admission) fn lifecycle(&self) -> &GuestMailboxLifecycleData {
        &self.lifecycle
    }
}
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bounded matching worker terminal stream required",
    )
}

/// Internal transport adapter only. The actual original channel must derive
/// its own fixed reader/context/cut and retain the once claim/native job before
/// awaiting. This function merely assembles DATA, accepting no owner or status.
pub(in crate::node::host_admission) fn read(
    mut exact: impl FnMut(&mut [u8]) -> io::Result<()>,
    scope: &str,
    source: u64,
    cut: Instant,
) -> io::Result<MailboxWorkerTerminalData> {
    if !(1..=8).contains(&source) {
        return Err(refused());
    }
    remaining(cut)?;
    let mut answer_stream = Vec::new();
    for index in 0..=MAILBOX_ANSWER_MAX_FRAMES {
        remaining(cut)?;
        let mut prefix = [0; 4];
        exact(&mut prefix)?;
        let count = u32::from_be_bytes(prefix) as usize;
        if !(1..=HOST_CONTROL_FRAME_BYTES).contains(&count) {
            return Err(refused());
        }
        let mut payload = vec![0; count];
        exact(&mut payload)?;
        remaining(cut)?;
        // Route the family only. This Value grants no semantic acceptance:
        // canonical strict decoders below still reject duplicate/unknown fields,
        // scalar types, sequence/offset/extent faults and invalid body syntax.
        let routing: serde_json::Value = serde_json::from_slice(&payload).map_err(|_| refused())?;
        match routing.get("kind").and_then(serde_json::Value::as_str) {
            Some("guest_mailbox_answer" | "guest_mailbox_nonpublishable") => {
                if index == MAILBOX_ANSWER_MAX_FRAMES
                    || answer_stream
                        .len()
                        .checked_add(count + 4)
                        .is_none_or(|size| size > MAILBOX_ANSWER_MAX_STREAM_BYTES)
                {
                    return Err(refused());
                }
                answer_stream.extend_from_slice(&prefix);
                answer_stream.extend_from_slice(&payload);
            }
            Some("guest_mailbox_lifecycle") => {
                let mut frame = prefix.to_vec();
                frame.extend_from_slice(&payload);
                let lifecycle = decode_mailbox_lifecycle_frame(scope, &frame)?;
                let answer = if answer_stream.is_empty() {
                    None
                } else {
                    Some(decode_mailbox_answer_frames(scope, source, &answer_stream)?)
                };
                if lifecycle
                    .source_sequence
                    .is_some_and(|actual| actual != source)
                    || (answer.is_some() && lifecycle.source_sequence != Some(source))
                    || (lifecycle.answer_published && answer.is_none())
                {
                    return Err(refused());
                }
                match exact(&mut [0; 1]) {
                    Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {}
                    Err(error) => return Err(error),
                    Ok(()) => return Err(refused()),
                }
                remaining(cut)?;
                return Ok(MailboxWorkerTerminalData { answer, lifecycle });
            }
            _ => return Err(refused()),
        }
    }
    Err(refused())
}
