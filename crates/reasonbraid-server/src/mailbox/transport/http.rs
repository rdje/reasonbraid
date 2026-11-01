//! Unmounted prepared transport. Production node_router intentionally omits it.
use super::{codec, Error};
use crate::{
    authority::transaction::GuardError, mailbox::claim, MailboxCallerError, NodeChannelState,
};
use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use futures_util::StreamExt;
use serde_json::json;
use std::{sync::Arc, time::Duration};

pub(crate) const PATH: &str = "/v1/nodes/mailbox";
const BODY_DEADLINE: Duration = Duration::from_secs(15);

/// Prepared fixture/integration constructor only. No production registration,
/// protocol negotiation, credential issuance or opt-in is performed here.
pub(crate) fn prepared_router(state: Arc<NodeChannelState>) -> Router {
    Router::new().route(PATH, post(handle)).with_state(state)
}
struct HttpError {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
}
impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({"code":self.code,"message":self.message})),
        )
            .into_response()
    }
}
fn invalid(status: StatusCode) -> HttpError {
    HttpError {
        status,
        code: "invalid_command",
        message: "invalid bounded mailbox JSON request",
    }
}
fn dependency() -> HttpError {
    HttpError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        code: "dependency_unavailable",
        message: "mailbox response unavailable; reconcile the original identifiers",
    }
}
fn conflict() -> HttpError {
    HttpError {
        status: StatusCode::CONFLICT,
        code: "invalid_transition",
        message: "original mailbox state requires inspection",
    }
}
fn guard(error: GuardError) -> HttpError {
    match error {
        GuardError::Commit(_) | GuardError::CommitDeadline => HttpError {
            status:StatusCode::INTERNAL_SERVER_ERROR,code:"commit_outcome_unconfirmed",
            message:"transaction outcome is unconfirmed; reconcile the original identifiers before retrying" },
        GuardError::InvalidGuards | GuardError::InvalidLimits | GuardError::ScopeMismatch
        | GuardError::Storage(_) | GuardError::Deadline => dependency(),
    }
}
fn caller(error: MailboxCallerError) -> HttpError {
    match error {
        MailboxCallerError::Guard(error) => guard(error),
        MailboxCallerError::Ineligible => HttpError {
            status: StatusCode::UNAUTHORIZED,
            code: "unauthorized",
            message: "a current local mailbox session is required",
        },
    }
}
fn claim(error: claim::Error) -> HttpError {
    match error {
        claim::Error::Caller(error) => caller(error),
        claim::Error::AuthorizationChanged => HttpError {
            status: StatusCode::FORBIDDEN,
            code: "unauthorized",
            message: "current mailbox authority is required",
        },
        claim::Error::Conflict
        | claim::Error::Incomplete
        | claim::Error::NonEmpty
        | claim::Error::Offered
        | claim::Error::CursorScope
        | claim::Error::AdmissionRace
        | claim::Error::WindowClosed => conflict(),
    }
}
fn service(error: Error) -> HttpError {
    use crate::mailbox::settlement::report::{self, guarded::Error as R};
    match error {
        Error::Claim(error) => claim(error),
        Error::Codec(_) | Error::IncompleteMetadata => dependency(),
        Error::Report(error) => match error {
            R::Caller(error) => caller(error),
            R::History(error) => claim(error),
            R::Incomplete | R::RollbackRequired => conflict(),
            R::Completion(error) => match *error {
                report::completion::Error::Guard(error) => guard(error),
                report::completion::Error::CallerBinding
                | report::completion::Error::RollbackRequired => conflict(),
                report::completion::Error::Storage(_)
                | report::completion::Error::Send(_)
                | report::completion::Error::Publication(_) => dependency(),
            },
            R::Correction(error) => match *error {
                report::correction::Error::Guard(error) => guard(error),
                report::correction::Error::RollbackRequired => conflict(),
                report::correction::Error::Storage(_)
                | report::correction::Error::Send(_)
                | report::correction::Error::Source(_) => dependency(),
            },
        },
    }
}
/// Fixed mapping also used by selected typed-error controls. Never formats or
/// serializes a driver/source error, participant value or credential.
pub(crate) fn error_response(error: Error) -> Response {
    service(error).into_response()
}

async fn bounded_body(body: Body) -> Result<Vec<u8>, HttpError> {
    let mut stream = body.into_data_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| invalid(StatusCode::BAD_REQUEST))?;
        if chunk.len() > codec::MAX_REQUEST_JSON_BYTES - bytes.len() {
            return Err(invalid(StatusCode::PAYLOAD_TOO_LARGE));
        }
        // Check the remaining finite allowance BEFORE growing the owned buffer.
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
async fn handle(
    State(state): State<Arc<NodeChannelState>>,
    request: Request,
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
    if !json {
        return Err(invalid(StatusCode::UNSUPPORTED_MEDIA_TYPE));
    }
    if headers
        .get(header::CONTENT_ENCODING)
        .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
    {
        return Err(invalid(StatusCode::UNSUPPORTED_MEDIA_TYPE));
    }
    if let Some(length) = headers.get(header::CONTENT_LENGTH) {
        let length = length
            .to_str()
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or_else(|| invalid(StatusCode::BAD_REQUEST))?;
        if length > codec::MAX_REQUEST_JSON_BYTES as u64 {
            return Err(invalid(StatusCode::PAYLOAD_TOO_LARGE));
        }
    }
    let bytes = tokio::time::timeout(BODY_DEADLINE, bounded_body(request.into_body()))
        .await
        .map_err(|_| invalid(StatusCode::REQUEST_TIMEOUT))??;
    let request = codec::Request::from_json_slice(&bytes).map_err(|error| match error {
        codec::Error::TooLarge { .. } => invalid(StatusCode::PAYLOAD_TOO_LARGE),
        codec::Error::UnsupportedVersion => HttpError {
            status: StatusCode::BAD_REQUEST,
            code: "protocol_incompatible",
            message: "mailbox request requires prepared channel9",
        },
        codec::Error::InvalidData { .. } | codec::Error::InvalidContext => {
            invalid(StatusCode::BAD_REQUEST)
        }
    })?;
    match super::dispatch(&state, request).await {
        Ok(bytes) => Ok((
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json")],
            bytes,
        )
            .into_response()),
        Err(error) => Ok(error_response(error)),
    }
}
