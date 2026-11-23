//! Original task/control custody and bounded startup data, no execution grant.
use std::io;

use super::{guest_pair, GuestTurnControl};
use crate::{
    ActiveGuestContextTask, ActiveGuestTask, GuestTaskRun, HostBudgetError,
    HOST_CONTROL_FRAME_BYTES,
};

const CHUNK_BYTES: usize = 1500;

/// Socket creation refused without consuming the original active task/root.
#[derive(Debug)]
pub struct GuestTaskControlCreateError {
    error: io::Error,
    task: Box<ActiveGuestTask>,
}
impl GuestTaskControlCreateError {
    pub fn into_parts(self) -> (io::Error, ActiveGuestTask) {
        (self.error, *self.task)
    }
}
impl std::fmt::Display for GuestTaskControlCreateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "original task control creation refused: {}", self.error)
    }
}
impl std::error::Error for GuestTaskControlCreateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl ActiveGuestTask {
    /// Move the actual active task/root into an anonymous control pair. Opens
    /// no task file/runtime profile and starts no worker, VM or provider.
    /// Worker preparation requires this owner's distinct fixed task source.
    pub fn prepare_guest_control(self) -> Result<GuestTurnControl, GuestTaskControlCreateError> {
        if let Err(error) = self.check_context_io() {
            return Err(GuestTaskControlCreateError {
                error,
                task: Box::new(self),
            });
        }
        match guest_pair() {
            Ok((controller, worker)) => {
                let (active, origin) = self.into_guest_parts();
                Ok(GuestTurnControl {
                    active,
                    task_origin: Some(origin),
                    controller: Some(super::ControlChannel::legacy(controller)),
                    worker: Some(worker),
                })
            }
            Err(error) => Err(GuestTaskControlCreateError {
                error,
                task: Box::new(self),
            }),
        }
    }
}

impl ActiveGuestContextTask {
    /// Move this actual turn, frozen input and private context evidence into
    /// the fixed control path. No request DATA can construct this origin.
    pub fn prepare_guest_control(self) -> Result<GuestTurnControl, GuestTaskControlCreateError> {
        super::super::task_start::TaskOrigin::from_context(self).prepare_guest_control()
    }
}

impl GuestTurnControl {
    pub(super) fn check_context(&self) -> io::Result<()> {
        self.task_origin
            .as_ref()
            .map_or(Ok(()), |origin| origin.check_context_io())
    }
    pub(super) fn context_cutoff(&self) -> Option<tokio::time::Instant> {
        self.task_origin
            .as_ref()
            .and_then(|origin| origin.context_cutoff())
    }
    pub(super) async fn guard_context_wait(
        &self,
        wait: impl std::future::Future<Output = io::Result<()>>,
    ) -> io::Result<()> {
        if let Some(origin) = &self.task_origin {
            origin.guard_context_wait(wait).await
        } else {
            wait.await
        }
    }
    pub(super) async fn guard_context_budget_wait<T>(
        &self,
        wait: impl std::future::Future<Output = Result<T, HostBudgetError>>,
    ) -> Result<T, HostBudgetError> {
        if let Some(origin) = &self.task_origin {
            origin.guard_context_budget_wait(wait).await
        } else {
            wait.await
        }
    }
    /// Immutable original task data, not a fresh admission or execution permit.
    pub fn task_run(&self) -> Option<&GuestTaskRun> {
        self.task_origin.as_ref().map(|origin| origin.run())
    }

    /// Inspect the exact original task under fresh active admission. Canceling
    /// this borrowed observation leaves all original root/control custody held.
    pub async fn check_original_task(&self) -> Result<(), HostBudgetError> {
        self.task_origin
            .as_ref()
            .ok_or(HostBudgetError::Refused("original guest task required"))?
            .check(&self.active)
            .await
    }

    /// Data only for the fixed task startup phase. Every ordered record
    /// stays within the existing control ceiling; this writes no channel and
    /// claims no delivery, task-worker selection, fresh grant or once-only send.
    pub fn task_input_frames(&self) -> io::Result<Vec<Vec<u8>>> {
        let task = self.task_run().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "original guest task required")
        })?;
        input_frames(&self.scope().scope_id, task.encoded_payload())
    }

    /// Return the same actual task and root; remaining control endpoints close.
    /// Generic control cannot fabricate task origin. No settlement follows.
    pub fn into_task(self) -> Result<ActiveGuestTask, Box<Self>> {
        if self.task_origin.is_none() {
            return Err(Box::new(self));
        }
        let Self {
            active,
            task_origin,
            ..
        } = self;
        Ok(ActiveGuestTask::from_guest_parts(
            active,
            task_origin.expect("original task origin retained"),
        ))
    }
}

fn input_frames(scope: &str, data: &[u8]) -> io::Result<Vec<Vec<u8>>> {
    if data.is_empty() || data.len() > crate::MAX_TASK_PAYLOAD_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "bounded task data required",
        ));
    }
    let mut frames = Vec::with_capacity(data.len().div_ceil(CHUNK_BYTES));
    for (index, chunk) in data.chunks(CHUNK_BYTES).enumerate() {
        let mut data_hex = String::with_capacity(chunk.len() * 2);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for byte in chunk {
            data_hex.push(HEX[(byte >> 4) as usize] as char);
            data_hex.push(HEX[(byte & 15) as usize] as char);
        }
        let payload = serde_json::to_vec(&serde_json::json!({
            "protocol":4, "kind":"guest_task_input", "scope_id":scope,
            "sequence":index+1, "offset":index*CHUNK_BYTES,
            "total_bytes":data.len(), "data_hex":data_hex,
        }))
        .map_err(io::Error::other)?;
        if payload.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "bounded task record required",
            ));
        }
        let mut frame = Vec::with_capacity(4 + payload.len());
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&payload);
        frames.push(frame);
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_task_extent_stays_inside_original_control_ceiling() {
        let data: Vec<u8> = (0..=255)
            .cycle()
            .take(crate::MAX_TASK_PAYLOAD_BYTES)
            .collect();
        let scope = "s".repeat(256);
        let frames = input_frames(&scope, &data).unwrap();
        assert_eq!(frames.len(), 22);
        let mut recovered = Vec::new();
        for (index, frame) in frames.iter().enumerate() {
            let length = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
            assert!(length <= HOST_CONTROL_FRAME_BYTES);
            assert_eq!(length, frame.len() - 4);
            let row: serde_json::Value = serde_json::from_slice(&frame[4..]).unwrap();
            assert_eq!(row["protocol"], 4);
            assert_eq!(row["kind"], "guest_task_input");
            assert_eq!(row["scope_id"], scope);
            assert_eq!(row["sequence"], index + 1);
            assert_eq!(row["offset"], recovered.len());
            assert_eq!(row["total_bytes"], data.len());
            let text = row["data_hex"].as_str().unwrap();
            for offset in (0..text.len()).step_by(2) {
                recovered.push(u8::from_str_radix(&text[offset..offset + 2], 16).unwrap());
            }
        }
        assert_eq!(recovered, data);
        assert!(input_frames(&scope, &[]).is_err());
        assert!(input_frames(&scope, &vec![0; crate::MAX_TASK_PAYLOAD_BYTES + 1]).is_err());
    }
}
