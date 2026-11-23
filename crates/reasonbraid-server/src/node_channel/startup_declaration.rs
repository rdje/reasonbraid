//! Read-only comparison of a signed9 node's actual current startup declaration.
use super::{MailboxCallerError, NodeChannelState};
use crate::authority::transaction::GuardError;
use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use futures_util::StreamExt;
use reasonbraid_core::AgentIncarnationId;
use serde::Deserialize;
use serde_json::{json, value::RawValue, Value};
use sha2::{Digest, Sha256};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const MAX_REQUEST: usize = 8192;
const MAX_DECLARATION: usize = 4096;
const MAX_RESPONSE: usize = 2048;
const DEADLINE: Duration = Duration::from_secs(15);

pub(super) fn router(state: Arc<NodeChannelState>) -> Router {
    Router::new()
        .route("/v1/nodes/startup-declaration", post(handle))
        .with_state(state)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckRequest {
    version: u32,
    channel_version: u32,
    node_id: String,
    fencing_token: String,
    lease_epoch: i64,
    declaration: Box<RawValue>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    provider: String,
    model: String,
    harness: String,
    config: Value,
}
struct HttpError(StatusCode, &'static str);
impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({"code":self.1,"message":"startup declaration check unavailable"})),
        )
            .into_response()
    }
}
fn invalid(status: StatusCode) -> HttpError {
    HttpError(status, "invalid_declaration")
}
enum Error {
    Caller(MailboxCallerError),
    Missing,
    Corrupt,
    UnrepresentableInput,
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
        if crate::api::unrepresentable_input(&error) {
            Self::UnrepresentableInput
        } else {
            Self::from(GuardError::Storage(error))
        }
    }
}
impl From<Error> for HttpError {
    fn from(error: Error) -> Self {
        match error {
            Error::UnrepresentableInput => Self(StatusCode::BAD_REQUEST, "unrepresentable_input"),
            Error::Missing => Self(StatusCode::NOT_FOUND, "declaration_unavailable"),
            Error::Caller(MailboxCallerError::Ineligible) => {
                Self(StatusCode::UNAUTHORIZED, "unauthorized")
            }
            Error::Caller(MailboxCallerError::Guard(
                GuardError::Commit(_) | GuardError::CommitDeadline,
            )) => Self(
                StatusCode::INTERNAL_SERVER_ERROR,
                "commit_outcome_unconfirmed",
            ),
            Error::Corrupt | Error::Caller(_) => {
                Self(StatusCode::INTERNAL_SERVER_ERROR, "dependency_unavailable")
            }
        }
    }
}
async fn handle(
    State(state): State<Arc<NodeChannelState>>,
    request: Request,
) -> Result<Response, HttpError> {
    // One deadline covers bounded body collection, routing, lock waits and commit.
    let deadline = Instant::now() + DEADLINE;
    tokio::time::timeout_at(
        tokio::time::Instant::from_std(deadline),
        check(state, request, deadline),
    )
    .await
    .map_err(|_| invalid(StatusCode::REQUEST_TIMEOUT))?
}
async fn check(
    state: Arc<NodeChannelState>,
    request: Request,
    deadline: Instant,
) -> Result<Response, HttpError> {
    if request.uri().query().is_some() {
        return Err(invalid(StatusCode::BAD_REQUEST));
    }
    let headers = request.headers();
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
        return Err(invalid(StatusCode::UNSUPPORTED_MEDIA_TYPE));
    }
    if let Some(length) = headers.get(header::CONTENT_LENGTH) {
        let n = length
            .to_str()
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or_else(|| invalid(StatusCode::BAD_REQUEST))?;
        if n > MAX_REQUEST as u64 {
            return Err(invalid(StatusCode::PAYLOAD_TOO_LARGE));
        }
    }
    let mut bytes = Vec::new();
    let mut stream = request.into_body().into_data_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| invalid(StatusCode::BAD_REQUEST))?;
        if chunk.len() > MAX_REQUEST - bytes.len() {
            return Err(invalid(StatusCode::PAYLOAD_TOO_LARGE));
        }
        bytes.extend_from_slice(&chunk);
    }
    let request: CheckRequest =
        serde_json::from_slice(&bytes).map_err(|_| invalid(StatusCode::BAD_REQUEST))?;
    if request.version != 1
        || request.channel_version != 9
        || request.node_id.is_empty()
        || request.node_id.len() > 128
        || request.fencing_token.is_empty()
        || request.fencing_token.len() > 512
        || request.lease_epoch <= 0
    {
        return Err(invalid(StatusCode::BAD_REQUEST));
    }
    if request.declaration.get().len() > MAX_DECLARATION {
        return Err(invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    let declaration: Declaration = serde_json::from_str(request.declaration.get())
        .map_err(|_| invalid(StatusCode::BAD_REQUEST))?;
    if [
        &declaration.provider,
        &declaration.model,
        &declaration.harness,
    ]
    .iter()
    .any(|v| v.trim().is_empty() || v.len() > 256 || v.contains('\0'))
        || !declaration.config.is_object()
    {
        return Err(invalid(StatusCode::BAD_REQUEST));
    }
    let digest = format!("{:x}", Sha256::digest(request.declaration.get().as_bytes()));
    let (incarnation_id, matched) = state
        .with_mailbox_caller_before(
            &request.node_id,
            &request.fencing_token,
            request.lease_epoch,
            deadline,
            move |mut caller| {
                Box::pin(async move {
                    let tenant = caller.route().tenant_id().to_string();
                    let role = caller.route().role_id().to_string();
                    let node = caller.route().node_id().to_owned();
                    // Do not load stored config or choose a newest row from ambiguous
                    // history. Both the exact selection and current-incarnation census
                    // belong to this same guarded transaction and advancing DB clock.
                    let rows: Vec<(String, bool, bool)> = sqlx::query_as(
                        "SELECT incarnation_id, valid_from <= clock_timestamp(),
                   coalesce(provider=$4 AND model=$5 AND harness=$6 AND config=$7, false)
                 FROM incarnations WHERE tenant_id=$1 AND role_id=$2 AND node_id=$3
                   AND valid_to IS NULL LIMIT 2",
                    )
                    .bind(tenant)
                    .bind(role)
                    .bind(node)
                    .bind(declaration.provider)
                    .bind(declaration.model)
                    .bind(declaration.harness)
                    .bind(declaration.config)
                    .fetch_all(&mut **caller.transaction()?)
                    .await?;
                    match rows.as_slice() {
                        [] => Err(Error::Missing),
                        [(id, true, matched)] => Ok((
                            id.parse::<AgentIncarnationId>()
                                .map_err(|_| Error::Corrupt)?,
                            *matched,
                        )),
                        _ => Err(Error::Corrupt),
                    }
                })
            },
        )
        .await
        .map_err(HttpError::from)?;
    let bytes = serde_json::to_vec(&json!({
        "version":1,"channel_version":9,"node_id":request.node_id,
        "lease_epoch":request.lease_epoch,"incarnation_id":incarnation_id,
        "matched":matched,"declaration_sha256":digest,
    }))
    .map_err(|_| HttpError::from(Error::Corrupt))?;
    if bytes.len() > MAX_RESPONSE {
        return Err(HttpError::from(Error::Corrupt));
    }
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        bytes,
    )
        .into_response())
}
