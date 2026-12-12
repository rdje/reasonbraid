//! Observe acknowledged lifecycle and prompt responses on the owned DSH ACP connection.

use super::{
    run_listener_start_when, stop_after_native_exit, ListenerNativeSession, ListenerSessionExit,
    ListenerStartCondition,
};
use crate::{state_store::MailboxRecord, CliError, Config, StateFile};
use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{ChildStdin, Command},
    sync::mpsc,
};

pub(super) mod native_events;

const LAST_INTERRUPTION: &str = "dsh-acp-interruption";

#[derive(Debug, PartialEq, Eq)]
enum Observation {
    Resume,
    Close,
    PromptInterrupted(InterruptionKind),
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum InterruptionKind {
    Refusal,
    InternalError,
    Cancelled,
}

impl InterruptionKind {
    fn from_response(frame: &Value) -> Option<Self> {
        match (frame.get("result"), frame.get("error")) {
            (Some(result), None) => match result["stopReason"].as_str() {
                Some("refusal") => Some(Self::Refusal),
                Some("cancelled") => Some(Self::Cancelled),
                _ => None,
            },
            (None, Some(error)) if error["code"].as_i64() == Some(-32603) => {
                Some(Self::InternalError)
            }
            _ => None,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Interruption {
    session: String,
    outcome: InterruptionKind,
    observed_at: UtcTimestamp,
}

pub(super) fn interruption_status(path: &Path, session: &str) -> Option<Value> {
    match MailboxRecord::read_current(&path.join(LAST_INTERRUPTION)) {
        Ok(Some(bytes)) => match serde_json::from_slice::<Interruption>(&bytes) {
            Ok(saved) if saved.session == session => Some(json!({
                "outcome": saved.outcome, "observed_at": saved.observed_at, "source": "session/prompt",
            })),
            Ok(_) => None,
            Err(_) => Some(json!({"state":"unavailable"})),
        },
        Ok(None) => None,
        Err(_) => Some(json!({"state":"unavailable"})),
    }
}

struct PromptRequest {
    id: String,
    ambiguous: bool,
}

#[derive(Default)]
struct Lifecycle {
    attached: bool,
    pending: HashMap<String, Option<Observation>>,
    prompt: Option<PromptRequest>,
}

impl Lifecycle {
    fn request(&mut self, line: &str, session: &str, cwd: &Path) {
        let Ok(frame) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let (Some(method), Some(id)) = (frame["method"].as_str(), request_id(&frame)) else {
            return;
        };
        if let Some(prompt) = self.prompt.as_mut().filter(|prompt| prompt.id == id) {
            prompt.ambiguous = true;
            return;
        }
        if let Some(pending) = self.pending.get_mut(&id) {
            *pending = None;
            return;
        }
        let params = &frame["params"];
        if params["sessionId"].as_str() != Some(session) {
            return;
        }
        if method == "session/prompt" {
            if self.attached && self.pending.is_empty() && self.prompt.is_none() {
                self.prompt = Some(PromptRequest {
                    id,
                    ambiguous: false,
                });
            }
            return;
        }
        let transition = match method {
            "session/resume"
                if params["cwd"]
                    .as_str()
                    .is_some_and(|path| Path::new(path) == cwd) =>
            {
                Observation::Resume
            }
            "session/close" => Observation::Close,
            _ => return,
        };
        if self.pending.is_empty() {
            self.pending.insert(id, Some(transition));
        } else {
            // Concurrent native lifecycle requests can settle out of order.
            self.attached = false;
            self.prompt = None;
            self.pending
                .values_mut()
                .for_each(|pending| *pending = None);
            self.pending.insert(id, None);
        }
    }

    fn response(&mut self, line: &str) -> Option<Observation> {
        let frame: Value = serde_json::from_str(line).ok()?;
        if frame.get("method").is_some() {
            return None;
        }
        let id = request_id(&frame)?;
        if let Some(prompt) = self.prompt.take_if(|prompt| prompt.id == id) {
            if prompt.ambiguous {
                return None;
            }
            return InterruptionKind::from_response(&frame).map(Observation::PromptInterrupted);
        }
        let transition = self.pending.remove(&id)??;
        if frame.get("result").is_none()
            || frame.get("error").is_some()
            || (transition == Observation::Close && !self.attached)
        {
            return None;
        }
        self.attached = matches!(transition, Observation::Resume);
        self.prompt = None;
        Some(transition)
    }
}

fn request_id(frame: &Value) -> Option<String> {
    if frame["jsonrpc"] != "2.0" {
        return None;
    }
    frame
        .get("id")
        .filter(|id| id.is_string() || id.is_number())
        .map(Value::to_string)
}

pub(super) struct Owner<'a> {
    pub cfg: &'a Config,
    pub state: &'a StateFile,
    pub role: &'a str,
    pub role_id: &'a str,
    pub explicit_server: bool,
    pub path: &'a Path,
    pub cwd: &'a Path,
    pub session: &'a str,
    pub native: ListenerNativeSession,
}

impl Owner<'_> {
    async fn apply(&self, observation: Observation) -> Result<(), CliError> {
        match observation {
            Observation::Resume => {
                if let Some(exit) =
                    ListenerSessionExit::for_native(&self.path.join("managed"), &self.native)?
                {
                    run_listener_start_when(
                        self.cfg,
                        self.state,
                        Some(self.role),
                        self.explicit_server,
                        ListenerStartCondition::AfterSessionExit(exit),
                    )
                    .await?;
                }
            }
            Observation::Close => {
                stop_after_native_exit(self.path, self.native.clone())?;
            }
            Observation::PromptInterrupted(outcome) => {
                let interruption = Interruption {
                    session: self.session.into(),
                    outcome,
                    observed_at: UtcTimestamp::now(),
                };
                let bytes = serde_json::to_vec(&interruption).map_err(|_| {
                    CliError::state("Could not encode the DSH ACP interruption.".into())
                })?;
                MailboxRecord::open_with_observers(&self.path.join(LAST_INTERRUPTION))?
                    .publish(&bytes)?;
            }
        }
        Ok(())
    }

    fn observe_native(&self, lifecycle: &Mutex<Lifecycle>, frame: &[u8]) {
        let attached = lifecycle.lock().expect("DSH ACP lifecycle lock").attached;
        if attached {
            if let Err(error) = native_events::retain(self.path, self.role_id, self.session, frame)
            {
                eprintln!("ReasonBraid could not retain the DSH native interruption: {error}");
            }
        }
    }

    pub(super) async fn relay(self, mut command: Command) -> Result<(), CliError> {
        let mut events = match native_events::channel(&mut command) {
            Ok(receiver) => Some(receiver),
            Err(error) => {
                eprintln!("ReasonBraid could not open the DSH native event channel: {error}");
                None
            }
        };
        let mut child = command.spawn().map_err(|error| {
            CliError::state(format!("Could not start the DSH ACP owner: {error}"))
        })?;
        drop(command);
        let input = child
            .stdin
            .take()
            .ok_or_else(|| CliError::state("DSH ACP input is unavailable.".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| CliError::state("DSH ACP output is unavailable.".into()))?;
        let mut outgoing = BufReader::new(stdout).lines();
        let lifecycle = Arc::new(Mutex::new(Lifecycle::default()));
        let mut writer = tokio::spawn(forward_input(
            client_input()?,
            input,
            lifecycle.clone(),
            self.session.into(),
            self.cwd.into(),
        ));
        let mut frame = [0; native_events::FRAME_BYTES];
        let relayed: Result<(), CliError> = async {
            let mut input_finished = false;
            loop {
                tokio::select! {
                    result = &mut writer, if !input_finished => {
                        input_finished = true;
                        result.map_err(|error| CliError::state(format!("DSH ACP input relay: {error}")))??;
                    }
                    event = native_events::receive(events.as_ref(), &mut frame) => {
                        match event {
                            Ok(size) => self.observe_native(&lifecycle, &frame[..size]),
                            Err(error) => {
                                events = None;
                                eprintln!("ReasonBraid lost the DSH native event channel: {error}");
                            }
                        }
                    }
                    line = outgoing.next_line() => {
                        if let Some(receiver) = &events {
                            // Native settlement can already be queued when the ACP reply arrives.
                            for _ in 0..8 {
                                let Ok(size) = receiver.try_recv(&mut frame) else { break; };
                                self.observe_native(&lifecycle, &frame[..size]);
                            }
                        }
                        let Some(line) = line.map_err(wire_error)? else { break; };
                        let observation = lifecycle.lock().expect("DSH ACP lifecycle lock").response(&line);
                        if let Some(observation) = observation {
                            if let Err(error) = self.apply(observation).await {
                                eprintln!("ReasonBraid could not update the DSH listener: {error}");
                            }
                        }
                        let mut stdout = io::stdout().lock();
                        writeln!(stdout, "{line}").and_then(|_| stdout.flush()).map_err(wire_error)?;
                    }
                }
            }
            Ok(())
        }.await;
        writer.abort();
        relayed?;
        let status = child.wait().await.map_err(wire_error)?;
        if !status.success() {
            return Err(CliError::state(format!("DSH ACP exited with {status}.")));
        }
        Ok(())
    }
}

async fn forward_input(
    mut incoming: mpsc::Receiver<io::Result<String>>,
    mut input: ChildStdin,
    lifecycle: Arc<Mutex<Lifecycle>>,
    session: String,
    cwd: PathBuf,
) -> Result<(), CliError> {
    while let Some(line) = incoming.recv().await {
        let mut line = line.map_err(wire_error)?;
        lifecycle
            .lock()
            .expect("DSH ACP lifecycle lock")
            .request(&line, &session, &cwd);
        line.push('\n');
        if let Err(error) = input.write_all(line.as_bytes()).await {
            if error.kind() == io::ErrorKind::BrokenPipe {
                break;
            }
            return Err(wire_error(error));
        }
    }
    Ok(())
}

fn client_input() -> Result<mpsc::Receiver<io::Result<String>>, CliError> {
    let (writer, reader) = mpsc::channel(1);
    // Dropping the receiver releases the reader after its current system read.
    // A native child exit must not wait for a controller to close its stdin.
    std::thread::Builder::new()
        .name("rb-dsh-acp-input".into())
        .spawn(move || {
            for line in io::stdin().lock().lines() {
                if writer.blocking_send(line).is_err() {
                    break;
                }
            }
        })
        .map_err(wire_error)?;
    Ok(reader)
}

fn wire_error(error: io::Error) -> CliError {
    CliError::state(format!("DSH ACP stream: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_exact_acknowledged_owner_lifecycle() {
        let mut lifecycle = Lifecycle::default();
        let cwd = Path::new("fixture-workspace");
        let session = "enrolled";
        let resume = r#"{"jsonrpc":"2.0","id":"resume","method":"session/resume","params":{"sessionId":"enrolled","cwd":"fixture-workspace"}}"#;
        let close = r#"{"jsonrpc":"2.0","id":2,"method":"session/close","params":{"sessionId":"enrolled"}}"#;
        lifecycle.request(resume, session, cwd);
        assert_eq!(
            lifecycle.response(r#"{"jsonrpc":"2.0","id":"resume","result":{}}"#),
            Some(Observation::Resume)
        );
        lifecycle.request(close, session, cwd);
        assert_eq!(
            lifecycle.response(r#"{"jsonrpc":"2.0","id":2,"error":{"code":1}}"#),
            None
        );
        let other =
            r#"{"jsonrpc":"2.0","id":3,"method":"session/close","params":{"sessionId":"other"}}"#;
        lifecycle.request(other, session, cwd);
        assert_eq!(
            lifecycle.response(r#"{"jsonrpc":"2.0","id":3,"result":{}}"#),
            None
        );
        lifecycle.request(close, session, cwd);
        assert_eq!(
            lifecycle.response(r#"{"jsonrpc":"2.0","id":2,"result":null}"#),
            Some(Observation::Close)
        );
        lifecycle.request(close, session, cwd);
        assert_eq!(
            lifecycle.response(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#),
            None
        );
    }

    #[test]
    fn simultaneous_native_lifecycle_operations_leave_the_listener_alone() {
        let mut lifecycle = Lifecycle::default();
        let cwd = Path::new("fixture-workspace");
        lifecycle.request(r#"{"jsonrpc":"2.0","id":1,"method":"session/resume","params":{"sessionId":"enrolled","cwd":"fixture-workspace"}}"#,
                          "enrolled", cwd);
        lifecycle.request(r#"{"jsonrpc":"2.0","id":2,"method":"session/close","params":{"sessionId":"enrolled"}}"#,
                          "enrolled", cwd);
        assert_eq!(
            lifecycle.response(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#),
            None
        );
        assert_eq!(
            lifecycle.response(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#),
            None
        );
    }

    #[test]
    fn reports_only_unambiguous_responses_for_the_attached_prompt() {
        let mut lifecycle = Lifecycle::default();
        let cwd = Path::new("fixture-workspace");
        let session = "enrolled";
        let prompt = |id, session| {
            json!({"jsonrpc":"2.0","id":id,"method":"session/prompt","params":{"sessionId":session}})
                .to_string()
        };
        let refused =
            |id| json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"refusal"}}).to_string();
        lifecycle.request(&prompt(1, session), session, cwd);
        assert_eq!(lifecycle.response(&refused(1)), None);

        let resume = r#"{"jsonrpc":"2.0","id":2,"method":"session/resume","params":{"sessionId":"enrolled","cwd":"fixture-workspace"}}"#;
        lifecycle.request(resume, session, cwd);
        assert_eq!(
            lifecycle.response(r#"{"jsonrpc":"2.0","id":2,"result":{}}"#),
            Some(Observation::Resume)
        );
        lifecycle.request(&prompt(3, "foreign"), session, cwd);
        assert_eq!(lifecycle.response(&refused(3)), None);
        lifecycle.request(&prompt(4, session), session, cwd);
        lifecycle.request(&prompt(5, session), session, cwd);
        assert_eq!(lifecycle.response(&refused(5)), None);
        assert_eq!(
            lifecycle.response(&refused(4)),
            Some(Observation::PromptInterrupted(InterruptionKind::Refusal))
        );
        assert_eq!(lifecycle.response(&refused(4)), None);

        lifecycle.request(&prompt(6, session), session, cwd);
        lifecycle.request(&prompt(6, "foreign"), session, cwd);
        assert_eq!(lifecycle.response(&refused(6)), None);
        for (frame, expected) in [
            (
                json!({"error":{"code":-32603,"message":"fixture detail"}}),
                Some(InterruptionKind::InternalError),
            ),
            (json!({"error":{"code":-32602}}), None),
            (
                json!({"result":{"stopReason":"cancelled"}}),
                Some(InterruptionKind::Cancelled),
            ),
            (json!({"result":{"stopReason":"end_turn"}}), None),
        ] {
            lifecycle.request(&prompt(7, session), session, cwd);
            let mut response = frame;
            response["id"] = json!(7);
            response["jsonrpc"] = json!("2.0");
            assert_eq!(
                lifecycle.response(&response.to_string()),
                expected.map(Observation::PromptInterrupted)
            );
        }
    }
}
