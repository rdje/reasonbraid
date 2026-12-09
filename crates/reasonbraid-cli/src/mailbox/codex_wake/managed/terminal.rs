//! Observe the owned terminal's exact App Server attachment and orderly departure.

use super::{daemon_temporary, directory, private_directory, private_socket, socket, ManagedGrant};
use crate::{
    mailbox::{
        listener_path, listener_worker, mailbox_role_name, role_mailbox, run_listener_session_exit,
        run_listener_start_when, HostWakeHarness, ListenerNativeSession, ListenerSessionExit,
        ListenerStartCondition,
    },
    state_store::{mailbox_workspace_root, MailboxRecord},
    CliError, Config, StateFile,
};
use async_tungstenite::{
    tokio::{accept_hdr_async, client_async, TokioAdapter},
    tungstenite::{
        handshake::server::{ErrorResponse, Request, Response},
        http::{header, StatusCode},
        protocol::frame::coding::CloseCode,
        Message,
    },
    WebSocketStream,
};
use futures_util::StreamExt;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{self, IsTerminal},
    net::{Ipv4Addr, SocketAddrV4},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    net::{TcpListener, TcpStream, UnixStream},
    process::{Child, Command},
    sync::mpsc,
    time::{self, Instant},
};
use uuid::Uuid;

const AUTH: &str = "REASONBRAID_CODEX_TERMINAL_TOKEN";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const EXIT_DRAIN: Duration = Duration::from_secs(1);

type Frontend = WebSocketStream<TokioAdapter<TcpStream>>;
type AppServer = WebSocketStream<TokioAdapter<UnixStream>>;

#[derive(Default)]
struct Attachment {
    pending: HashMap<String, ThreadRequest>,
    paired: bool,
    departed: bool,
}

#[derive(Clone, Copy)]
enum ThreadRequest {
    Resume,
    Switch,
}

impl Attachment {
    fn from_terminal(&mut self, text: &str, thread: &str) {
        let Ok(frame) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let Some(method) = frame["method"].as_str() else {
            return;
        };
        let expected = frame["params"]["threadId"].as_str() == Some(thread);
        let action = match method {
            "thread/resume" if expected => ThreadRequest::Resume,
            "thread/resume" | "thread/start" | "thread/fork" => ThreadRequest::Switch,
            "thread/unsubscribe" => {
                self.departed = expected && self.paired;
                return;
            }
            _ => return,
        };
        if let Some(id) = frame.get("id") {
            self.pending.insert(id.to_string(), action);
        }
    }

    fn from_server(&mut self, text: &str, thread: &str, workspace: &Path) -> bool {
        let Ok(frame) = serde_json::from_str::<Value>(text) else {
            return false;
        };
        if frame.get("method").is_some() {
            return false;
        }
        let Some(action) = frame
            .get("id")
            .and_then(|id| self.pending.remove(&id.to_string()))
        else {
            return false;
        };
        if frame.get("error").is_some() {
            return false;
        }
        let active = &frame["result"]["thread"];
        self.paired = matches!(action, ThreadRequest::Resume)
            && active["id"].as_str() == Some(thread)
            && active["cwd"]
                .as_str()
                .is_some_and(|cwd| Path::new(cwd) == workspace);
        self.departed = false;
        self.paired
    }

    fn deliberate(&self) -> bool {
        self.paired && self.departed && self.pending.is_empty()
    }
}

#[derive(Clone, Copy)]
enum Observation {
    Connected,
    Attached,
    Closed(bool),
}

async fn relay(
    mut frontend: Frontend,
    mut backend: AppServer,
    thread: &str,
    workspace: &Path,
    events: &mpsc::Sender<Observation>,
) -> bool {
    let mut attachment = Attachment::default();
    loop {
        tokio::select! {
            biased;
            native = backend.next() => {
                let Some(Ok(message)) = native else { return false; };
                let attached = match &message {
                    Message::Text(text) => attachment.from_server(text, thread, workspace),
                    Message::Close(frame) => {
                        let _ = frontend.close(frame.clone()).await;
                        return false;
                    }
                    _ => false,
                };
                if frontend.send(message).await.is_err() {
                    return false;
                }
                if attached && events.send(Observation::Attached).await.is_err() {
                    return false;
                }
            }
            client = frontend.next() => {
                let Some(Ok(message)) = client else { return false; };
                match &message {
                    Message::Text(text) => attachment.from_terminal(text, thread),
                    Message::Close(frame) => {
                        let deliberate = attachment.deliberate()
                            && frame.as_ref().is_none_or(|frame| frame.code == CloseCode::Normal);
                        let forwarded = backend.close(frame.clone()).await.is_ok();
                        // Reading again flushes tungstenite's queued reply to the peer's close.
                        let _ = time::timeout(Duration::from_millis(250), frontend.next()).await;
                        return deliberate && forwarded;
                    }
                    _ => (),
                }
                if backend.send(message).await.is_err() {
                    return false;
                }
            }
        }
    }
}

async fn bridge(
    listener: TcpListener,
    secret: Uuid,
    socket: PathBuf,
    thread: String,
    workspace: PathBuf,
    events: mpsc::Sender<Observation>,
) {
    let expected = format!("Bearer {secret}");
    while let Ok((stream, _)) = listener.accept().await {
        let handshake = accept_hdr_async(stream, |request: &Request, response: Response| {
            if request
                .headers()
                .get(header::AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                == Some(expected.as_str())
            {
                return Ok(response);
            }
            let mut denied = ErrorResponse::new(None);
            *denied.status_mut() = StatusCode::UNAUTHORIZED;
            Err(denied)
        });
        let Ok(Ok(frontend)) = time::timeout(CONNECT_TIMEOUT, handshake).await else {
            continue;
        };
        if events.send(Observation::Connected).await.is_err() {
            break;
        }
        let native = async {
            let stream = UnixStream::connect(&socket).await.ok()?;
            client_async("ws://localhost/", stream)
                .await
                .ok()
                .map(|(connection, _)| connection)
        };
        let Ok(Some(backend)) = time::timeout(CONNECT_TIMEOUT, native).await else {
            continue;
        };
        let deliberate = relay(frontend, backend, &thread, &workspace, &events).await;
        if events.send(Observation::Closed(deliberate)).await.is_err() {
            break;
        }
    }
}

/// Start Codex on the paired App Server and follow only its owned terminal connection.
pub async fn run(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    if !io::stdin().is_terminal() {
        return Err(CliError::usage(
            "Start the paired Codex client in an interactive terminal.".into(),
        ));
    }
    let name = mailbox_role_name(state, selected_role)?;
    if !state.principals.contains_key(name) {
        return Err(CliError::usage(
            "Choose the saved Codex role name for this terminal.".into(),
        ));
    }
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let setup = ManagedGrant::read(&path)?.ok_or_else(|| {
        CliError::usage("Configure the saved Codex terminal pairing first.".into())
    })?;
    setup.grant.validate_role(&role.id)?;
    let pair = &setup.grant.pairing;
    let native = ListenerNativeSession::new(HostWakeHarness::Codex, pair.thread_id.clone())?;
    let root = mailbox_workspace_root()?;
    let workspace = directory(&root, &pair.workspace)?;
    let endpoint = socket(&root, &pair.socket)?;
    let home = setup.daemon_state.as_deref().ok_or_else(|| {
        CliError::usage("Configure private daemon state for the paired Codex terminal.".into())
    })?;
    let home = directory(&root, home)?;
    private_directory(&home)?;
    private_socket(&endpoint.logical)?;
    let scratch = daemon_temporary(&root, &home)?;
    let _lease = MailboxRecord::open(&path.join("codex-terminal-owner"))?;
    let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(terminal_error)?;
    let url = format!("ws://{}", listener.local_addr().map_err(terminal_error)?);
    let secret = Uuid::new_v4();
    let (events, mut observations) = mpsc::channel(8);
    let relay = tokio::spawn(bridge(
        listener,
        secret,
        endpoint.transport,
        pair.thread_id.clone(),
        workspace.clone(),
        events,
    ));
    let child = Command::new("codex")
        .args([
            "resume",
            "--remote",
            &url,
            "--remote-auth-token-env",
            AUTH,
            &pair.thread_id,
        ])
        .current_dir(workspace)
        .env(AUTH, secret.to_string())
        .env("CODEX_HOME", home)
        .env("TMPDIR", &scratch)
        .env("TMP", &scratch)
        .env("TEMP", &scratch)
        .kill_on_drop(true)
        .spawn();
    let owner = TerminalOwner {
        cfg,
        state,
        role: name,
        explicit_server,
        path: &path,
        setup: &setup,
        native,
    };
    let result = async {
        let mut child = child.map_err(terminal_error)?;
        owner.follow(&mut observations, &mut child).await
    }
    .await;
    relay.abort();
    result?;
    Ok("Use the same ReasonBraid launcher to reconnect to this pairing.\n".into())
}

struct TerminalOwner<'a> {
    cfg: &'a Config,
    state: &'a StateFile,
    role: &'a str,
    explicit_server: bool,
    path: &'a Path,
    setup: &'a ManagedGrant,
    native: ListenerNativeSession,
}

impl TerminalOwner<'_> {
    async fn follow(
        self,
        observations: &mut mpsc::Receiver<Observation>,
        child: &mut Child,
    ) -> Result<(), CliError> {
        let managed = self.path.join("managed");
        let mut deliberate = false;
        let exit = loop {
            tokio::select! {
                observation = observations.recv() => match observation {
                    Some(Observation::Connected) => deliberate = false,
                    Some(Observation::Attached) => {
                        if let Err(error) = self.restore(&managed).await {
                            eprintln!("ReasonBraid could not restore the Codex listener: {error}");
                        }
                    }
                    Some(Observation::Closed(verified)) => deliberate = verified,
                    None => break child.wait().await.map_err(terminal_error)?,
                },
                status = child.wait() => break status.map_err(terminal_error)?,
            }
        };
        if !exit.success() {
            return Err(CliError::state(format!(
                "Codex terminal exited with {exit}."
            )));
        }
        let deadline = Instant::now() + EXIT_DRAIN;
        while let Ok(Some(event)) = time::timeout_at(deadline, observations.recv()).await {
            deliberate = matches!(event, Observation::Closed(true));
        }
        if deliberate && paired(self.path, self.setup)? {
            if let Some(worker) = listener_worker::observe(&managed)? {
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
                        native: Some(self.native),
                    },
                )?;
            }
        }
        Ok(())
    }

    async fn restore(&self, managed: &Path) -> Result<(), CliError> {
        if !paired(self.path, self.setup)? {
            return Ok(());
        }
        if let Some(exit) = ListenerSessionExit::for_native(managed, &self.native)? {
            run_listener_start_when(
                self.cfg,
                self.state,
                Some(self.role),
                self.explicit_server,
                ListenerStartCondition::AfterSessionExit(exit),
            )
            .await?;
        }
        Ok(())
    }
}

fn paired(path: &Path, candidate: &ManagedGrant) -> Result<bool, CliError> {
    let Some(current) = ManagedGrant::read(path)? else {
        return Ok(false);
    };
    let original = &candidate.grant.pairing;
    let current_pair = &current.grant.pairing;
    Ok(current_pair.role_id == original.role_id
        && current_pair.thread_id == original.thread_id
        && current_pair.workspace == original.workspace
        && current_pair.socket == original.socket
        && current.daemon_state == candidate.daemon_state
        && !crate::mailbox::claude_wake::reserves_binding(path)?
        && !crate::mailbox::kimi_managed_wake::reserves_binding(path)?
        && !crate::mailbox::pi_managed_wake::reserves_binding(path)?
        && !crate::mailbox::dsh_managed_wake::reserves_binding(path)?)
}

fn terminal_error(error: io::Error) -> CliError {
    CliError::state(format!("Codex terminal: {error}"))
}
