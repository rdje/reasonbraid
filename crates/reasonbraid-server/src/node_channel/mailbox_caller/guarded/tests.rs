//! Owned registration rows are fixtures; handshake and guarded runner are real.

use super::*;
use crate::ca::{cert_fingerprint, ensure_server_ca, issue_node_leaf};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use crate::pg_test_support;

#[derive(Debug)]
enum ControlError {
    Caller(MailboxCallerError),
    Domain,
}
impl From<MailboxCallerError> for ControlError {
    fn from(error: MailboxCallerError) -> Self {
        Self::Caller(error)
    }
}
impl From<GuardError> for ControlError {
    fn from(error: GuardError) -> Self {
        Self::Caller(error.into())
    }
}
impl From<sqlx::Error> for ControlError {
    fn from(error: sqlx::Error) -> Self {
        Self::Caller(error.into())
    }
}
async fn enroll(client: &reqwest::Client, base: &str, body: Value) -> Value {
    let response = client
        .post(format!("{base}/v1/enrollments"))
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}
fn handshake(node: &str) -> reasonbraid_node::HandshakeRequest {
    reasonbraid_node::HandshakeRequest {
        channel_version: reasonbraid_node::CHANNEL_VERSION,
        node_id: node.into(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    }
}
async fn registered_session(
    pool: &PgPool,
    base: &str,
    tenant: &str,
    node: &str,
) -> (reasonbraid_node::NodeChannel, String, i64, String) {
    let host = format!("hst_caller_{}", &node[4..]);
    sqlx::query("INSERT INTO hosts(host_id,tenant_id,name) VALUES($1,$2,$3)")
        .bind(&host)
        .bind(tenant)
        .bind(format!("caller-{node}"))
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO nodes(node_id,host_id,tenant_id) VALUES($1,$2,$3)")
        .bind(node)
        .bind(&host)
        .bind(tenant)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO node_keys(node_id,key_fingerprint,key_secret) VALUES($1,$2,'owned-caller-fixture')")
        .bind(node).bind(format!("caller-{node}")).execute(pool).await.unwrap();
    let ca = ensure_server_ca(pool).await.unwrap();
    let leaf = issue_node_leaf(&ca, node, &host).unwrap();
    sqlx::query("INSERT INTO node_certificates(cert_fingerprint,node_id,cert_der,key_der,issued_at,expires_at) VALUES($1,$2,$3,$4,clock_timestamp(),clock_timestamp()+interval '10 minutes')")
        .bind(cert_fingerprint(&leaf.cert_der)).bind(node).bind(&leaf.cert_der).bind(&leaf.key_der)
        .execute(pool).await.unwrap();
    let der = rustls_pki_types::PrivateKeyDer::try_from(leaf.key_der).unwrap();
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let channel =
        reasonbraid_node::NodeChannel::new(base.to_owned(), node.to_owned(), leaf.cert_der, key);
    let issued = channel.handshake(&handshake(node)).await.unwrap();
    (channel, issued.fencing_token, issued.lease_epoch, host)
}
async fn name(pool: &PgPool, host: &str) -> String {
    sqlx::query_scalar("SELECT name FROM hosts WHERE host_id=$1")
        .bind(host)
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn wait_edge(
    pool: &PgPool,
    holder: i32,
    job: &tokio::task::JoinHandle<Result<(), ControlError>>,
) -> i32 {
    tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            assert!(!job.is_finished(), "callback must actually queue on domain row");
            let pid: Option<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%hosts%' LIMIT 1")
                .bind(holder).fetch_optional(pool).await.unwrap();
            if let Some(pid) = pid { return pid; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap()
}
async fn expired(pool: &PgPool, at: UtcTimestamp) {
    let at = crate::db::encode_utc_timestamp(at).expect("valid fixture expiry");
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let past: bool = sqlx::query_scalar("SELECT clock_timestamp()>$1")
                .bind(at)
                .fetch_one(pool)
                .await
                .unwrap();
            if past {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}
fn policy_expiry_wire(until: time::OffsetDateTime) -> String {
    until
        .to_offset(time::UtcOffset::UTC)
        .format(time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:6]Z"
        ))
        .expect("UTC policy fixture date")
}
fn ineligible<T: std::fmt::Debug>(result: Result<T, ControlError>, case: &str) {
    assert!(
        matches!(
            result,
            Err(ControlError::Caller(MailboxCallerError::Ineligible))
        ),
        "{case}: {result:?}"
    );
}

struct Session<'a> {
    node: &'a str,
    token: &'a str,
    epoch: i64,
}

async fn expiry_wait(
    pool: &PgPool,
    state: &Arc<NodeChannelState>,
    session: Session<'_>,
    host: &str,
    waiting_host: &str,
    credential: bool,
) {
    let Session { node, token, epoch } = session;
    let baseline = name(pool, host).await;
    let (at, column) = if credential {
        let at = sqlx::query_scalar("UPDATE node_certificates SET expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING expires_at")
            .bind(node).fetch_one(pool).await.unwrap();
        (at, "expires_at")
    } else {
        let at = sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at")
            .bind(node).fetch_one(pool).await.unwrap();
        (at, "lease_expires_at")
    };
    let mut holder = crate::db::begin(pool).await.unwrap();
    sqlx::query("SELECT host_id FROM hosts WHERE host_id=$1 FOR UPDATE")
        .bind(waiting_host)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let job = {
        let (state, node, token, host, waiting_host) = (
            state.clone(),
            node.to_owned(),
            token.to_owned(),
            host.to_owned(),
            waiting_host.to_owned(),
        );
        tokio::spawn(async move {
            state
                .with_mailbox_caller(&node, &token, epoch, move |mut caller| {
                    Box::pin(async move {
                        let tx = caller.transaction()?;
                        sqlx::query("UPDATE hosts SET name='caller-provisional' WHERE host_id=$1")
                            .bind(host)
                            .execute(&mut **tx)
                            .await?;
                        sqlx::query("SELECT host_id FROM hosts WHERE host_id=$1 FOR UPDATE")
                            .bind(waiting_host)
                            .fetch_one(&mut **tx)
                            .await?;
                        Ok::<(), ControlError>(())
                    })
                })
                .await
        })
    };
    let waiter = wait_edge(pool, holder_pid, &job).await;
    expired(pool, crate::db::decode_utc_timestamp(at, column).unwrap()).await;
    holder.commit().await.unwrap();
    let result = tokio::time::timeout(Duration::from_secs(8), job)
        .await
        .unwrap()
        .unwrap();
    ineligible(
        result,
        if credential {
            "credential expiry after callback wait"
        } else {
            "lease expiry after callback wait"
        },
    );
    assert_eq!(
        name(pool, host).await,
        baseline,
        "entire provisional callback must roll back"
    );
    println!("mailbox caller wait witness: credential={credential} holder={holder_pid} waiter={waiter}, real domain lock crosses actual expiry; whole provisional write rolled back");
}

#[tokio::test]
async fn actual_session_guards_callback_and_rolls_back_after_wait() {
    let Some(pool) = pg_test_support::pool().await else {
        return;
    };
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let ca = Arc::new(ensure_server_ca(&pool).await.unwrap());
    let state = Arc::new(NodeChannelState::new(pool.clone(), ca.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(pool.clone()).merge(crate::node_router(pool.clone(), ca));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let human = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"guarded-mailbox-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let principal = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"guarded-mailbox-local","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let (channel, token, epoch, host) = registered_session(&pool, &base, tenant, role).await;
    let route = state
        .discover_mailbox_route(role, &token, epoch)
        .await
        .unwrap();
    let role_id = route.role_id();
    let tenant_id = route.tenant_id();
    let original_node = role.to_owned();
    let commit_host = host.clone();
    let (at, lease_expires_at) = state
        .with_mailbox_caller(role, &token, epoch, move |mut caller| {
            Box::pin(async move {
                assert_eq!(caller.route().role_id(), role_id);
                assert_eq!(caller.route().tenant_id(), tenant_id);
                assert_eq!(caller.route().node_id(), original_node);
                assert_eq!(
                    caller.route().coordination_scopes(),
                    std::collections::BTreeSet::from([tenant_id])
                );
                let tx = caller.transaction()?;
                sqlx::query(
                    "UPDATE hosts SET name='caller-committed' WHERE host_id=$1 AND tenant_id=$2",
                )
                .bind(commit_host)
                .bind(tenant_id.to_string())
                .execute(&mut **tx)
                .await?;
                caller.revalidate_window().await.map_err(ControlError::from)
            })
        })
        .await
        .unwrap();
    assert_eq!(name(&pool, &host).await, "caller-committed");
    let now: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(at.unix_nanoseconds() <= now.unix_timestamp_nanos());
    assert_eq!(at.unix_nanoseconds() % 1_000, 0);
    assert!(at < lease_expires_at);

    let failed_host = host.clone();
    let failed = state
        .with_mailbox_caller(role, &token, epoch, move |mut caller| {
            Box::pin(async move {
                sqlx::query("UPDATE hosts SET name='domain-rollback' WHERE host_id=$1")
                    .bind(failed_host)
                    .execute(&mut **caller.transaction()?)
                    .await?;
                Err::<(), ControlError>(ControlError::Domain)
            })
        })
        .await;
    assert!(matches!(failed, Err(ControlError::Domain)));
    assert_eq!(name(&pool, &host).await, "caller-committed");
    let failed_host = host.clone();
    let failed = state
        .with_mailbox_caller(role, &token, epoch, move |mut caller| {
            Box::pin(async move {
                let tx = caller.transaction()?;
                sqlx::query("UPDATE hosts SET name='storage-rollback' WHERE host_id=$1")
                    .bind(failed_host)
                    .execute(&mut **tx)
                    .await?;
                sqlx::query("SELECT 1/0").execute(&mut **tx).await?;
                Ok::<(), ControlError>(())
            })
        })
        .await;
    let Err(ControlError::Caller(MailboxCallerError::Guard(GuardError::Storage(error)))) = failed
    else {
        panic!("original storage error lost: {failed:?}")
    };
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some("22012")
    );
    assert_eq!(name(&pool, &host).await, "caller-committed");

    let waiting_host = "hst_mailbox_caller_wait";
    sqlx::query("INSERT INTO hosts(host_id,tenant_id,name) VALUES($1,$2,'caller-wait')")
        .bind(waiting_host)
        .bind(tenant)
        .execute(&pool)
        .await
        .unwrap();
    expiry_wait(
        &pool,
        &state,
        Session {
            node: role,
            token: &token,
            epoch,
        },
        &host,
        waiting_host,
        false,
    )
    .await;
    let fresh = channel.handshake(&handshake(role)).await.unwrap();
    let invoked = Arc::new(AtomicBool::new(false));
    let seen = invoked.clone();
    ineligible(
        state
            .with_mailbox_caller(role, &token, epoch, move |_| {
                Box::pin(async move {
                    seen.store(true, Ordering::SeqCst);
                    Ok::<(), ControlError>(())
                })
            })
            .await,
        "old session",
    );
    assert!(!invoked.load(Ordering::SeqCst));
    expiry_wait(
        &pool,
        &state,
        Session {
            node: role,
            token: &fresh.fencing_token,
            epoch: fresh.lease_epoch,
        },
        &host,
        waiting_host,
        true,
    )
    .await;

    let retired = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"guarded-mailbox-retired","tenant_id":tenant}),
    )
    .await;
    let retired = retired["principal_id"].as_str().unwrap();
    let (_, retired_token, retired_epoch, _) =
        registered_session(&pool, &base, tenant, retired).await;
    let response = client
        .post(format!("{base}/v1/admin/roles/{retired}/retire"))
        .header(crate::PRINCIPAL_HEADER, principal)
        .json(&json!({"tenant_id":tenant,"reason":"owned guarded caller control"}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let seen = invoked.clone();
    ineligible(
        state
            .with_mailbox_caller(retired, &retired_token, retired_epoch, move |_| {
                Box::pin(async move {
                    seen.store(true, Ordering::SeqCst);
                    Ok::<(), ControlError>(())
                })
            })
            .await,
        "actually retired Role",
    );
    assert!(!invoked.load(Ordering::SeqCst));
    let commands: i64 = sqlx::query_scalar("SELECT count(*) FROM mailbox_commands")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(commands, 0);
    let handling_grants: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM authority_grants WHERE tenant_id=$1 AND actions ? 'message_handle'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(handling_grants, 0, "caller context creates no H grant");
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("mailbox guarded caller witness: actual signed local session, retained same-tenant scope/context, commit/current clock, original domain/storage errors and whole rollback, lease/credential expiry after real callback waits, old epoch and actual retired Role refused before callback; no BODY/command/H grant/HTTP activation");
}

#[path = "tests/empty_claim.rs"]
mod empty_claim;

#[path = "tests/sources.rs"]
mod sources;

#[path = "tests/first_admission.rs"]
mod first_admission;

#[path = "tests/scan_position.rs"]
mod scan_position;

#[path = "tests/selection.rs"]
mod selection;

#[path = "tests/offer_reader.rs"]
mod offer_reader;

#[path = "tests/terminal_history.rs"]
mod terminal_history;

#[path = "tests/factory_replay.rs"]
mod factory_replay;

#[path = "tests/original_delivery.rs"]
mod original_delivery;

#[path = "tests/transport_receipt.rs"]
mod transport_receipt;

#[path = "tests/handling_report.rs"]
mod handling_report;

#[path = "tests/ordinary_answer.rs"]
mod ordinary_answer;

#[path = "tests/saved_correction.rs"]
mod saved_correction;

#[path = "tests/handling_inspection.rs"]
mod handling_inspection;

mod claim_inspection;

mod prepared_dispatch;

mod prepared_http;

mod preproducer;

mod prepared_start;

mod uncertain_transport;

#[path = "tests/lease_row_wait.rs"]
mod lease_row_wait;
