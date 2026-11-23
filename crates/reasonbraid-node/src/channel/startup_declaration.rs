//! Bounded startup declaration DATA. A match is no execution or continuing lease permit.
use super::NodeChannel;
use reasonbraid_core::AgentIncarnationId;
use reqwest::{header, Url};
use serde::{Deserialize, Serialize};
use serde_json::{value::RawValue, Value};
use sha2::{Digest, Sha256};
use std::{io::Write, time::Duration};

const PATH: &str = "/v1/nodes/startup-declaration";
const MAX_DECLARATION: usize = 4096;
const MAX_REQUEST: usize = 8192;
const MAX_RESPONSE: usize = 2048;

/// Fixed diagnostics omit credentials, participant values and raw driver errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartupDeclarationError {
    InvalidDeclaration,
    NotAuthenticated,
    RequiresChannel9,
    InvalidEndpoint,
    Transport,
    Timeout,
    Http { status: u16 },
    InvalidResponse,
    SessionChanged,
}
impl std::fmt::Display for StartupDeclarationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidDeclaration => "invalid bounded startup declaration",
            Self::NotAuthenticated => "startup declaration requires an authenticated session",
            Self::RequiresChannel9 => "startup declaration requires a signed channel9 session",
            Self::InvalidEndpoint => "startup declaration requires a configured plain origin",
            Self::Transport => "startup declaration transport unavailable",
            Self::Timeout => "startup declaration exchange timed out",
            Self::Http { status } => return write!(f, "startup declaration HTTP status {status}"),
            Self::InvalidResponse => "invalid bounded startup declaration response",
            Self::SessionChanged => "startup declaration session changed during exchange",
        })
    }
}
impl std::error::Error for StartupDeclarationError {}

struct BoundedBytes {
    bytes: Vec<u8>,
    maximum: usize,
}
impl Write for BoundedBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.maximum - self.bytes.len() {
            return Err(std::io::Error::other("bounded JSON exceeds its allowance"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn encode(value: &impl Serialize, maximum: usize) -> Result<Vec<u8>, StartupDeclarationError> {
    let mut out = BoundedBytes {
        bytes: Vec::new(),
        maximum,
    };
    serde_json::to_writer(&mut out, value)
        .map_err(|_| StartupDeclarationError::InvalidDeclaration)?;
    Ok(out.bytes)
}
#[derive(Serialize)]
struct Declaration<'a> {
    provider: &'a str,
    model: &'a str,
    harness: &'a str,
    config: &'a Value,
}
/// Copyable, finite selection DATA; contains no credential or execution owner.
#[derive(Clone)]
pub struct StartupDeclaration {
    raw: Box<RawValue>,
    sha256: String,
}
impl std::fmt::Debug for StartupDeclaration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StartupDeclaration { content omitted }")
    }
}
impl StartupDeclaration {
    pub fn new(
        provider: &str,
        model: &str,
        harness: &str,
        config: &Value,
    ) -> Result<Self, StartupDeclarationError> {
        if [provider, model, harness]
            .iter()
            .any(|v| v.trim().is_empty() || v.len() > 256 || v.contains('\0'))
            || !config.is_object()
        {
            return Err(StartupDeclarationError::InvalidDeclaration);
        }
        let bytes = encode(
            &Declaration {
                provider,
                model,
                harness,
                config,
            },
            MAX_DECLARATION,
        )?;
        let sha256 = format!("{:x}", Sha256::digest(&bytes));
        let raw = RawValue::from_string(
            String::from_utf8(bytes).map_err(|_| StartupDeclarationError::InvalidDeclaration)?,
        )
        .map_err(|_| StartupDeclarationError::InvalidDeclaration)?;
        Ok(Self { raw, sha256 })
    }
}

/// As-of comparison DATA only. A later producer must still satisfy every
/// original source, current-session, policy and budget gate.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartupDeclarationCheck {
    version: u32,
    channel_version: u32,
    node_id: String,
    lease_epoch: i64,
    incarnation_id: AgentIncarnationId,
    matched: bool,
    declaration_sha256: String,
}
impl StartupDeclarationCheck {
    pub fn matched(&self) -> bool {
        self.matched
    }
    pub fn incarnation_id(&self) -> AgentIncarnationId {
        self.incarnation_id
    }
    pub fn lease_epoch(&self) -> i64 {
        self.lease_epoch
    }
}

#[derive(Serialize)]
struct Request<'a> {
    version: u32,
    channel_version: u32,
    node_id: &'a str,
    fencing_token: &'a str,
    lease_epoch: i64,
    declaration: &'a RawValue,
}
fn transport(error: reqwest::Error) -> StartupDeclarationError {
    if error.is_timeout() {
        StartupDeclarationError::Timeout
    } else {
        StartupDeclarationError::Transport
    }
}

impl NodeChannel {
    /// Compare a finite selection with this authenticated node's sole current
    /// enrollment declaration. No enrollment or producer is started. Server
    /// coordination may establish a missing tenant guard anchor.
    pub async fn check_startup_declaration(
        &self,
        declaration: &StartupDeclaration,
    ) -> Result<StartupDeclarationCheck, StartupDeclarationError> {
        tokio::time::timeout(self.timeouts.request.min(Duration::from_secs(15)), async {
            let mut endpoint =
                Url::parse(&self.base_url).map_err(|_| StartupDeclarationError::InvalidEndpoint)?;
            if !matches!(endpoint.scheme(), "http" | "https")
                || endpoint.host_str().is_none()
                || !endpoint.username().is_empty()
                || endpoint.password().is_some()
                || endpoint.query().is_some()
                || endpoint.fragment().is_some()
                || !matches!(endpoint.path(), "" | "/")
            {
                return Err(StartupDeclarationError::InvalidEndpoint);
            }
            endpoint.set_path(PATH);
            let lease = self
                .lease
                .lock()
                .map_err(|_| StartupDeclarationError::SessionChanged)?
                .clone()
                .ok_or(StartupDeclarationError::NotAuthenticated)?;
            if lease.handshake_version != Some(9) {
                return Err(StartupDeclarationError::RequiresChannel9);
            }
            let bytes = encode(
                &Request {
                    version: 1,
                    channel_version: 9,
                    node_id: &self.node_id,
                    fencing_token: &lease.token,
                    lease_epoch: lease.epoch,
                    declaration: &declaration.raw,
                },
                MAX_REQUEST,
            )?;
            let mut response = self
                .mailbox_client
                .post(endpoint)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json")
                .body(bytes)
                .send()
                .await
                .map_err(transport)?;
            if response.status() != reqwest::StatusCode::OK {
                return Err(StartupDeclarationError::Http {
                    status: response.status().as_u16(),
                });
            }
            let headers = response.headers();
            let json = headers
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(';').next())
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"));
            if !json
                || headers
                    .get(header::CONTENT_ENCODING)
                    .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
            {
                return Err(StartupDeclarationError::InvalidResponse);
            }
            if let Some(length) = headers.get(header::CONTENT_LENGTH) {
                if length
                    .to_str()
                    .ok()
                    .and_then(|v| v.parse::<u64>().ok())
                    .is_none_or(|n| n > MAX_RESPONSE as u64)
                {
                    return Err(StartupDeclarationError::InvalidResponse);
                }
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(transport)? {
                if chunk.len() > MAX_RESPONSE - bytes.len() {
                    return Err(StartupDeclarationError::InvalidResponse);
                }
                bytes.extend_from_slice(&chunk);
            }
            let check: StartupDeclarationCheck = serde_json::from_slice(&bytes)
                .map_err(|_| StartupDeclarationError::InvalidResponse)?;
            if check.version != 1
                || check.channel_version != 9
                || check.node_id != self.node_id
                || check.lease_epoch != lease.epoch
                || check.declaration_sha256 != declaration.sha256
            {
                return Err(StartupDeclarationError::InvalidResponse);
            }
            let current = self
                .lease
                .lock()
                .map_err(|_| StartupDeclarationError::SessionChanged)?;
            if !current.as_ref().is_some_and(|v| {
                v.token == lease.token
                    && v.epoch == lease.epoch
                    && v.handshake_version == lease.handshake_version
            }) {
                return Err(StartupDeclarationError::SessionChanged);
            }
            Ok(check)
        })
        .await
        .map_err(|_| StartupDeclarationError::Timeout)?
    }
}
