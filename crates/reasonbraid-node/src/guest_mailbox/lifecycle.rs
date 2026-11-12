//! Bounded lifecycle snapshot DATA. No original owner, native join or usage proof.
use super::input::context;
use serde::{Deserialize, Deserializer, Serialize};
use std::io;

pub const MAILBOX_LIFECYCLE_MAX_FRAME_BYTES: usize = 1024;
pub const MAILBOX_LIFECYCLE_MAX_STREAM_BYTES: usize = MAILBOX_LIFECYCLE_MAX_FRAME_BYTES + 4;

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "bounded mailbox lifecycle data refused",
    )
}

/// Historical local thread observations, never an original known-unused proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", try_from = "String")]
pub enum MailboxVmThreadData {
    NotCreated,
    NotAttempted,
    Joined,
}
impl TryFrom<String> for MailboxVmThreadData {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "not_created" => Ok(Self::NotCreated),
            "not_attempted" => Ok(Self::NotAttempted),
            "joined" => Ok(Self::Joined),
            _ => Err("closed VM thread observation required"),
        }
    }
}

/// The monitor's closed observation vocabulary; no outer/provider outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", try_from = "String")]
pub enum MailboxVmOutcomeData {
    Completed,
    ChildFailed,
    Cancelled,
    Deadline,
    CpuGuard,
    FootprintGuard,
    OutputLimit,
    OutputIoUnknown,
    ObservationUnknown,
    Interrupted,
    CleanupUnknown,
    InputOrOutputIdentityUnknown,
}
impl TryFrom<String> for MailboxVmOutcomeData {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "completed" => Ok(Self::Completed),
            "child_failed" => Ok(Self::ChildFailed),
            "cancelled" => Ok(Self::Cancelled),
            "deadline" => Ok(Self::Deadline),
            "cpu_guard" => Ok(Self::CpuGuard),
            "footprint_guard" => Ok(Self::FootprintGuard),
            "output_limit" => Ok(Self::OutputLimit),
            "output_io_unknown" => Ok(Self::OutputIoUnknown),
            "observation_unknown" => Ok(Self::ObservationUnknown),
            "interrupted" => Ok(Self::Interrupted),
            "cleanup_unknown" => Ok(Self::CleanupUnknown),
            "input_or_output_identity_unknown" => Ok(Self::InputOrOutputIdentityUnknown),
            _ => Err("closed VM outcome observation required"),
        }
    }
}

/// Body-free bounded capture observations. These fields authenticate no capture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailboxVmCaptureData {
    pub child_exit: i32,
    pub outcome: MailboxVmOutcomeData,
    pub direct_child_reaped: bool,
    pub group_signals_confirmed: bool,
    pub output_complete: bool,
    pub final_cpu_observed: bool,
    pub input_and_boot_reverified: bool,
}

/// Historical as-of DATA, including a full prior answer with later failure/stop.
/// Copying/encoding this value creates no current grant or accounting evidence.
#[derive(Clone, PartialEq, Eq)]
pub struct GuestMailboxLifecycleData {
    pub scope_id: String,
    pub source_sequence: Option<u64>,
    pub vm_thread: MailboxVmThreadData,
    pub call_flow_completed: bool,
    pub answer_published: bool,
    pub failure_observed: bool,
    pub work_stopped: bool,
    pub capture: Option<MailboxVmCaptureData>,
}
impl std::fmt::Debug for GuestMailboxLifecycleData {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .write_str("GuestMailboxLifecycleData { historical snapshot; no completion proof }")
    }
}

// Missing nullable fields are not explicit null. String-backed enum decoders
// also refuse externally tagged object representations of unit variants.
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    protocol: u8,
    kind: String,
    scope_id: String,
    #[serde(deserialize_with = "nullable")]
    source_sequence: Option<u64>,
    vm_thread: MailboxVmThreadData,
    call_flow_completed: bool,
    answer_published: bool,
    failure_observed: bool,
    work_stopped: bool,
    #[serde(deserialize_with = "nullable")]
    capture: Option<MailboxVmCaptureData>,
}

impl GuestMailboxLifecycleData {
    fn check(&self) -> io::Result<()> {
        if !context(&self.scope_id)
            || self
                .source_sequence
                .is_some_and(|value| !(1..=8).contains(&value))
            || self.capture.as_ref().is_some_and(|capture| {
                self.vm_thread != MailboxVmThreadData::Joined || !capture.direct_child_reaped
            })
            || (self.call_flow_completed
                && (self.source_sequence.is_none()
                    || self.vm_thread != MailboxVmThreadData::Joined
                    || self.capture.is_none()))
            || (self.answer_published
                && (!self.call_flow_completed
                    || !self.capture.as_ref().is_some_and(|capture| {
                        capture.child_exit == 0
                            && capture.outcome == MailboxVmOutcomeData::Completed
                            && capture.direct_child_reaped
                            && capture.group_signals_confirmed
                            && capture.output_complete
                            && capture.final_cpu_observed
                            && capture.input_and_boot_reverified
                    })))
        {
            return Err(refused());
        }
        Ok(())
    }

    /// Encode caller DATA only. No I/O, observations, current owner or new cut.
    pub fn frame(&self) -> io::Result<Vec<u8>> {
        self.check()?;
        let record = Record {
            protocol: 5,
            kind: "guest_mailbox_lifecycle".to_owned(),
            scope_id: self.scope_id.clone(),
            source_sequence: self.source_sequence,
            vm_thread: self.vm_thread,
            call_flow_completed: self.call_flow_completed,
            answer_published: self.answer_published,
            failure_observed: self.failure_observed,
            work_stopped: self.work_stopped,
            capture: self.capture.clone(),
        };
        let payload = serde_json::to_vec(&record).map_err(|_| refused())?;
        if payload.is_empty() || payload.len() > MAILBOX_LIFECYCLE_MAX_FRAME_BYTES {
            return Err(refused());
        }
        let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
        frame.extend_from_slice(&payload);
        Ok(frame)
    }
}

/// Decode exactly one complete bounded frame DATA and correlate its scope label.
/// Actual transport/custody/joins and conservative accounting remain independent.
pub fn decode_mailbox_lifecycle_frame(
    scope: &str,
    stream: &[u8],
) -> io::Result<GuestMailboxLifecycleData> {
    if !context(scope) || !(5..=MAILBOX_LIFECYCLE_MAX_STREAM_BYTES).contains(&stream.len()) {
        return Err(refused());
    }
    let length = u32::from_be_bytes(stream[..4].try_into().map_err(|_| refused())?) as usize;
    if !(1..=MAILBOX_LIFECYCLE_MAX_FRAME_BYTES).contains(&length) || stream.len() != length + 4 {
        return Err(refused());
    }
    let record: Record = serde_json::from_slice(&stream[4..]).map_err(|_| refused())?;
    if record.protocol != 5 || record.kind != "guest_mailbox_lifecycle" || record.scope_id != scope
    {
        return Err(refused());
    }
    let data = GuestMailboxLifecycleData {
        scope_id: record.scope_id,
        source_sequence: record.source_sequence,
        vm_thread: record.vm_thread,
        call_flow_completed: record.call_flow_completed,
        answer_published: record.answer_published,
        failure_observed: record.failure_observed,
        work_stopped: record.work_stopped,
        capture: record.capture,
    };
    data.check()?;
    Ok(data)
}

#[cfg(test)]
mod tests;
