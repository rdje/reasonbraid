//! A bounded, local display feed for a managed mailbox listener.

use super::{listener_path, role_mailbox, ActivityVerbosity, ListenerActivity, MailboxActivity};
use crate::{state_store::MailboxRecord, CliError, Config, StateFile};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::time::Duration;
use uuid::Uuid;

const HISTORY_LIMIT: usize = 32;

#[derive(Clone, Copy)]
pub enum ListenerFollowOutput {
    Text,
    Json,
    Events,
}

#[derive(Serialize, Deserialize)]
struct ActivityHistory {
    generation: String,
    first: u64,
    events: VecDeque<ListenerActivity>,
}

pub(super) struct ActivityWriter {
    record: MailboxRecord,
    history: ActivityHistory,
}

impl ActivityWriter {
    pub(super) fn open(path: &Path) -> Result<Self, CliError> {
        let record = MailboxRecord::open_with_observers(path)?;
        let history = ActivityHistory {
            generation: Uuid::now_v7().to_string(),
            first: 0,
            events: VecDeque::with_capacity(HISTORY_LIMIT),
        };
        record.publish(json!(history).to_string().as_bytes())?;
        Ok(Self { record, history })
    }

    pub(super) fn record(&mut self, event: ListenerActivity) -> Result<(), CliError> {
        if self.history.events.len() == HISTORY_LIMIT {
            self.history.events.pop_front();
            self.history.first += 1;
        }
        self.history.events.push_back(event);
        self.record
            .publish(json!(self.history).to_string().as_bytes())
    }
}

/// Display one managed worker's activity by reading local state only.
pub async fn run_listener_follow(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    activity: ActivityVerbosity,
    format: ListenerFollowOutput,
    output: &mut impl io::Write,
) -> Result<(), CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role).join("managed");
    let missing = || CliError::usage("Start a managed listener for this saved role first.".into());
    let registration = MailboxRecord::reader(&path)?.ok_or_else(missing)?;
    let feed = MailboxRecord::reader(&path.join("activity"))?.ok_or_else(missing)?;
    let mut cursor: Option<(String, u64)> = None;
    let mut available = false;
    let mut poll = tokio::time::interval(Duration::from_millis(250));

    loop {
        poll.tick().await;
        if !registration.is_owned()? || !feed.is_owned()? {
            if available {
                write_activity(output, format, "unavailable", None)?;
                available = false;
            }
            continue;
        }
        let Some(bytes) = feed.read()? else { continue };
        if !registration.is_owned()? {
            continue;
        }
        available = true;
        let invalid = || CliError::state("Invalid managed listener activity feed.".into());
        let history: ActivityHistory = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        let next = history
            .first
            .checked_add(history.events.len() as u64)
            .ok_or_else(invalid)?;
        let position = match &cursor {
            Some((generation, position)) if *generation == history.generation => *position,
            Some(_) => 0,
            None => next.saturating_sub(1),
        };
        if history.events.len() > HISTORY_LIMIT || position > next {
            return Err(invalid());
        }
        if cursor.is_some() && position < history.first {
            write_activity(
                output,
                format,
                "gap",
                Some(MailboxActivity {
                    severity: "warning",
                    text: "ReasonBraid mailbox activity was missed. Showing recent notices.".into(),
                }),
            )?;
        }
        let offset = position.saturating_sub(history.first) as usize;
        for event in history.events.into_iter().skip(offset) {
            write_activity(
                output,
                format,
                event.event_name(),
                event.presentation(activity),
            )?;
        }
        cursor = Some((history.generation, next));
    }
}

fn write_activity(
    output: &mut impl io::Write,
    format: ListenerFollowOutput,
    event: &str,
    activity: Option<MailboxActivity>,
) -> Result<(), CliError> {
    let result = match (format, activity) {
        (ListenerFollowOutput::Events, Some(notice)) => {
            writeln!(output, "{}", json!({"event": event, "activity": notice}))
        }
        (ListenerFollowOutput::Events, None) => writeln!(output, "{}", json!({"event": event})),
        (ListenerFollowOutput::Json, Some(notice)) => {
            writeln!(output, "{}", json!({"activity": notice}))
        }
        (ListenerFollowOutput::Text, Some(notice)) => writeln!(output, "{}", notice.text),
        (_, None) => return Ok(()),
    };
    result
        .and_then(|_| output.flush())
        .map_err(|error| CliError::state(format!("Could not write mailbox notices: {error}")))
}
