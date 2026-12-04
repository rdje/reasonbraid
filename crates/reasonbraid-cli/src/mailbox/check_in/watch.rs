//! Watch one explicit revision and durably fence its single submission attempt.

use super::{read, save, stale_revision, Reminder};
use crate::{
    mailbox::session::{require_idle, Pairing},
    state_store::MailboxRecord,
    CliError,
};
use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use std::{io, path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};

const MAX_SLEEP_MS: i64 = 30_000;
const MAX_DIAGNOSTIC_BYTES: u64 = 4096;
const MAX_SUBMIT_TIME: Duration = Duration::from_secs(8);
const NOTICE: &str = "ReasonBraid check-in. If you are awaiting a host work window, check for current confirmation and continue work within your existing approvals.";

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Dispatch {
    Started,
    Submitted,
    Unconfirmed,
    WindowClosed,
}

impl Dispatch {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Started | Self::Unconfirmed => "unconfirmed",
            Self::Submitted => "submitted",
            Self::WindowClosed => "window_closed",
        }
    }
}

fn checked_record(
    snapshot: Option<Vec<u8>>,
    revision: &str,
    fingerprint: &str,
) -> Result<Reminder, CliError> {
    let record = read(snapshot)?.ok_or_else(stale_revision)?;
    if record.revision != revision {
        return Err(stale_revision());
    }
    if record.deadline.pairing != fingerprint {
        return Err(CliError::usage(
            "Supply the same authorized pairing used to arm this check-in.".into(),
        ));
    }
    Ok(record)
}

fn pending(record: &Reminder) -> bool {
    !record.cancelled && record.dispatch.is_none()
}

pub(super) fn eligible(record: &Reminder) -> bool {
    let now = UtcTimestamp::now().unix_millis();
    pending(record) && record.deadline.at <= now && now < record.deadline.expires_at
}

pub(super) async fn wait(
    path: &Path,
    revision: &str,
    fingerprint: &str,
) -> Result<Reminder, CliError> {
    loop {
        let record = checked_record(MailboxRecord::read(path)?, revision, fingerprint)?;
        let remaining = record
            .deadline
            .at
            .saturating_sub(UtcTimestamp::now().unix_millis());
        if !pending(&record) || remaining <= 0 {
            return Ok(record);
        }
        tokio::time::sleep(Duration::from_millis(remaining.min(MAX_SLEEP_MS) as u64)).await;
    }
}

pub(super) async fn dispatch(
    path: &Path,
    revision: &str,
    fingerprint: &str,
    pairing: &Pairing,
) -> Result<Reminder, CliError> {
    let writer = MailboxRecord::open(path)?;
    let mut record = checked_record(writer.load()?, revision, fingerprint)?;
    if !eligible(&record) {
        return Ok(record);
    }
    require_idle(pairing).await?;
    if !eligible(&record) {
        return Ok(record);
    }

    // Codex queue has no idempotency key. A restart may recover a submitted
    // receipt or an uncertain attempt, and neither permits a second dispatch.
    record.dispatch = Some(Dispatch::Started);
    save(&writer, &record)?;
    let now = UtcTimestamp::now().unix_millis();
    record.dispatch = Some(
        if record.deadline.at <= now && now < record.deadline.expires_at {
            let remaining = record.deadline.expires_at.saturating_sub(now) as u64;
            let budget = MAX_SUBMIT_TIME.min(Duration::from_millis(remaining));
            match tokio::time::timeout(budget, submit(pairing)).await {
                Ok(Ok(true)) => Dispatch::Submitted,
                _ => Dispatch::Unconfirmed,
            }
        } else {
            Dispatch::WindowClosed
        },
    );
    save(&writer, &record)?;
    Ok(record)
}

async fn submit(pairing: &Pairing) -> io::Result<bool> {
    let endpoint = format!("unix://{}", pairing.socket.display());
    let mut child = Command::new("codex")
        .args([
            "queue",
            "--thread",
            &pairing.thread_id,
            "--remote",
            &endpoint,
            "--resume",
            "--message",
            NOTICE,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stderr = child.stderr.take().expect("piped Codex diagnostic");
    let mut bounded = stderr.take(MAX_DIAGNOSTIC_BYTES + 1);
    let mut diagnostic = Vec::new();
    let (status, size) = tokio::try_join!(child.wait(), bounded.read_to_end(&mut diagnostic))?;
    // The queue can exit successfully with a resume warning. Do not treat
    // an ambiguous diagnostic as confirmation or expose output from Codex.
    Ok(status.success()
        && size as u64 <= MAX_DIAGNOSTIC_BYTES
        && diagnostic.iter().all(u8::is_ascii_whitespace))
}
