//! Explicit mailbox9 exchange bound to the original signed9 channel session.
use super::{ChannelTimeouts, Lease, NodeChannel};
use crate::{
    MailboxClaimContext, MailboxWireError, MailboxWireMetadata, MailboxWireOperation,
    MailboxWireOriginalData, MailboxWireRequest, MailboxWireRequestParts,
    MAX_MAILBOX_WIRE_METADATA_JSON_BYTES, MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES,
    PREPARED_MAILBOX_WIRE_VERSION,
};
use reasonbraid_core::{AgentRoleId, TenantId};
use reqwest::{header, Url};
use std::sync::{Arc, Mutex};

const PATH: &str = "/v1/nodes/mailbox";

pub(super) fn client(timeouts: ChannelTimeouts) -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(timeouts.connect)
        .timeout(timeouts.request)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .expect("the direct prepared mailbox client builds")
}

/// Fixed diagnostics never retain raw driver errors, URLs, headers or bodies.
/// A failed exchange grants no rollback, new execution or retry permission;
/// retain the original request/event/command identifiers for reconciliation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxExchangeError {
    NotAuthenticated,
    RequiresChannel9,
    InvalidEndpoint,
    Transport,
    Timeout,
    Http { status: u16 },
    InvalidResponseHeaders,
    ResponseTooLarge { maximum: usize },
    Wire(MailboxWireError),
    SessionChanged,
    WrongChannel,
}
impl std::fmt::Display for MailboxExchangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAuthenticated => f.write_str("a current mailbox session is required"),
            Self::RequiresChannel9 => {
                f.write_str("mailbox exchange requires a signed channel9 session")
            }
            Self::InvalidEndpoint => {
                f.write_str("mailbox endpoint requires a plain configured origin")
            }
            Self::Transport => {
                f.write_str("mailbox transport did not complete; reconcile original identifiers")
            }
            Self::Timeout => {
                f.write_str("mailbox exchange timed out; reconcile original identifiers")
            }
            Self::Http { status } => write!(
                f,
                "mailbox HTTP status {status}; reconcile original identifiers"
            ),
            Self::InvalidResponseHeaders => f.write_str("invalid mailbox response headers"),
            Self::ResponseTooLarge { maximum } => {
                write!(f, "mailbox response exceeds {maximum} bytes")
            }
            Self::Wire(error) => write!(f, "{error}"),
            Self::SessionChanged => f.write_str(
                "mailbox session changed during exchange; reconcile original identifiers",
            ),
            Self::WrongChannel => f.write_str("mailbox request belongs to another channel family"),
        }
    }
}
impl std::error::Error for MailboxExchangeError {}
fn transport(error: reqwest::Error) -> MailboxExchangeError {
    if error.is_timeout() {
        MailboxExchangeError::Timeout
    } else {
        MailboxExchangeError::Transport
    }
}

/// Actual successful creating response from the configured prepared endpoint.
/// Construction is private to that exchange branch; no Clone/Deserialize or
/// conversion from arbitrary DATA is available. Current eligibility, durable
/// receipt, local policy and retained original producer custody remain separate.
pub struct MailboxOriginalReceive {
    original: Box<MailboxWireOriginalData>,
    node_id: String,
    channel_lease: Arc<Mutex<Option<Lease>>>,
}
impl MailboxOriginalReceive {
    /// Read-only, copyable DATA is never another actual receive event.
    pub fn data(&self) -> &MailboxWireOriginalData {
        &self.original
    }
    pub fn node_id(&self) -> &str {
        &self.node_id
    }
    pub fn lease_epoch(&self) -> i64 {
        self.original.command().as_parts().lease_epoch
    }
    /// Actual channel-family provenance only, including its clones. Identical
    /// visible IDs/credentials from an independently constructed channel do not
    /// match. This checks no current lease, authority or producer permission.
    pub fn was_received_by(&self, channel: &NodeChannel) -> bool {
        Arc::ptr_eq(&self.channel_lease, &channel.lease)
    }
}
impl std::fmt::Debug for MailboxOriginalReceive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxOriginalReceive { actual exchange; content omitted }")
    }
}
/// Only Original carries the noncopyable actual receive. Metadata and cloned
/// original DATA cannot reconstruct it or start a producer.
#[derive(Debug)]
pub enum PreparedMailboxExchange {
    Original(MailboxOriginalReceive),
    Metadata(Box<MailboxWireMetadata>),
}
enum Decoded {
    Original(Box<MailboxWireOriginalData>),
    Metadata(Box<MailboxWireMetadata>),
}

/// One actually captured outbound request, before transport or journal work.
/// No Clone/serde/public constructor recreates its channel/credential binding.
/// This is neither an original receive nor a producer/current-authority permit.
pub struct PreparedMailboxRequest {
    request: MailboxWireRequest,
    handshake_version: Option<u32>,
    bytes: Vec<u8>,
    endpoint: Url,
    tenant_id: TenantId,
    recipient_role: AgentRoleId,
    channel_lease: Arc<Mutex<Option<Lease>>>,
}
/// Same actual channel/pair fence, never sendable DATA or server authority.
/// No public constructor/Clone/debug token exposure. A later stage can retain
/// this across its own waits without retaining a Node/registry backreference.
pub(crate) struct MailboxLeasePin {
    lease: Arc<Mutex<Option<Lease>>>,
    epoch: i64,
    token: String,
    handshake_version: Option<u32>,
}
impl MailboxLeasePin {
    pub(crate) fn check_current(&self) -> Result<(), MailboxExchangeError> {
        let lease = self
            .lease
            .lock()
            .map_err(|_| MailboxExchangeError::SessionChanged)?;
        if !lease.as_ref().is_some_and(|actual| {
            actual.epoch == self.epoch
                && actual.token == self.token
                && actual.handshake_version == self.handshake_version
        }) {
            return Err(MailboxExchangeError::SessionChanged);
        }
        Ok(())
    }
}
impl PreparedMailboxRequest {
    pub(crate) fn lease_pin(&self) -> MailboxLeasePin {
        let parts = self.request.as_parts();
        MailboxLeasePin {
            lease: self.channel_lease.clone(),
            epoch: parts.lease_epoch,
            token: parts.fencing_token.clone(),
            handshake_version: self.handshake_version,
        }
    }
    /// Exact signed request protocol retained with this capture's original
    /// lease pair; None stays unknown. This DATA does not admit channel9,
    /// authenticate a current server or create execution permission.
    pub fn handshake_channel_version_data(&self) -> Option<u32> {
        self.handshake_version
    }
    /// Scope/epoch DATA for recording the intent BEFORE sending. This omits the
    /// credential; copying it cannot construct a sendable capture or owner.
    pub fn context_data(&self) -> MailboxClaimContext {
        let parts = self.request.as_parts();
        MailboxClaimContext {
            tenant_id: self.tenant_id,
            recipient_role: self.recipient_role,
            node_id: parts.node_id.clone(),
            lease_epoch: parts.lease_epoch,
        }
    }
}
impl std::fmt::Debug for PreparedMailboxRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedMailboxRequest { actual capture; credentials/content omitted }")
    }
}

impl NodeChannel {
    /// Explicit mailbox9 exchange on an original signed9 session.
    /// Automatic ordinary worker activation remains a separate integration.
    /// Node/token/epoch come from this channel, never caller request fields.
    /// Expected tenant/Role are DATA constraints; the actual server session owns
    /// routing/authority. No outcome here proves host completion or paid usage.
    pub async fn prepared_mailbox_exchange(
        &self,
        operation: MailboxWireOperation,
        tenant_id: TenantId,
        recipient_role: AgentRoleId,
    ) -> Result<PreparedMailboxExchange, MailboxExchangeError> {
        tokio::time::timeout(self.timeouts.request, async {
            let captured = self.prepare_mailbox_exchange(operation, tenant_id, recipient_role)?;
            self.mailbox_exchange(captured).await
        })
        .await
        .map_err(|_| MailboxExchangeError::Timeout)?
    }

    /// Capture and encode one complete finite request synchronously. No socket
    /// or journal is opened. A later send rechecks the same actual pair/family.
    pub fn prepare_mailbox_exchange(
        &self,
        operation: MailboxWireOperation,
        tenant_id: TenantId,
        recipient_role: AgentRoleId,
    ) -> Result<PreparedMailboxRequest, MailboxExchangeError> {
        let mut url =
            Url::parse(&self.base_url).map_err(|_| MailboxExchangeError::InvalidEndpoint)?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.path() != "/"
        {
            return Err(MailboxExchangeError::InvalidEndpoint);
        }
        url.set_path(PATH);
        let lease = self
            .lease
            .lock()
            .expect("the lease lock is not poisoned")
            .clone()
            .ok_or(MailboxExchangeError::NotAuthenticated)?;
        let handshake_version = lease.handshake_version;
        if handshake_version != Some(PREPARED_MAILBOX_WIRE_VERSION) {
            return Err(MailboxExchangeError::RequiresChannel9);
        }
        let request = MailboxWireRequest::new(MailboxWireRequestParts {
            channel_version: PREPARED_MAILBOX_WIRE_VERSION,
            node_id: self.node_id.clone(),
            fencing_token: lease.token,
            lease_epoch: lease.epoch,
            operation,
        })
        .map_err(MailboxExchangeError::Wire)?;
        let bytes = request.to_json_vec().map_err(MailboxExchangeError::Wire)?;
        Ok(PreparedMailboxRequest {
            request,
            handshake_version,
            bytes,
            endpoint: url,
            tenant_id,
            recipient_role,
            channel_lease: self.lease.clone(),
        })
    }

    /// Consume a capture after intent persistence. Replacement observed at the
    /// pre-send check refuses before transport; later races still require the
    /// actual server and final local fence checks. No automatic retry occurs.
    pub async fn send_prepared_mailbox_exchange(
        &self,
        captured: PreparedMailboxRequest,
    ) -> Result<PreparedMailboxExchange, MailboxExchangeError> {
        tokio::time::timeout(self.timeouts.request, self.mailbox_exchange(captured))
            .await
            .map_err(|_| MailboxExchangeError::Timeout)?
    }

    async fn mailbox_exchange(
        &self,
        captured: PreparedMailboxRequest,
    ) -> Result<PreparedMailboxExchange, MailboxExchangeError> {
        if !Arc::ptr_eq(&self.lease, &captured.channel_lease) {
            return Err(MailboxExchangeError::WrongChannel);
        }
        {
            let lease = self.lease.lock().expect("the lease lock is not poisoned");
            let expected = captured.request.as_parts();
            if !lease.as_ref().is_some_and(|current| {
                current.epoch == expected.lease_epoch
                    && current.token == expected.fencing_token
                    && current.handshake_version == captured.handshake_version
            }) {
                return Err(MailboxExchangeError::SessionChanged);
            }
        }
        let PreparedMailboxRequest {
            request,
            handshake_version,
            bytes,
            endpoint,
            tenant_id,
            recipient_role,
            ..
        } = captured;
        let claim = matches!(
            request.as_parts().operation,
            MailboxWireOperation::Claim { .. }
        );
        let response = self
            .mailbox_client
            .post(endpoint)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json")
            .body(bytes)
            .send()
            .await
            .map_err(transport)?;
        // No redirect/error body or Location is buffered or exposed.
        if response.status().as_u16() != 200 {
            return Err(MailboxExchangeError::Http {
                status: response.status().as_u16(),
            });
        }
        let maximum = if claim {
            MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES
        } else {
            MAX_MAILBOX_WIRE_METADATA_JSON_BYTES
        };
        let bytes = bounded_response(response, maximum).await?;
        let decoded = if claim {
            if let Ok(original) = MailboxWireOriginalData::from_json_slice(&bytes) {
                request
                    .check_original_data(&original, tenant_id, recipient_role)
                    .map_err(MailboxExchangeError::Wire)?;
                Decoded::Original(Box::new(original))
            } else {
                let metadata = decode_metadata(&request, &bytes, tenant_id, recipient_role)?;
                Decoded::Metadata(Box::new(metadata))
            }
        } else {
            Decoded::Metadata(Box::new(decode_metadata(
                &request,
                &bytes,
                tenant_id,
                recipient_role,
            )?))
        };
        // Final atomic local pair check and event construction share this lock.
        // No await follows. A later lease change still requires fresh eligibility
        // before starting a producer; this is no lifetime/current-authority pin.
        let lease = self.lease.lock().expect("the lease lock is not poisoned");
        let captured = request.as_parts();
        if !lease.as_ref().is_some_and(|current| {
            current.epoch == captured.lease_epoch
                && current.token == captured.fencing_token
                && current.handshake_version == handshake_version
        }) {
            return Err(MailboxExchangeError::SessionChanged);
        }
        Ok(match decoded {
            Decoded::Original(original) => {
                PreparedMailboxExchange::Original(MailboxOriginalReceive {
                    original,
                    node_id: self.node_id.clone(),
                    channel_lease: self.lease.clone(),
                })
            }
            Decoded::Metadata(metadata) => PreparedMailboxExchange::Metadata(metadata),
        })
    }
}

fn decode_metadata(
    request: &MailboxWireRequest,
    bytes: &[u8],
    tenant: TenantId,
    role: AgentRoleId,
) -> Result<MailboxWireMetadata, MailboxExchangeError> {
    let metadata =
        MailboxWireMetadata::from_json_slice(bytes).map_err(MailboxExchangeError::Wire)?;
    request
        .check_metadata_data(&metadata, tenant, role)
        .map_err(MailboxExchangeError::Wire)?;
    Ok(metadata)
}
async fn bounded_response(
    mut response: reqwest::Response,
    maximum: usize,
) -> Result<Vec<u8>, MailboxExchangeError> {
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
        return Err(MailboxExchangeError::InvalidResponseHeaders);
    }
    if response
        .content_length()
        .is_some_and(|length| length > maximum as u64)
    {
        return Err(MailboxExchangeError::ResponseTooLarge { maximum });
    }
    // Fixed capacity avoids allocator doubling beyond the complete allowance.
    // Every received chunk is checked BEFORE growing this owned response buffer.
    let mut bytes = Vec::with_capacity(maximum);
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        if chunk.len() > maximum - bytes.len() {
            return Err(MailboxExchangeError::ResponseTooLarge { maximum });
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
