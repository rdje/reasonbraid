//! Bounded as-of participant DATA, never a continuing session or execution permit.
use super::{Lease, NodeChannel};
use chrono::{DateTime, Utc};
use reasonbraid_core::{AgentRoleId, EventId, TenantId, ThreadId};
use reqwest::{header, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::Write,
    sync::{Arc, Mutex},
    time::Duration,
};

const MAX_REQUEST: usize = 2048;
const MAX_RESPONSE: usize = 32768;

/// Fixed diagnostics omit credentials, endpoints and participant text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadContextError {
    NotAuthenticated,
    RequiresChannel9,
    InvalidEndpoint,
    InvalidRequest,
    Transport,
    Timeout,
    Http { status: u16 },
    InvalidResponse,
    SessionChanged,
}
impl std::fmt::Display for ThreadContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotAuthenticated => "thread context requires an authenticated session",
            Self::RequiresChannel9 => "thread context requires a signed channel9 session",
            Self::InvalidEndpoint => "thread context requires a configured plain origin",
            Self::InvalidRequest => "invalid bounded thread context request",
            Self::Transport => "thread context transport unavailable",
            Self::Timeout => "thread context exchange timed out",
            Self::Http { status } => return write!(f, "thread context HTTP status {status}"),
            Self::InvalidResponse => "invalid bounded thread context response",
            Self::SessionChanged => "thread context session changed during exchange",
        })
    }
}
impl std::error::Error for ThreadContextError {}

/// Private fence retained by the original preparation across journal waits.
/// This is neither serializable DATA nor authority to start work.
pub(crate) struct ThreadContextSessionPin {
    current: Arc<Mutex<Option<Lease>>>,
    captured: Lease,
}
impl ThreadContextSessionPin {
    pub(crate) fn epoch(&self) -> i64 {
        self.captured.epoch
    }
    pub(crate) fn check_current(&self) -> Result<(), ThreadContextError> {
        let current = self
            .current
            .lock()
            .map_err(|_| ThreadContextError::SessionChanged)?;
        if current.as_ref().is_some_and(|lease| {
            lease.token == self.captured.token
                && lease.epoch == self.captured.epoch
                && lease.handshake_version == self.captured.handshake_version
        }) {
            Ok(())
        } else {
            Err(ThreadContextError::SessionChanged)
        }
    }
}

/// One visible event. Its body is untrusted participant content, not configuration.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadContextEvent {
    event_id: EventId,
    event_type: String,
    aggregate_version: i64,
    committed_at: DateTime<Utc>,
    body: Value,
}
impl std::fmt::Debug for ThreadContextEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ThreadContextEvent { content omitted }")
    }
}
impl ThreadContextEvent {
    pub fn event_id(&self) -> EventId {
        self.event_id
    }
    pub fn event_type(&self) -> &str {
        &self.event_type
    }
    pub fn aggregate_version(&self) -> i64 {
        self.aggregate_version
    }
    pub fn committed_at(&self) -> DateTime<Utc> {
        self.committed_at
    }
    pub fn body(&self) -> &Value {
        &self.body
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    tenant_id: TenantId,
    thread_id: ThreadId,
    events: Vec<ThreadContextEvent>,
    #[serde(deserialize_with = "required_cursor")]
    next_cursor: Option<i64>,
}
fn required_cursor<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    Option::<i64>::deserialize(d)
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    version: u32,
    channel_version: u32,
    node_id: String,
    lease_epoch: i64,
    reader_id: AgentRoleId,
    page: Page,
}

/// Cloneable as-of DATA only. Original worker admission, source custody,
/// session/policy checks, budgets and cutoffs remain with their actual owners.
#[derive(Clone)]
pub struct ThreadContext(Response);
impl std::fmt::Debug for ThreadContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ThreadContext { bounded untrusted content omitted }")
    }
}
impl ThreadContext {
    pub fn tenant_id(&self) -> TenantId {
        self.0.page.tenant_id
    }
    pub fn thread_id(&self) -> ThreadId {
        self.0.page.thread_id
    }
    pub fn reader_id(&self) -> AgentRoleId {
        self.0.reader_id
    }
    pub fn lease_epoch(&self) -> i64 {
        self.0.lease_epoch
    }
    pub fn events(&self) -> &[ThreadContextEvent] {
        &self.0.page.events
    }
    pub fn last_version(&self) -> i64 {
        // Only the validated nonempty complete page constructs this wrapper.
        self.0
            .page
            .next_cursor
            .expect("validated context has a cursor")
    }
}

#[derive(Serialize)]
struct Request<'a> {
    version: u32,
    channel_version: u32,
    node_id: &'a str,
    fencing_token: &'a str,
    lease_epoch: i64,
    thread_id: ThreadId,
}
struct RequestBytes(Vec<u8>);
impl Write for RequestBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > MAX_REQUEST - self.0.len() {
            return Err(std::io::Error::other("context request exceeds bound"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn transport(error: reqwest::Error) -> ThreadContextError {
    if error.is_timeout() {
        ThreadContextError::Timeout
    } else {
        ThreadContextError::Transport
    }
}

impl NodeChannel {
    pub(crate) fn pin_thread_context_session(
        &self,
    ) -> Result<ThreadContextSessionPin, ThreadContextError> {
        let captured = self
            .lease
            .lock()
            .map_err(|_| ThreadContextError::SessionChanged)?
            .clone()
            .ok_or(ThreadContextError::NotAuthenticated)?;
        if captured.handshake_version != Some(9) {
            return Err(ThreadContextError::RequiresChannel9);
        }
        Ok(ThreadContextSessionPin {
            current: self.lease.clone(),
            captured,
        })
    }
    /// Fetch a complete bounded page for the expected home scope, using this
    /// channel's original actual signed9 pair. Server-side inspection authority
    /// remains mandatory. This starts no worker, provider or repository action.
    pub async fn read_thread_context(
        &self,
        tenant_id: TenantId,
        thread_id: ThreadId,
        reader_id: AgentRoleId,
    ) -> Result<ThreadContext, ThreadContextError> {
        tokio::time::timeout(self.timeouts.request.min(Duration::from_secs(15)), async {
            let mut endpoint =
                Url::parse(&self.base_url).map_err(|_| ThreadContextError::InvalidEndpoint)?;
            if !matches!(endpoint.scheme(), "http" | "https")
                || endpoint.host_str().is_none()
                || !endpoint.username().is_empty()
                || endpoint.password().is_some()
                || endpoint.query().is_some()
                || endpoint.fragment().is_some()
                || !matches!(endpoint.path(), "" | "/")
            {
                return Err(ThreadContextError::InvalidEndpoint);
            }
            endpoint.set_path("/v1/nodes/thread-context");
            let lease = self
                .lease
                .lock()
                .map_err(|_| ThreadContextError::SessionChanged)?
                .clone()
                .ok_or(ThreadContextError::NotAuthenticated)?;
            if lease.handshake_version != Some(9) {
                return Err(ThreadContextError::RequiresChannel9);
            }
            let mut request = RequestBytes(Vec::new());
            serde_json::to_writer(
                &mut request,
                &Request {
                    version: 1,
                    channel_version: 9,
                    node_id: &self.node_id,
                    fencing_token: &lease.token,
                    lease_epoch: lease.epoch,
                    thread_id,
                },
            )
            .map_err(|_| ThreadContextError::InvalidRequest)?;
            let mut response = self
                .mailbox_client
                .post(endpoint)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json")
                .body(request.0)
                .send()
                .await
                .map_err(transport)?;
            if response.status() != reqwest::StatusCode::OK {
                return Err(ThreadContextError::Http {
                    status: response.status().as_u16(),
                });
            }
            let headers = response.headers();
            if !headers
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(';').next())
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"))
                || headers
                    .get(header::CONTENT_ENCODING)
                    .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
                || headers.get(header::CONTENT_LENGTH).is_some_and(|v| {
                    v.to_str()
                        .ok()
                        .and_then(|v| v.parse::<u64>().ok())
                        .is_none_or(|n| n > MAX_RESPONSE as u64)
                })
            {
                return Err(ThreadContextError::InvalidResponse);
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(transport)? {
                if chunk.len() > MAX_RESPONSE - bytes.len() {
                    return Err(ThreadContextError::InvalidResponse);
                }
                bytes.extend_from_slice(&chunk);
            }
            let context: Response =
                serde_json::from_slice(&bytes).map_err(|_| ThreadContextError::InvalidResponse)?;
            if context.version != 1
                || context.channel_version != 9
                || context.node_id != self.node_id
                || context.lease_epoch != lease.epoch
                || context.reader_id != reader_id
                || context.page.tenant_id != tenant_id
                || context.page.thread_id != thread_id
                || context.page.events.is_empty()
                || context.page.events.len() > 64
                || context.page.next_cursor != Some(context.page.events.len() as i64)
                || context.page.events[0].event_type != "thread.created"
            {
                return Err(ThreadContextError::InvalidResponse);
            }
            let mut ids = BTreeSet::new();
            for (index, event) in context.page.events.iter().enumerate() {
                if event.aggregate_version != index as i64 + 1
                    || !ids.insert(event.event_id)
                    || event.event_type.is_empty()
                    || event.event_type.len() > 128
                    || event.event_type.contains('\0')
                    || !event.body.is_object()
                {
                    return Err(ThreadContextError::InvalidResponse);
                }
            }
            let current = self
                .lease
                .lock()
                .map_err(|_| ThreadContextError::SessionChanged)?;
            if !current.as_ref().is_some_and(|v| {
                v.token == lease.token
                    && v.epoch == lease.epoch
                    && v.handshake_version == lease.handshake_version
            }) {
                return Err(ThreadContextError::SessionChanged);
            }
            Ok(ThreadContext(context))
        })
        .await
        .map_err(|_| ThreadContextError::Timeout)?
    }
}
