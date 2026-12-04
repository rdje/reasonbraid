//! Full-bound mailbox DATA and operator file custody; no runtime or host owner.
use chrono::{DateTime, Utc};
use reasonbraid_adapter::RunRequest;
use reasonbraid_core::{
    MailboxBody, MailboxCommandData, MailboxNonpublishableReason, MailboxOutcome, UtcTimestamp,
    MAX_MAILBOX_BODY_BYTES, MAX_MAILBOX_COMMAND_JSON_BYTES,
};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

mod answer;
mod lifecycle;
mod source;
pub use source::MAX_MAILBOX_SOURCE_REQUEST_BYTES;
mod profile;
pub use profile::{
    GuestMailboxProfile, GuestSystemMailboxProfile, HeldGuestMailboxProfile,
    HeldGuestSystemMailboxProfile, MAILBOX_CLI_OTHER_BYTES, MAX_MAILBOX_CLI_CAPTURE_BYTES,
    MAX_MAILBOX_PROFILE_JSON_BYTES,
};
mod input;
pub use answer::{
    decode_mailbox_answer_frames, MAILBOX_ANSWER_MAX_FRAMES, MAILBOX_ANSWER_MAX_STREAM_BYTES,
};
pub use input::{
    decode_mailbox_input_frames, encode_mailbox_input_frames, MAILBOX_INPUT_MAX_FRAMES,
    MAILBOX_INPUT_MAX_STREAM_BYTES,
};
pub use lifecycle::{
    decode_mailbox_lifecycle_frame, GuestMailboxLifecycleData, MailboxVmCaptureData,
    MailboxVmOutcomeData, MailboxVmThreadData, MAILBOX_LIFECYCLE_MAX_FRAME_BYTES,
    MAILBOX_LIFECYCLE_MAX_STREAM_BYTES,
};

/// Distinct internal run-spec name, not an installed or qualified runtime profile.
pub const GUEST_MAILBOX_PROFILE: &str = "darwin_arm64_serial_mailbox";
const PREFIX: &[u8] =
    br#"{"kind":"guest_mailbox","profile":"darwin_arm64_serial_mailbox","version":1,"command":"#;
/// Full canonical command plus exact fixed envelope prefix and closing brace.
/// This allowance is separate from contribution task and runtime/source limits.
pub const MAX_MAILBOX_RUN_JSON_BYTES: usize = MAX_MAILBOX_COMMAND_JSON_BYTES + PREFIX.len() + 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    GuestMailbox,
}
#[derive(Clone, Serialize, Deserialize)]
enum Profile {
    #[serde(rename = "darwin_arm64_serial_mailbox")]
    Mailbox,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    kind: Kind,
    profile: Profile,
    version: u8,
    command: MailboxCommandData,
}

fn decode_envelope(bytes: &[u8]) -> Result<Envelope, GuestMailboxDataError> {
    if bytes.len() > MAX_MAILBOX_RUN_JSON_BYTES {
        return Err(GuestMailboxDataError::TooLarge {
            maximum: MAX_MAILBOX_RUN_JSON_BYTES,
        });
    }
    let envelope: Envelope =
        serde_json::from_slice(bytes).map_err(|_| GuestMailboxDataError::InvalidData)?;
    if envelope.version != 1 {
        return Err(GuestMailboxDataError::InvalidData);
    }
    Ok(envelope)
}

/// Fixed diagnostics retain no untrusted serde field, body or source chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuestMailboxDataError {
    TooLarge { maximum: usize },
    InvalidData,
    InvalidDeadline,
}
impl std::fmt::Display for GuestMailboxDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::TooLarge { .. } => "mailbox run exceeds its finite encoded allowance",
            Self::InvalidData => "invalid closed mailbox run data",
            Self::InvalidDeadline => "mailbox run cut is outside the original reservation window",
        })
    }
}
impl std::error::Error for GuestMailboxDataError {}

/// Cloneable untrusted data. Even exact command/SDK matches supply no current
/// admission, original custody, provider request, completion or accounting proof.
#[derive(Clone, PartialEq, Eq)]
pub struct GuestMailboxRun {
    command: MailboxCommandData,
    encoded: Vec<u8>,
    deadline: DateTime<Utc>,
}
impl std::fmt::Debug for GuestMailboxRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestMailboxRun { bounded untrusted mailbox data }")
    }
}
impl GuestMailboxRun {
    pub fn from_command(
        command: &MailboxCommandData,
        deadline: DateTime<Utc>,
    ) -> Result<Self, GuestMailboxDataError> {
        let window = &command.as_parts().reservation;
        // Structural data cut only: do not sample now or renew expired history.
        let cut = UtcTimestamp::from(deadline);
        if cut <= window.issued_at || cut > window.expires_at {
            return Err(GuestMailboxDataError::InvalidDeadline);
        }
        let envelope = Envelope {
            kind: Kind::GuestMailbox,
            profile: Profile::Mailbox,
            version: 1,
            command: command.clone(),
        };
        let encoded =
            serde_json::to_vec(&envelope).map_err(|_| GuestMailboxDataError::InvalidData)?;
        if encoded.len() > MAX_MAILBOX_RUN_JSON_BYTES {
            return Err(GuestMailboxDataError::TooLarge {
                maximum: MAX_MAILBOX_RUN_JSON_BYTES,
            });
        }
        Ok(Self {
            command: envelope.command,
            encoded,
            deadline,
        })
    }

    /// Bound the complete raw envelope BEFORE serde allocation. Whitespace and
    /// alternate spellings consume the same finite allowance; canonical output
    /// preserves the exact decoded participant strings without normalization.
    pub fn from_json_slice(
        bytes: &[u8],
        deadline: DateTime<Utc>,
    ) -> Result<Self, GuestMailboxDataError> {
        let envelope = decode_envelope(bytes)?;
        Self::from_command(&envelope.command, deadline)
    }

    pub fn command(&self) -> &MailboxCommandData {
        &self.command
    }
    pub fn deadline(&self) -> DateTime<Utc> {
        self.deadline
    }
    pub fn encoded_payload(&self) -> &[u8] {
        &self.encoded
    }

    /// Adapter SDK data only. No paths/credentials/runtime/provider selectors or budget
    /// hint are inserted; command authority references remain correlation DATA.
    pub fn request(&self) -> RunRequest {
        RunRequest {
            payload: serde_json::from_slice(&self.encoded)
                .expect("validated canonical mailbox envelope"),
            deadline: Some(self.deadline.into()),
            budget_hint: None,
        }
    }

    /// Exact immutable command comparison only, never original-owner proof.
    pub fn matches_command_data(&self, command: &MailboxCommandData) -> bool {
        self.command == *command
    }
}

// The SDK exposes an already allocated Value. Count its serialization into a bounded
// sink BEFORE cloning/decoding it, avoiding another unbounded encoded buffer or
// copy of an arbitrarily large caller value. No file or external I/O is involved.
enum Children<'a> {
    Array(std::slice::Iter<'a, serde_json::Value>),
    Object(serde_json::map::Values<'a>),
}
impl<'a> Children<'a> {
    fn next(&mut self) -> Option<&'a serde_json::Value> {
        match self {
            Self::Array(values) => values.next(),
            Self::Object(values) => values.next(),
        }
    }
}

fn check_value_structure(value: &serde_json::Value) -> Result<(), GuestMailboxDataError> {
    // A valid closed command envelope has at most five object layers. Eight
    // permits every such value, while bounding recursion before serialization
    // or cloning arbitrary SDK Values. The iterative stack borrows only eight
    // iterators; even a huge flat invalid array cannot grow it by its width.
    let mut stack: Vec<Children<'_>> = Vec::with_capacity(8);
    let mut next = Some(value);
    let mut nodes = 0;
    while let Some(value) = next {
        nodes += 1;
        if nodes > MAX_MAILBOX_RUN_JSON_BYTES {
            // Each Value needs at least one JSON byte. This is a cheap bound;
            // the exact byte-counting sink still checks keys and escaped text.
            return Err(GuestMailboxDataError::TooLarge {
                maximum: MAX_MAILBOX_RUN_JSON_BYTES,
            });
        }
        let children = match value {
            serde_json::Value::Array(values) => Some(Children::Array(values.iter())),
            serde_json::Value::Object(values) => Some(Children::Object(values.values())),
            _ => None,
        };
        if let Some(children) = children {
            if stack.len() == 8 {
                return Err(GuestMailboxDataError::InvalidData);
            }
            stack.push(children);
        }
        next = loop {
            match stack.last_mut() {
                Some(children) => {
                    if let Some(value) = children.next() {
                        break Some(value);
                    }
                    stack.pop();
                }
                None => break None,
            }
        };
    }
    Ok(())
}

struct Allowance(usize);
impl Write for Allowance {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "mailbox run byte allowance exhausted",
            )
        })?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl TryFrom<&RunRequest> for GuestMailboxRun {
    type Error = GuestMailboxDataError;

    fn try_from(request: &RunRequest) -> Result<Self, Self::Error> {
        if request.budget_hint.is_some() {
            return Err(GuestMailboxDataError::InvalidData);
        }
        let deadline = request
            .deadline
            .ok_or(GuestMailboxDataError::InvalidDeadline)?;
        check_value_structure(&request.payload)?;
        serde_json::to_writer(Allowance(MAX_MAILBOX_RUN_JSON_BYTES), &request.payload).map_err(
            |_| GuestMailboxDataError::TooLarge {
                maximum: MAX_MAILBOX_RUN_JSON_BYTES,
            },
        )?;
        let envelope: Envelope = serde_json::from_value(request.payload.clone())
            .map_err(|_| GuestMailboxDataError::InvalidData)?;
        if envelope.version != 1 {
            return Err(GuestMailboxDataError::InvalidData);
        }
        Self::from_command(&envelope.command, deadline.into())
    }
}

/// Complete observed output DATA, not evidence of actual original completion.
/// Invalid text is named without retaining it, trimming or inventing an answer.
#[derive(Clone, PartialEq, Eq)]
pub enum GuestMailboxAnswer {
    Answer(MailboxBody),
    Nonpublishable(MailboxNonpublishableReason),
}
impl std::fmt::Debug for GuestMailboxAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Answer(_) => f.write_str("GuestMailboxAnswer { bounded exact answer DATA }"),
            Self::Nonpublishable(reason) => f.debug_tuple("Nonpublishable").field(reason).finish(),
        }
    }
}
impl GuestMailboxAnswer {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        use MailboxNonpublishableReason::*;
        if bytes.is_empty() {
            return Self::Nonpublishable(Empty);
        }
        if bytes.len() > MAX_MAILBOX_BODY_BYTES {
            return Self::Nonpublishable(TooLarge);
        }
        let Ok(text) = std::str::from_utf8(bytes) else {
            return Self::Nonpublishable(InvalidUtf8);
        };
        if text.contains('\0') {
            return Self::Nonpublishable(ContainsNul);
        }
        Self::Answer(MailboxBody::new(text).expect("complete bounded nonempty UTF-8 without NUL"))
    }

    pub fn into_outcome(self) -> MailboxOutcome {
        match self {
            Self::Answer(body) => MailboxOutcome::Answer { body },
            Self::Nonpublishable(reason) => MailboxOutcome::Nonpublishable { reason },
        }
    }
}

#[cfg(test)]
mod tests;
