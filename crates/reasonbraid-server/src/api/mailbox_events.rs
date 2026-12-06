//! Lightweight notices for the caller's durable mailbox.

mod checks;
mod reminders;

use std::{convert::Infallible, sync::Arc, time::Duration};

use axum::{
    extract::{Extension, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{sse::Event, IntoResponse, Sse},
    Json,
};
use futures_util::{stream, StreamExt};
use reasonbraid_core::UtcTimestamp;
use serde::Deserialize;
use serde_json::json;
use sqlx::{
    postgres::{PgListener, PgPoolOptions},
    PgPool,
};
use tokio::{
    sync::{broadcast, watch, OnceCell, OwnedSemaphorePermit, Semaphore},
    task::JoinHandle,
};
use uuid::Uuid;

use crate::app::MailboxReminderAge;

use super::{
    mailbox_owner, mailbox_peers::OnlinePeer, mailbox_receipts::receives_read_receipts,
    resolve_principal, ApiState, ControlApiError,
};

const CHANNEL: &str = "rb_mailbox_changed";
const RECEIPT_CHANNEL: &str = "rb_mailbox_read_receipt";
const PEER_NAME_CHANNEL: &str = "rb_peer_name_changed";
const HEARTBEAT: Duration = Duration::from_secs(10);
const MAX_SUBSCRIPTIONS: usize = 128;

#[derive(Clone)]
enum Notice {
    MailFor(String),
    ReadReceipt(ReadReceiptNotice),
    PeerNameChanged(PeerNameNotice),
    SubscriptionCheck {
        connection_id: Uuid,
        check_id: Uuid,
    },
    UnreadReminder {
        connection_id: Uuid,
        unopened_before: UtcTimestamp,
    },
    Resync,
}

#[derive(Clone, Deserialize)]
struct ReadReceiptNotice {
    sender_role: String,
    message_id: String,
    opened_at: UtcTimestamp,
}

#[derive(Clone, Deserialize)]
struct PeerNameNotice {
    tenant_id: String,
    role_id: String,
    profile_version: i32,
}

impl ReadReceiptNotice {
    fn event(&self) -> Event {
        Event::default().event("read_receipt").data(
            json!({
                "message_id": self.message_id,
                "opened_at": self.opened_at.to_rfc3339(),
            })
            .to_string(),
        )
    }
}

impl PeerNameNotice {
    fn event(&self) -> Event {
        Event::default().event("peer_name_changed").data(
            json!({
                "role_id": self.role_id,
                "profile_version": self.profile_version,
            })
            .to_string(),
        )
    }
}

pub(super) struct Hub {
    notices: broadcast::Sender<Notice>,
    relay: OnceCell<JoinHandle<()>>,
    subscriptions: Arc<Semaphore>,
    checks: checks::Registry,
    reminders: reminders::Schedule,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            notices: broadcast::channel(256).0,
            relay: OnceCell::new(),
            subscriptions: Arc::new(Semaphore::new(MAX_SUBSCRIPTIONS)),
            checks: checks::Registry::default(),
            reminders: reminders::Schedule::default(),
        }
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        if let Some(relay) = self.relay.get() {
            relay.abort();
        }
    }
}

impl Hub {
    async fn subscribe(&self, pool: &PgPool) -> Result<broadcast::Receiver<Notice>, sqlx::Error> {
        let receiver = self.notices.subscribe();
        self.relay
            .get_or_try_init(|| async {
                let listener = listen(pool).await?;
                Ok::<_, sqlx::Error>(tokio::spawn(relay(
                    listener,
                    pool.clone(),
                    self.notices.clone(),
                )))
            })
            .await?;
        Ok(receiver)
    }
}

async fn listen(pool: &PgPool) -> Result<PgListener, sqlx::Error> {
    // Keep the persistent listener out of the request pool.
    let listener_pool = PgPoolOptions::new()
        .max_connections(1)
        .max_lifetime(None)
        .connect_with(pool.connect_options().as_ref().clone())
        .await?;
    let mut listener = PgListener::connect_with(&listener_pool).await?;
    listener.listen(CHANNEL).await?;
    listener.listen(RECEIPT_CHANNEL).await?;
    listener.listen(PEER_NAME_CHANNEL).await?;
    Ok(listener)
}

async fn relay(mut listener: PgListener, pool: PgPool, notices: broadcast::Sender<Notice>) {
    loop {
        let notification = tokio::select! {
            _ = pool.close_event() => return,
            notification = listener.try_recv() => notification,
        };
        let notice = match notification {
            Ok(Some(notification)) => {
                let payload = notification.payload();
                match notification.channel() {
                    CHANNEL => Ok(Notice::MailFor(payload.to_owned())),
                    RECEIPT_CHANNEL => serde_json::from_str(payload).map(Notice::ReadReceipt),
                    PEER_NAME_CHANNEL => serde_json::from_str(payload).map(Notice::PeerNameChanged),
                    _ => continue,
                }
                .unwrap_or_else(|_| {
                    eprintln!("mailbox events: invalid notice; requesting catch-up");
                    Notice::Resync
                })
            }
            Ok(None) => Notice::Resync,
            Err(sqlx::Error::PoolClosed) => return,
            Err(_) => {
                drop(listener);
                // LISTEN observes future commits. Ask subscribers to catch up
                // with current state in case a notice was lost while reconnecting.
                listener = loop {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    match listen(&pool).await {
                        Ok(listener) => break listener,
                        Err(sqlx::Error::PoolClosed) => return,
                        Err(_) => continue,
                    }
                };
                Notice::Resync
            }
        };
        let _ = notices.send(notice);
    }
}

struct Subscription {
    tenant: String,
    role: String,
    pool: PgPool,
    notices: broadcast::Receiver<Notice>,
    stopping: Option<watch::Receiver<bool>>,
    heartbeat: tokio::time::Interval,
    checks: Option<checks::Subscription>,
    _online: OnlinePeer,
    _permit: OwnedSemaphorePermit,
}

async fn stopping(status: &mut Option<watch::Receiver<bool>>) {
    if let Some(status) = status {
        let _ = status.wait_for(|stopping| *stopping).await;
    } else {
        std::future::pending::<()>().await;
    }
}

async fn next_event(mut subscription: Subscription) -> Option<(Event, Option<Subscription>)> {
    loop {
        let (next, read_receipt) = tokio::select! {
            biased;
            _ = stopping(&mut subscription.stopping) => {
                return Some((event("server_stopping"), None));
            }
            _ = subscription.heartbeat.tick() => (event("heartbeat"), false),
            notice = subscription.notices.recv() => {
                match notice {
                    Ok(Notice::MailFor(role)) if role == subscription.role => (event("mailbox_changed"), false),
                    Ok(Notice::ReadReceipt(receipt)) if receipt.sender_role == subscription.role => {
                        (receipt.event(), true)
                    }
                    Ok(Notice::PeerNameChanged(peer)) if peer.tenant_id == subscription.tenant => {
                        (peer.event(), false)
                    }
                    Ok(Notice::SubscriptionCheck { connection_id, check_id })
                        if subscription.checks.as_ref().is_some_and(|check| {
                            check.id == connection_id && check.has_pending(check_id)
                        }) => {
                            let data = json!({"check_id": check_id.to_string()});
                            (Event::default().event("subscription_check").data(data.to_string()), false)
                        }
                    Ok(Notice::UnreadReminder { connection_id, unopened_before })
                        if subscription.checks.as_ref().is_some_and(|check| check.id == connection_id) => {
                            let data = json!({"unopened_before": unopened_before});
                            (Event::default().event("unread_reminder").data(data.to_string()), false)
                        }
                    Ok(Notice::MailFor(_) | Notice::ReadReceipt(_) | Notice::PeerNameChanged(_)
                        | Notice::SubscriptionCheck { .. } | Notice::UnreadReminder { .. }) => continue,
                    Ok(Notice::Resync) | Err(broadcast::error::RecvError::Lagged(_)) => {
                        // Keep the event name used by older inbox clients.
                        (Event::default().event("mailbox_changed").data(r#"{"resync":true}"#), false)
                    }
                    Err(broadcast::error::RecvError::Closed) => return None,
                }
            }
        };
        let mut connection = subscription.pool.acquire().await.ok()?;
        if crate::authority::role_retired(&mut connection, &subscription.role)
            .await
            .ok()?
        {
            return None;
        }
        // Check the current choice for a receipt already queued by the relay.
        if read_receipt
            && !receives_read_receipts(&mut connection, &subscription.tenant, &subscription.role)
                .await
                .ok()?
        {
            continue;
        }
        return Some((next, Some(subscription)));
    }
}

fn event(name: &str) -> Event {
    Event::default().event(name).data("{}")
}

#[derive(Deserialize)]
pub(super) struct SubscriptionOptions {
    #[serde(default)]
    subscription_checks: bool,
}

pub(super) async fn subscribe(
    State(state): State<Arc<ApiState>>,
    Query(options): Query<SubscriptionOptions>,
    headers: HeaderMap,
    status: Option<Extension<watch::Receiver<bool>>>,
    reminder_age: Option<Extension<MailboxReminderAge>>,
) -> Result<impl IntoResponse, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let permit = state
        .mailbox_events
        .subscriptions
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            ControlApiError::quota_exceeded(
                "All mailbox event connections are in use. Try again shortly.",
            )
        })?;
    let notices = state.mailbox_events.subscribe(&state.pool).await?;
    let role = principal.id_string();
    let online = state.mailbox_peers.connect(tenant.clone(), &role)?;
    let checks = options
        .subscription_checks
        .then(|| state.mailbox_events.checks.subscribe(&tenant, &role))
        .transpose()?;
    if checks.is_some() {
        state.mailbox_events.reminders.start(
            &state.pool,
            &state.mailbox_events.checks,
            &state.mailbox_events.notices,
            reminder_age.map(|Extension(age)| age).unwrap_or_default(),
        );
    }
    let now = tokio::time::Instant::now();
    let mut heartbeat = tokio::time::interval_at(now + HEARTBEAT, HEARTBEAT);
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let subscription = Subscription {
        tenant,
        role,
        pool: state.pool.clone(),
        notices,
        stopping: status.map(|Extension(status)| status),
        heartbeat,
        checks,
        _online: online,
        _permit: permit,
    };
    let events = stream::once(async { event("ready") })
        .chain(stream::unfold(Some(subscription), |subscription| async {
            next_event(subscription?).await
        }))
        .map(Ok::<_, Infallible>);
    Ok(([(header::CACHE_CONTROL, "no-store")], Sse::new(events)))
}

pub(super) async fn start_subscription_check(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let hub = &state.mailbox_events;
    let status = match start_check(&hub.checks, &hub.notices, &tenant, &principal.id_string())? {
        checks::Start::Unavailable => checks::Outcome::Unavailable,
        checks::Start::Busy => checks::Outcome::Busy,
        checks::Start::Pending(check) => check.wait().await,
    };
    Ok(Json(json!({"status": status})))
}

fn start_check(
    registry: &checks::Registry,
    notices: &broadcast::Sender<Notice>,
    tenant: &str,
    role: &str,
) -> Result<checks::Start, ControlApiError> {
    let start = registry.start(tenant, role)?;
    if let checks::Start::Pending(check) = &start {
        let notice = Notice::SubscriptionCheck {
            connection_id: check.connection,
            check_id: check.id,
        };
        if notices.send(notice).is_err() {
            return Ok(checks::Start::Unavailable);
        }
    }
    Ok(start)
}

pub(super) async fn answer_subscription_check(
    State(state): State<Arc<ApiState>>,
    Path(check_id): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let missing = || ControlApiError::not_found("No current subscription check for this role.");
    let check_id = Uuid::parse_str(&check_id).map_err(|_| missing())?;
    if state
        .mailbox_events
        .checks
        .answer(&tenant, &principal.id_string(), check_id)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(missing())
    }
}
