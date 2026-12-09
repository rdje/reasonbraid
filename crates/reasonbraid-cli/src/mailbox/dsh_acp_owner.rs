//! Observe acknowledged lifecycle requests on one host-owned DSH ACP connection.

use super::{
    listener_worker, run_listener_session_exit, run_listener_start_when, ListenerNativeSession,
    ListenerSessionExit, ListenerStartCondition,
};
use crate::{CliError, Config, StateFile};
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin},
    sync::mpsc,
};
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
enum Transition {
    Resume,
    Close,
}

#[derive(Default)]
struct Lifecycle {
    attached: bool,
    pending: HashMap<String, Option<Transition>>,
}

impl Lifecycle {
    fn request(&mut self, line: &str, session: &str, cwd: &Path) {
        let Ok(frame) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let (Some(method), Some(id)) = (frame["method"].as_str(), request_id(&frame)) else {
            return;
        };
        if let Some(pending) = self.pending.get_mut(&id) {
            *pending = None;
            return;
        }
        let params = &frame["params"];
        if params["sessionId"].as_str() != Some(session) {
            return;
        }
        let transition = match method {
            "session/resume"
                if params["cwd"]
                    .as_str()
                    .is_some_and(|path| Path::new(path) == cwd) =>
            {
                Transition::Resume
            }
            "session/close" => Transition::Close,
            _ => return,
        };
        if self.pending.is_empty() {
            self.pending.insert(id, Some(transition));
        } else {
            // Concurrent native lifecycle requests can settle out of order.
            self.attached = false;
            self.pending
                .values_mut()
                .for_each(|pending| *pending = None);
            self.pending.insert(id, None);
        }
    }

    fn response(&mut self, line: &str) -> Option<Transition> {
        let frame: Value = serde_json::from_str(line).ok()?;
        if frame.get("method").is_some() {
            return None;
        }
        let transition = self.pending.remove(&request_id(&frame)?)??;
        if frame.get("result").is_none()
            || frame.get("error").is_some()
            || (transition == Transition::Close && !self.attached)
        {
            return None;
        }
        self.attached = matches!(transition, Transition::Resume);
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
    pub explicit_server: bool,
    pub path: &'a Path,
    pub cwd: &'a Path,
    pub session: &'a str,
    pub native: ListenerNativeSession,
}

impl Owner<'_> {
    async fn apply(&self, transition: Transition) -> Result<(), CliError> {
        match transition {
            Transition::Resume => {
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
            Transition::Close => {
                if let Some(worker) = listener_worker::observe(&self.path.join("managed"))? {
                    let registration = Uuid::parse_str(worker.registration_id()).map_err(|_| {
                        CliError::state("Invalid managed listener registration.".into())
                    })?;
                    run_listener_session_exit(
                        self.cfg,
                        self.state,
                        Some(self.role),
                        self.explicit_server,
                        ListenerSessionExit {
                            registration,
                            native: Some(self.native.clone()),
                        },
                    )?;
                }
            }
        }
        Ok(())
    }

    pub(super) async fn relay(self, mut child: Child) -> Result<(), CliError> {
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
        let relayed: Result<(), CliError> = async {
            let mut input_finished = false;
            loop {
                tokio::select! {
                    result = &mut writer, if !input_finished => {
                        input_finished = true;
                        result.map_err(|error| CliError::state(format!("DSH ACP input relay: {error}")))??;
                    }
                    line = outgoing.next_line() => {
                        let Some(line) = line.map_err(wire_error)? else { break; };
                        let transition = lifecycle.lock().expect("DSH ACP lifecycle lock").response(&line);
                        if let Some(transition) = transition {
                            if let Err(error) = self.apply(transition).await {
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
            Some(Transition::Resume)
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
            Some(Transition::Close)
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
}
