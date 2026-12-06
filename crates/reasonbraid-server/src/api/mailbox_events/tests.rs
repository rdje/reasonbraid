use std::{sync::Arc, time::Duration};

use axum::{
    body::BodyDataStream,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue},
    response::IntoResponse,
};
use futures_util::StreamExt;
use reasonbraid_core::{AgentRoleId, TenantId};
use serde_json::json;
use sqlx::PgConnection;

use super::{subscribe, ApiState, SubscriptionOptions, CHANNEL, PEER_NAME_CHANNEL};
use crate::{pg_test_support, PRINCIPAL_HEADER};

async fn next_frame(events: &mut BodyDataStream) -> String {
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let frame = events.next().await.expect("open stream").unwrap();
            let frame = std::str::from_utf8(&frame).unwrap();
            if !frame.starts_with("event: heartbeat\n") {
                return frame.to_owned();
            }
        }
    })
    .await
    .expect("a mailbox event")
}

async fn open_events(state: &Arc<ApiState>, role: &str) -> BodyDataStream {
    let mut headers = HeaderMap::new();
    headers.insert(PRINCIPAL_HEADER, HeaderValue::from_str(role).unwrap());
    let mut events = subscribe(
        State(state.clone()),
        Query(SubscriptionOptions {
            subscription_checks: false,
        }),
        headers,
        None,
        None,
    )
    .await
    .unwrap()
    .into_response()
    .into_body()
    .into_data_stream();
    assert_eq!(next_frame(&mut events).await, "event: ready\ndata: {}\n\n");
    events
}

async fn notify(conn: &mut PgConnection, channel: &str, payload: &str) {
    sqlx::query("SELECT pg_notify($1, $2)")
        .bind(channel)
        .bind(payload)
        .execute(conn)
        .await
        .unwrap();
}

#[tokio::test]
async fn unrelated_mail_keeps_a_slow_subscription_quiet_and_listener_loss_catches_up() {
    let Some(pool) = pg_test_support::pool().await else {
        return;
    };
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let tenant = TenantId::new().to_string();
    let observer_tenant = TenantId::new().to_string();
    let quiet_role = AgentRoleId::new().to_string();
    let busy_role = AgentRoleId::new().to_string();
    let observer_role = AgentRoleId::new().to_string();
    sqlx::query("INSERT INTO tenants (tenant_id) VALUES ($1), ($2)")
        .bind(&tenant)
        .bind(&observer_tenant)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO agent_roles (role_id, tenant_id, name) \
         VALUES ($1, $4, 'quiet'), ($2, $4, 'busy'), ($3, $5, 'observer')",
    )
    .bind(&quiet_role)
    .bind(&busy_role)
    .bind(&observer_role)
    .bind(&tenant)
    .bind(&observer_tenant)
    .execute(&pool)
    .await
    .unwrap();

    let state = Arc::new(ApiState::new(pool.clone()));
    let mut quiet = open_events(&state, &quiet_role).await;
    let mut busy = open_events(&state, &busy_role).await;
    let mut observer = open_events(&state, &observer_role).await;
    let mut conn = pool.acquire().await.unwrap();
    // Each autocommit NOTIFY is distinct. The observer's following marker
    // proves that the relay handled the entire burst before we poll the slow bodies.
    for _ in 0..300 {
        notify(&mut conn, CHANNEL, &busy_role).await;
    }
    let marker = json!({
        "tenant_id": observer_tenant,
        "role_id": observer_role,
        "profile_version": 42,
    });
    notify(&mut conn, PEER_NAME_CHANNEL, &marker.to_string()).await;
    let resync = "event: mailbox_changed\ndata: {\"resync\":true}\n\n";
    let mut observer_resynced = false;
    loop {
        let observed = next_frame(&mut observer).await;
        if observed.starts_with("event: peer_name_changed\n") {
            assert!(observed.contains("\"profile_version\":42"));
            break;
        }
        assert_eq!(observed, resync, "the observer awaits the marker");
        observer_resynced = true;
    }

    notify(&mut conn, CHANNEL, &quiet_role).await;
    assert_eq!(
        next_frame(&mut quiet).await,
        "event: mailbox_changed\ndata: {}\n\n",
        "the quiet role's first notice is for its own mail"
    );
    assert!(!observer_resynced, "the observer had no relevant backlog");
    assert_eq!(
        next_frame(&mut busy).await,
        resync,
        "the busy stream missed its own notices"
    );

    // The test runner owns this database and the exact LISTEN connection.
    let pids: Vec<i32> = sqlx::query_scalar(
        "SELECT pid FROM pg_stat_activity WHERE datname = current_database() \
         AND query LIKE 'LISTEN %' AND query LIKE $1 AND state = 'idle'",
    )
    .bind(format!("%{PEER_NAME_CHANNEL}%"))
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    assert_eq!(pids.len(), 1, "the fixture's relay listener");
    let terminated: bool = sqlx::query_scalar("SELECT pg_terminate_backend($1)")
        .bind(pids[0])
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert!(terminated);
    assert_eq!(
        next_frame(&mut quiet).await,
        resync,
        "a database listener gap still requests catch-up"
    );
    assert_eq!(next_frame(&mut observer).await, resync);
}
