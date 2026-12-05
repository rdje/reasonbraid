//! Bounded thread DATA for the actual signed9 Role; never execution authority.
use super::{MailboxCallerError, NodeChannelState};
use crate::{
    api::thread_events::{read_bounded_events, BoundedEvents},
    authority::{self, transaction::GuardError, AuthorizationOutcome, CommandAuthz},
};
use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use futures_util::StreamExt;
use reasonbraid_core::{
    actor_handle_for_subject, GrantAction, GrantSubject, ResourceTarget, ThreadId,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    io::Write,
    sync::Arc,
    time::{Duration, Instant},
};

const MAX_REQUEST: usize = 2048;
const MAX_RESPONSE: usize = 32768;

pub(super) fn router(state: Arc<NodeChannelState>) -> Router {
    Router::new()
        .route("/v1/nodes/thread-context", post(handle))
        .with_state(state)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ContextRequest {
    version: u32,
    channel_version: u32,
    node_id: String,
    fencing_token: String,
    lease_epoch: i64,
    thread_id: ThreadId,
}

struct HttpError(StatusCode, &'static str);
impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({"code":self.1,"message":"thread context unavailable"})),
        )
            .into_response()
    }
}
enum Error {
    Caller(MailboxCallerError),
}
impl From<MailboxCallerError> for Error {
    fn from(error: MailboxCallerError) -> Self {
        Self::Caller(error)
    }
}
impl From<GuardError> for Error {
    fn from(error: GuardError) -> Self {
        Self::Caller(error.into())
    }
}
impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::from(GuardError::Storage(error))
    }
}
impl From<Error> for HttpError {
    fn from(error: Error) -> Self {
        match error {
            Error::Caller(MailboxCallerError::Ineligible) => {
                Self(StatusCode::UNAUTHORIZED, "unauthorized")
            }
            Error::Caller(MailboxCallerError::Guard(
                GuardError::Commit(_) | GuardError::CommitDeadline,
            )) => Self(
                StatusCode::INTERNAL_SERVER_ERROR,
                "commit_outcome_unconfirmed",
            ),
            Error::Caller(_) => Self(StatusCode::INTERNAL_SERVER_ERROR, "dependency_unavailable"),
        }
    }
}

async fn handle(
    State(state): State<Arc<NodeChannelState>>,
    request: Request,
) -> Result<Response, HttpError> {
    let deadline = Instant::now() + Duration::from_secs(15);
    tokio::time::timeout_at(
        tokio::time::Instant::from_std(deadline),
        read(state, request, deadline),
    )
    .await
    .map_err(|_| HttpError(StatusCode::REQUEST_TIMEOUT, "context_timeout"))?
}

async fn read(
    state: Arc<NodeChannelState>,
    request: Request,
    deadline: Instant,
) -> Result<Response, HttpError> {
    let invalid = || HttpError(StatusCode::BAD_REQUEST, "invalid_context_request");
    if request.uri().query().is_some() {
        return Err(invalid());
    }
    let headers = request.headers();
    if !headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"))
        || headers
            .get(header::CONTENT_ENCODING)
            .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
    {
        return Err(HttpError(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "invalid_context_request",
        ));
    }
    if let Some(length) = headers.get(header::CONTENT_LENGTH) {
        let length = length
            .to_str()
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or_else(invalid)?;
        if length > MAX_REQUEST as u64 {
            return Err(HttpError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "context_too_large",
            ));
        }
    }
    let mut bytes = Vec::new();
    let mut stream = request.into_body().into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| invalid())?;
        if chunk.len() > MAX_REQUEST - bytes.len() {
            return Err(HttpError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "context_too_large",
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    let request: ContextRequest = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if request.version != 1
        || request.channel_version != 9
        || request.node_id.is_empty()
        || request.node_id.len() > 128
        || request.fencing_token.is_empty()
        || request.fencing_token.len() > 512
        || request.lease_epoch <= 0
    {
        return Err(invalid());
    }
    let thread = request.thread_id;
    let result = state
        .with_mailbox_caller_before(
            &request.node_id,
            &request.fencing_token,
            request.lease_epoch,
            deadline,
            move |mut caller| {
                Box::pin(async move {
                    let tenant = caller.route().tenant_id();
                    let principal = GrantSubject::Role(caller.route().role_id());
                    let at = caller.revalidate().await?;
                    let authz = CommandAuthz {
                        actor: actor_handle_for_subject(&principal),
                        principal: principal.clone(),
                        delegation: None,
                        action: GrantAction::ThreadInspect,
                        target: ResourceTarget::Thread {
                            tenant_id: tenant,
                            thread_id: thread,
                        },
                    };
                    if let AuthorizationOutcome::Denied { .. } =
                        authority::authorize_in_tx(&mut **caller.transaction()?, &authz, at.into())
                            .await?
                    {
                        // Commit the genuine denial audit through the owning runner.
                        return Ok::<_, Error>(Err(HttpError(
                            StatusCode::FORBIDDEN,
                            "inspection_denied",
                        )));
                    }
                    let events = read_bounded_events(
                        &mut **caller.transaction()?,
                        tenant,
                        thread,
                        &principal.id_string(),
                    )
                    .await?;
                    Ok(match events {
                        BoundedEvents::Hidden => {
                            Err(HttpError(StatusCode::NOT_FOUND, "scope_hidden"))
                        }
                        BoundedEvents::TooLarge => Err(HttpError(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            "context_too_large",
                        )),
                        BoundedEvents::Page(page) => Ok((page, principal.id_string())),
                    })
                })
            },
        )
        .await
        .map_err(HttpError::from)??;
    // Bound serialization itself, including escaping and envelope metadata.
    let mut output = LimitedOutput(Vec::new());
    serde_json::to_writer(
        &mut output,
        &json!({
            "version":1,"channel_version":9,"node_id":request.node_id,
            "lease_epoch":request.lease_epoch,"reader_id":result.1,
            "page":result.0,
        }),
    )
    .map_err(|_| HttpError(StatusCode::PAYLOAD_TOO_LARGE, "context_too_large"))?;
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        output.0,
    )
        .into_response())
}

struct LimitedOutput(Vec<u8>);
impl Write for LimitedOutput {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > MAX_RESPONSE - self.0.len() {
            return Err(std::io::Error::other("context response exceeds bound"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
