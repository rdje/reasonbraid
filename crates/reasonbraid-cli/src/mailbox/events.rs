use crate::{ApiClient, CliError, PRINCIPAL_HEADER};
use reasonbraid_core::UtcTimestamp;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;
use tokio::time::{sleep, timeout, timeout_at, Instant};
use uuid::Uuid;

const STREAM_IDLE_LIMIT: Duration = Duration::from_secs(30);
const RECONNECT_DELAY: Duration = Duration::from_secs(1);
const STREAM_REQUEST_LIMIT: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_EVENT_BYTES: usize = 8192;
const CHECK_RESPONSE_LIMIT: Duration = Duration::from_secs(2);

enum MailEvent {
    Ready,
    Changed,
    Heartbeat,
    Check,
    UnreadReminder,
    Stopping,
}

#[derive(Clone, Copy)]
pub(super) enum SubscriptionMode {
    Wait(Option<Duration>),
    Continuous,
}

pub(super) enum SubscriptionEvent<'a> {
    Inbox {
        ready: bool,
        messages: &'a [Value],
        has_more: bool,
    },
    UnreadReminder {
        unopened_before: UtcTimestamp,
    },
    Disconnected,
}

#[derive(Deserialize)]
struct UnreadReminder {
    unopened_before: UtcTimestamp,
}

#[derive(Default)]
struct EventFrame {
    size: usize,
    line: Vec<u8>,
    event: Option<MailEvent>,
    data: Option<Vec<u8>>,
}

impl EventFrame {
    // The caller splits each network chunk at LF, including the delimiter.
    // Retain a partial line across chunks, even when CR and LF arrive apart.
    fn accept(&mut self, part: &[u8]) -> Result<Option<(MailEvent, Vec<u8>)>, CliError> {
        self.size += part.len();
        if self.size > MAX_EVENT_BYTES {
            return Err(CliError::Malformed(
                "a mailbox event exceeds the size limit".into(),
            ));
        }
        self.line.extend_from_slice(part);
        let Some(line) = self.line.strip_suffix(b"\n") else {
            return Ok(None);
        };
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let mut complete = None;
        if line.is_empty() {
            complete = self.event.take().zip(self.data.take());
            self.size = 0;
        } else if line == b"data" || line.starts_with(b"data:") {
            let value = line.strip_prefix(b"data:").unwrap_or_default();
            let value = value.strip_prefix(b" ").unwrap_or(value);
            if let Some(data) = &mut self.data {
                data.push(b'\n');
                data.extend_from_slice(value);
            } else {
                self.data = Some(value.to_vec());
            }
        } else if let Some(name) = line.strip_prefix(b"event:") {
            self.event = match name.strip_prefix(b" ").unwrap_or(name) {
                b"ready" => Some(MailEvent::Ready),
                b"mailbox_changed" => Some(MailEvent::Changed),
                b"heartbeat" => Some(MailEvent::Heartbeat),
                b"subscription_check" => Some(MailEvent::Check),
                b"unread_reminder" => Some(MailEvent::UnreadReminder),
                b"server_stopping" => Some(MailEvent::Stopping),
                _ => None,
            };
        } else if line == b"event" {
            self.event = None;
        }
        self.line.clear();
        Ok(complete)
    }
}

pub(super) fn can_reconnect(error: &CliError) -> bool {
    match error {
        CliError::Http(error) => {
            // Reqwest also classifies interrupted HTTP chunks as decode errors.
            // Mailbox payload parsing reports malformed data separately.
            error.is_connect()
                || error.is_timeout()
                || error.is_body()
                || error.is_request()
                || error.is_decode()
        }
        CliError::Server { status, .. } => matches!(status, 429 | 502..=504),
        _ => false,
    }
}

/// A lost stream triggers a fresh subscription, whose `ready` catches up on mail
/// that committed during the gap. A connected stream never polls the inbox.
pub(super) async fn wait_for_mail(
    api: &ApiClient,
    role: &str,
    wait: Option<Duration>,
) -> Result<Option<Value>, CliError> {
    receive_mail(
        api,
        role,
        SubscriptionMode::Wait(wait),
        |event| match event {
            SubscriptionEvent::Inbox { messages, .. } => Ok(!messages.is_empty()),
            SubscriptionEvent::UnreadReminder { .. } | SubscriptionEvent::Disconnected => Ok(false),
        },
    )
    .await
}

/// Observe one saved role's stream. Returning true for an inbox event ends the command.
pub(super) async fn receive_mail(
    api: &ApiClient,
    role: &str,
    mode: SubscriptionMode,
    mut observe: impl FnMut(SubscriptionEvent<'_>) -> Result<bool, CliError>,
) -> Result<Option<Value>, CliError> {
    // Keep an individual request bounded. In an open-ended wait, ending that
    // request simply reconnects. A bounded command decides its deadline first.
    let wait = match mode {
        SubscriptionMode::Wait(wait) => wait,
        SubscriptionMode::Continuous => None,
    };
    let request_limit = wait
        .map(|deadline| deadline.saturating_add(STREAM_IDLE_LIMIT))
        .unwrap_or(STREAM_REQUEST_LIMIT);
    let mut caught_up = false;
    let receive = async {
        loop {
            match listen(
                api,
                role,
                mode,
                request_limit,
                STREAM_IDLE_LIMIT,
                &mut caught_up,
                &mut observe,
            )
            .await
            {
                Ok(Some(page)) => return Ok(Some(page)),
                Ok(None) => (),
                Err(error) if can_reconnect(&error) => (),
                Err(error) => return Err(error),
            }
            caught_up = false;
            observe(SubscriptionEvent::Disconnected)?;
            sleep(RECONNECT_DELAY).await;
        }
    };
    let Some(wait) = wait else {
        return receive.await;
    };
    match timeout(wait, receive).await {
        Ok(result) => result,
        Err(_) if caught_up => Ok(None),
        Err(_) => Err(CliError::usage(format!(
            "Could not check the mailbox before the wait ended. Confirm ReasonBraid is running at {} and try again.",
            api.base,
        ))),
    }
}

async fn listen(
    api: &ApiClient,
    role: &str,
    mode: SubscriptionMode,
    request_limit: Duration,
    idle_limit: Duration,
    caught_up: &mut bool,
    observe: &mut impl FnMut(SubscriptionEvent<'_>) -> Result<bool, CliError>,
) -> Result<Option<Value>, CliError> {
    let request = api
        .http
        .get(format!("{}/v1/messages/events", api.base))
        .header(PRINCIPAL_HEADER, role)
        .header(ACCEPT, "text/event-stream")
        .timeout(request_limit);
    let continuous = matches!(mode, SubscriptionMode::Continuous);
    let request = if continuous {
        request.query(&[("subscription_checks", true)])
    } else {
        request
    };
    let Ok(response) = timeout(idle_limit, request.send()).await else {
        return Ok(None);
    };
    let mut response = response?;
    if response.status() != StatusCode::OK {
        let status = response.status();
        api.response_body(response).await?;
        return Err(CliError::Malformed(format!(
            "the mailbox event stream returned {status}"
        )));
    }
    let content_type = response.headers().get(CONTENT_TYPE);
    if !content_type
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("text/event-stream"))
    {
        return Err(CliError::Malformed(
            "the server did not return a mailbox event stream".into(),
        ));
    }

    let mut frame = EventFrame::default();
    let mut deadline = Instant::now() + idle_limit;
    // Transport bytes can continue after the mailbox event stream stalls.
    while Instant::now() < deadline {
        let Ok(next) = timeout_at(deadline, response.chunk()).await else {
            break;
        };
        let Some(chunk) = next? else { break };
        for part in chunk.split_inclusive(|&byte| byte == b'\n') {
            let Some((event, data)) = frame.accept(part)? else {
                continue;
            };
            match event {
                MailEvent::Stopping => return Ok(None),
                MailEvent::Check if continuous && *caught_up => {
                    answer_check(api, role, &data).await;
                    continue;
                }
                MailEvent::UnreadReminder if continuous && *caught_up => {
                    if let Ok(UnreadReminder { unopened_before }) = serde_json::from_slice(&data) {
                        observe(SubscriptionEvent::UnreadReminder { unopened_before })?;
                    }
                    continue;
                }
                MailEvent::Ready if !*caught_up => (),
                MailEvent::Changed | MailEvent::Heartbeat if *caught_up => (),
                _ => continue,
            }
            deadline = Instant::now() + idle_limit;
            if matches!(event, MailEvent::Heartbeat) {
                continue;
            }

            *caught_up = false;
            let page = if continuous {
                api.mailbox_metadata(role, 20, None).await?
            } else {
                api.mailbox_page("/v1/messages", role, 20, None).await?
            };
            let messages = page["messages"].as_array().ok_or_else(|| {
                CliError::Malformed("the inbox response has no message list".into())
            })?;
            if observe(SubscriptionEvent::Inbox {
                ready: matches!(event, MailEvent::Ready),
                messages,
                has_more: !page["next"].is_null(),
            })? {
                return Ok(Some(page));
            }
            *caught_up = true;
        }
    }
    Ok(None)
}

async fn answer_check(api: &ApiClient, role: &str, data: &[u8]) {
    #[derive(Deserialize)]
    struct Check {
        check_id: String,
    }

    let Ok(check) = serde_json::from_slice::<Check>(data) else {
        return;
    };
    let Ok(id) = Uuid::parse_str(&check.check_id) else {
        return;
    };
    // The requester observes expiry or disconnection separately from mailbox delivery.
    let _ = api
        .http
        .post(format!(
            "{}/v1/messages/events/subscription-checks/{id}",
            api.base
        ))
        .header(PRINCIPAL_HEADER, role)
        .timeout(CHECK_RESPONSE_LIMIT)
        .send()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn mailbox_stream_expires_when_only_transport_activity_continues() {
        use axum::{body::Body, http::header, routing::get, Json, Router};
        use futures_util::stream;

        let events = || async {
            let frames = stream::unfold(0, |index| async move {
                if index != 0 {
                    sleep(Duration::from_millis(250)).await;
                }
                let frame = match index {
                    0 => concat!(
                        "event: mailbox_changed\ndata: {}\n\n",
                        "event: ready\ndata: {}\n\n",
                    ),
                    1..=4 => "event: heartbeat\ndata: {}\n\n",
                    5 => "event: mailbox_changed\ndata: {}\n\n",
                    _ => concat!(
                        ": keepalive\n\n",
                        "event: other\ndata: {}\n\n",
                        "event: ready\ndata: {}\n\n",
                    ),
                };
                Some((Ok::<_, std::io::Error>(frame.as_bytes()), index + 1))
            });
            (
                [(header::CONTENT_TYPE, "text/event-stream")],
                Body::from_stream(frames),
            )
        };
        let router = Router::new()
            .route("/v1/messages/events", get(events))
            .route(
                "/v1/messages/metadata",
                get(|| async { Json(serde_json::json!({"messages": [], "next": null})) }),
            )
            .route(
                "/v1/messages",
                get(|| async { axum::http::StatusCode::INTERNAL_SERVER_ERROR }),
            );
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = ApiClient::new(format!("http://{}", socket.local_addr().unwrap()));
        let server = tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
        let mut caught_up = false;
        let mut inbox_checks = Vec::new();
        let result = timeout(
            Duration::from_secs(5),
            listen(
                &api,
                "fixture-role",
                SubscriptionMode::Continuous,
                Duration::from_secs(10),
                Duration::from_secs(1),
                &mut caught_up,
                &mut |event| {
                    if let SubscriptionEvent::Inbox { ready, .. } = event {
                        inbox_checks.push(ready);
                    }
                    Ok(false)
                },
            ),
        )
        .await;
        server.abort();
        let _ = server.await;
        assert!(result
            .expect("stalled stream should expire")
            .unwrap()
            .is_none());
        assert!(caught_up);
        assert_eq!(inbox_checks, [true, false]);
    }

    #[test]
    fn event_requires_data_and_survives_split_lines() {
        let mut frame = EventFrame::default();
        for part in [
            &b": comment\n"[..],
            b"event: mailbox_",
            b"changed\r",
            b"\n",
            b"data: {}\r\n",
        ] {
            assert!(frame.accept(part).unwrap().is_none());
        }
        assert!(matches!(
            frame.accept(b"\r\n").unwrap(),
            Some((MailEvent::Changed, _))
        ));
        assert!(frame.accept(b"event: mailbox_changed\n").unwrap().is_none());
        assert!(frame.accept(b"\n").unwrap().is_none());
        assert!(frame.accept(&[b'x'; MAX_EVENT_BYTES + 1]).is_err());
    }
}
