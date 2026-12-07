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
        let Some(bytes) = feed.read_for_poll()? else {
            continue;
        };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state_store::after_next_snapshot_open, StoredPrincipal};
    use reasonbraid_core::{AgentRoleId, TenantId};
    use std::fs;
    use std::os::unix::fs::MetadataExt;
    use std::path::PathBuf;
    use std::rc::Rc;

    struct Fixture {
        cfg: Config,
        state: StateFile,
        managed: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let cfg = Config {
                server_base: "http://127.0.0.1:4310".into(),
                state_dir: crate::state_store::mailbox_workspace_root()
                    .unwrap()
                    .join("target/cli-state-controls")
                    .join(format!("follower-{}", Uuid::now_v7())),
            };
            fs::create_dir_all(&cfg.state_dir).unwrap();
            let mut state = StateFile::default();
            state.principals.insert(
                "fixture".into(),
                StoredPrincipal {
                    kind: "role".into(),
                    id: AgentRoleId::new().to_string(),
                    tenant: TenantId::new().to_string(),
                    server: Some(cfg.server_base.clone()),
                },
            );
            let (api, role) = role_mailbox(&cfg, &state, Some("fixture"), false).unwrap();
            let managed = listener_path(&cfg, &api, &role).join("managed");
            Self {
                cfg,
                state,
                managed,
            }
        }

        async fn follow(&self, output: &mut Vec<u8>) -> Result<(), CliError> {
            run_listener_follow(
                &self.cfg,
                &self.state,
                Some("fixture"),
                false,
                ActivityVerbosity::Normal,
                ListenerFollowOutput::Events,
                output,
            )
            .await
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.cfg.state_dir).unwrap();
        }
    }

    #[tokio::test]
    async fn managed_activity_follower_survives_snapshot_replacement() {
        let fixture = Fixture::new();
        let _registration = MailboxRecord::open(&fixture.managed).unwrap();
        let activity = fixture.managed.join("activity");
        let mut writer = ActivityWriter::open(&activity).unwrap();
        writer
            .record(ListenerActivity::Inbox {
                ready: true,
                waiting: 0,
                has_more: false,
            })
            .unwrap();
        let writer = Rc::new(std::cell::RefCell::new(writer));
        let publisher = Rc::clone(&writer);
        after_next_snapshot_open(move |_| {
            after_next_snapshot_open(move |old| {
                let before = old.metadata().unwrap();
                assert_eq!(before.nlink(), 1);
                publisher
                    .borrow_mut()
                    .record(ListenerActivity::Inbox {
                        ready: false,
                        waiting: 1,
                        has_more: false,
                    })
                    .unwrap();
                let current = fs::metadata(activity.join("state.json")).unwrap();
                assert_eq!(old.metadata().unwrap().nlink(), 0);
                assert_eq!(current.nlink(), 1);
                assert_ne!(before.ino(), current.ino());
            });
        });

        let mut output = Vec::new();
        let result =
            tokio::time::timeout(Duration::from_secs(15), fixture.follow(&mut output)).await;
        assert!(result.is_err(), "follower exited: {result:?}");
        let events: Vec<serde_json::Value> = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(
            events,
            [
                json!({"event": "ready", "activity": {"severity": "info", "text": "ReasonBraid mailbox connected. 0 waiting."}}),
                json!({"event": "mailbox_changed", "activity": {"severity": "info", "text": "ReasonBraid mailbox updated. 1 waiting."}}),
            ]
        );
    }

    #[tokio::test]
    async fn managed_activity_follower_refuses_hardlinked_snapshot() {
        let fixture = Fixture::new();
        let _registration = MailboxRecord::open(&fixture.managed).unwrap();
        let activity = fixture.managed.join("activity");
        let _writer = ActivityWriter::open(&activity).unwrap();
        let snapshot = activity.join("state.json");
        fs::hard_link(&snapshot, activity.join("alias")).unwrap();
        assert_eq!(fs::metadata(snapshot).unwrap().nlink(), 2);
        assert!(MailboxRecord::is_owned(&fixture.managed).unwrap());
        assert!(MailboxRecord::is_owned(&activity).unwrap());

        let observed_links = Rc::new(std::cell::Cell::new(None));
        let witness = Rc::clone(&observed_links);
        after_next_snapshot_open(move |file| witness.set(Some(file.metadata().unwrap().nlink())));

        let mut output = Vec::new();
        let result = tokio::time::timeout(Duration::from_secs(15), fixture.follow(&mut output))
            .await
            .expect("follower did not exit on the hardlinked snapshot");
        assert_eq!(observed_links.get(), Some(2));
        let error = result.unwrap_err();
        assert!(error.to_string().contains("single-link regular files"));
        assert!(output.is_empty());
    }
}
