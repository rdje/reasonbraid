//! Receive typed terminal events through a private socket inherited by the DSH owner.

use crate::{state_store::MailboxRecord, CliError};
use reasonbraid_core::UtcTimestamp;
use rustix::io::{fcntl_getfd, fcntl_setfd, FdFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{future, io, os::fd::AsRawFd, os::unix::net, path::Path};
use tokio::{net::UnixDatagram, process::Command};

pub(super) const FRAME_BYTES: usize = 1024;
const RECORD: &str = "dsh-native-interruption";
const EVENTS_FD: &str = "REASONBRAID_DSH_ACP_EVENTS_FD";

pub(super) fn channel(command: &mut Command) -> io::Result<UnixDatagram> {
    let (parent, child) = net::UnixDatagram::pair()?;
    parent.set_nonblocking(true)?;
    child.set_nonblocking(true)?;
    let receiver = UnixDatagram::from_std(parent)?;
    let child_flags = fcntl_getfd(&child)? & !FdFlags::CLOEXEC;
    command.env(EVENTS_FD, child.as_raw_fd().to_string());
    // Only the child inherits the reporting socket. The callback uses one
    // async-signal-safe operation on a descriptor opened before the fork.
    unsafe {
        command.pre_exec(move || {
            fcntl_setfd(&child, child_flags)?;
            Ok(())
        });
    }
    Ok(receiver)
}

pub(super) async fn receive(
    receiver: Option<&UnixDatagram>,
    frame: &mut [u8],
) -> io::Result<usize> {
    match receiver {
        Some(socket) => socket.recv(frame).await,
        None => future::pending().await,
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    ContentRefused,
    InvalidRequest,
    Aborted,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Event {
    session: String,
    turn: u64,
    outcome: Outcome,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Retained {
    event: Event,
    observed_at: UtcTimestamp,
}

fn decode(bytes: &[u8]) -> Result<Retained, CliError> {
    serde_json::from_slice(bytes)
        .map_err(|_| CliError::state("Invalid retained DSH native interruption.".into()))
}

pub(super) fn retain(path: &Path, session: &str, frame: &[u8]) -> Result<(), CliError> {
    if frame.len() >= FRAME_BYTES {
        return Ok(());
    }
    let Ok(event) = serde_json::from_slice::<Event>(frame) else {
        return Ok(());
    };
    if event.session != session || event.turn == 0 {
        return Ok(());
    }
    let record = MailboxRecord::open_with_observers(&path.join(RECORD))?;
    if let Some(bytes) = record.load()? {
        let previous = decode(&bytes)?;
        if previous.event.session == session && previous.event.turn >= event.turn {
            return Ok(());
        }
    }
    let report = Retained {
        event,
        observed_at: UtcTimestamp::now(),
    };
    let bytes = serde_json::to_vec(&report)
        .map_err(|_| CliError::state("Could not encode the native DSH interruption.".into()))?;
    record.publish(&bytes)
}

pub(in crate::mailbox) fn status(path: &Path, session: &str) -> Option<Value> {
    match MailboxRecord::read_current(&path.join(RECORD)) {
        Ok(Some(bytes)) => match decode(&bytes) {
            Ok(saved) if saved.event.session == session => {
                let mut status = json!({
                    "turn": saved.event.turn, "observed_at": saved.observed_at, "source": "turn/end",
                });
                let code = match saved.event.outcome {
                    Outcome::ContentRefused => Some("CONTENT_REFUSED"),
                    Outcome::InvalidRequest => Some("INVALID_REQUEST"),
                    Outcome::Aborted => None,
                };
                if let Some(code) = code {
                    status["outcome"] = json!("error");
                    status["code"] = json!(code);
                } else {
                    status["outcome"] = json!("aborted");
                }
                Some(status)
            }
            Ok(_) => None,
            Err(_) => Some(json!({"state":"unavailable"})),
        },
        Ok(None) => None,
        Err(_) => Some(json!({"state":"unavailable"})),
    }
}
