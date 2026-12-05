//! Owned native control. SQL provisioning below is fixture configuration only;
//! it does not qualify an administrative issuer, node, lease or original host.
use super::*;
use reasonbraid_core::{
    AuthorityGrant, GrantStatus, HumanPrincipalId, NodeId, RiskClass, TargetSelector,
};
use serde_json::json;
use sqlx::{Executor, PgPool};
use std::time::{Duration, Instant};
use time::OffsetDateTime;

fn amount(calls: u64) -> Value {
    json!({"calls":calls,"input_tokens":calls,"output_tokens":calls,"wall_clock_seconds":calls})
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

async fn source(
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    recipient: &str,
    key: &str,
    parent: Option<&str>,
) -> String {
    let response = client
        .post(format!("{base}/v1/messages"))
        .header(crate::PRINCIPAL_HEADER, sender)
        .json(
            &json!({"recipient_role":recipient,"kind":if parent.is_some(){"reply"}else{"question"},
            "body":"reservation input é🦀","idempotency_key":key,"reply_to":parent}),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let message: Value = response.json().await.unwrap();
    message["message_id"].as_str().unwrap().to_owned()
}

#[derive(Clone, Copy)]
struct Fixture<'a> {
    pool: &'a PgPool,
    tenant: &'a str,
    recipient: &'a str,
    audit: &'a str,
}

async fn policy(fixture: &Fixture<'_>, version: i64, total: Value, attempt: Value, root: Value) {
    policy_with_depth(fixture, version, total, attempt, root, 4).await;
}

async fn policy_with_depth(
    fixture: &Fixture<'_>,
    version: i64,
    total: Value,
    attempt: Value,
    root: Value,
    depth: u32,
) {
    let Fixture {
        pool,
        tenant,
        recipient,
        audit,
    } = *fixture;
    sqlx::query(
        "INSERT INTO mailbox_policy_versions
        (tenant_id,recipient_role,policy_version,enabled,total_dimensions,per_attempt,per_root,
         max_reply_depth,max_concurrent,issued_at,expires_at,authz_ref,created_at)
        VALUES($1,$2,$3,TRUE,$4,$5,$6,$8,4,clock_timestamp()-interval '1 hour',
          clock_timestamp()+interval '1 hour',$7,clock_timestamp())",
    )
    .bind(tenant)
    .bind(recipient)
    .bind(version)
    .bind(total)
    .bind(attempt)
    .bind(root)
    .bind(audit)
    .bind(i64::from(depth))
    .execute(pool)
    .await
    .unwrap();
}

async fn logical(fixture: &Fixture<'_>, input: &str, root: &str, depth: i64, version: i64) {
    let Fixture {
        pool,
        tenant,
        recipient,
        audit,
    } = *fixture;
    if input == root {
        sqlx::query("INSERT INTO mailbox_roots
          (tenant_id,root_message_id,founder_role,policy_version,issued_at,expires_at,authz_ref,created_at)
          SELECT tenant_id,message_id,recipient_role,$4,created_at,
            LEAST(expires_at,created_at+interval '10 minutes'),$5,clock_timestamp()
          FROM role_messages WHERE tenant_id=$1 AND message_id=$2 AND recipient_role=$3")
            .bind(tenant).bind(input).bind(recipient).bind(version).bind(audit).execute(pool).await.unwrap();
    }
    sqlx::query(
        "INSERT INTO mailbox_message_lineage
        (tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at)
        VALUES($1,$2,$3,$4,$5,clock_timestamp())",
    )
    .bind(tenant)
    .bind(input)
    .bind(recipient)
    .bind(root)
    .bind(depth)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO mailbox_handlings
        (tenant_id,input_message_id,recipient_role,initial_authz_ref,admitted_at)
        VALUES($1,$2,$3,$4,clock_timestamp())",
    )
    .bind(tenant)
    .bind(input)
    .bind(recipient)
    .bind(audit)
    .execute(pool)
    .await
    .unwrap();
}

async fn effects<'e, E>(executor: E, tenant: &str) -> (i64, i64)
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1),
        (SELECT count(*) FROM mailbox_command_accounting WHERE tenant_id=$1)",
    )
    .bind(tenant)
    .fetch_one(executor)
    .await
    .unwrap()
}

async fn outcome(pool: &PgPool, request: &Request<'_>) -> Outcome {
    let mut tx = crate::db::begin(pool).await.unwrap();
    let result = reserve_in_tx(&mut tx, request).await.unwrap();
    tx.commit().await.unwrap();
    result
}

async fn admitted_outcome(pool: &PgPool, request: &Request<'_>) -> Outcome {
    let mut tx = crate::db::begin(pool).await.unwrap();
    let result = admit_and_reserve_in_tx(&mut tx, request).await.unwrap();
    assert!(
        !matches!(result, Outcome::Collision),
        "collision requires rollback"
    );
    tx.commit().await.unwrap();
    result
}

async fn admission_effects<'e, E>(executor: E, tenant: &str) -> (i64, i64, i64, i64, i64)
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM mailbox_roots WHERE tenant_id=$1),
                (SELECT count(*) FROM mailbox_message_lineage WHERE tenant_id=$1),
                (SELECT count(*) FROM mailbox_handlings WHERE tenant_id=$1),
                (SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1),
                (SELECT count(*) FROM mailbox_command_accounting WHERE tenant_id=$1)",
    )
    .bind(tenant)
    .fetch_one(executor)
    .await
    .unwrap()
}

async fn wait_on_allocation(pool: &PgPool, winner: i32, contender: i32) {
    wait_on_query(pool, winner, contender, "mailbox_allocations").await;
}

async fn wait_on_query(pool: &PgPool, winner: i32, contender: i32, relation: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let blocked: bool = sqlx::query_scalar(
            "SELECT $1=ANY(pg_blocking_pids($2)) AND EXISTS(
                SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%' || $3 || '%')",
        )
        .bind(winner)
        .bind(contender)
        .bind(relation)
        .fetch_one(pool)
        .await
        .unwrap();
        if blocked {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "contender must actually wait on {relation}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn stored_lineage(
    pool: &PgPool,
    tenant: &str,
    message: &str,
) -> Option<(String, Option<i64>)> {
    sqlx::query_as("SELECT root_message_id,input_depth FROM mailbox_message_lineage WHERE tenant_id=$1 AND message_id=$2")
        .bind(tenant).bind(message).fetch_optional(pool).await.unwrap()
}

struct ManualReply {
    tenant: TenantId,
    sender: AgentRoleId,
    recipient: String,
    parent: String,
    key: &'static str,
}

async fn manual_reply(
    pool: PgPool,
    request: ManualReply,
    pid_tx: tokio::sync::oneshot::Sender<i32>,
) -> String {
    let mut tx = crate::db::begin(&pool).await.unwrap();
    authority::transaction::acquire_in_tx(&mut tx, request.tenant, GuardMode::Shared)
        .await
        .unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    pid_tx.send(pid).unwrap();
    let draft = crate::messages::Draft {
        recipient_role: &request.recipient,
        kind: "reply",
        body: "reservation input é🦀",
        reply_to: Some(&request.parent),
        idempotency_key: request.key,
        expires_in_seconds: None,
    };
    let result = crate::messages::send::send_in_tx(
        &mut tx,
        request.tenant,
        &GrantSubject::Role(request.sender),
        &draft,
    )
    .await
    .unwrap();
    let crate::messages::SendOutcome::Inserted { message, .. } = result else {
        panic!("manual reply: {result:?}")
    };
    tx.commit().await.unwrap();
    message.message_id
}

async fn full_hold_in(
    tx: &mut Transaction<'_, Postgres>,
    tenant: &str,
    recipient: &str,
    root: &str,
) {
    let totals = ledger::totals(tx, tenant, recipient, root).await.unwrap();
    assert_eq!(totals.recipient, serde_json::from_value(amount(1)).unwrap());
    assert_eq!(totals.root, totals.recipient);
    assert_eq!((totals.recipient_open, totals.root_open), (1, 1));
}

async fn full_hold(pool: &PgPool, tenant: &str, recipient: &str, root: &str) {
    let mut tx = crate::db::begin(pool).await.unwrap();
    full_hold_in(&mut tx, tenant, recipient, root).await;
    tx.rollback().await.unwrap();
}

async fn terminal_snapshot(
    tx: &mut Transaction<'_, Postgres>,
    original: &Stored,
    usage: Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO mailbox_command_accounting
        (command_id,tenant_id,recorded_at,state,exposed_at,closed_at,attempt_id,
         no_reply_reason,observed_usage,charged_dimensions)
        VALUES($1,$2,$3,'closed_no_reply',$3,clock_timestamp(),'fixture-known',
          'known_failure',$4,$4)",
    )
    .bind(&original.command_id)
    .bind(&original.tenant_id)
    .bind(crate::db::encode_utc_timestamp(original.issued_at)?)
    .bind(usage)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

// Explicit owned fixture configuration, not legitimate issuer qualification.
async fn enable_handling(
    pool: &PgPool,
    tenant: TenantId,
    recipient: AgentRoleId,
    issuer: HumanPrincipalId,
) {
    let boundary: String = sqlx::query_scalar(
        "UPDATE enrollment_boundaries
        SET permitted_actions=permitted_actions || '[\"message_handle\"]'::jsonb
        WHERE tenant_id=$1 AND status='active' RETURNING boundary_id",
    )
    .bind(tenant.to_string())
    .fetch_one(pool)
    .await
    .unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("reservation-{recipient}"),
        boundary_id: boundary,
        tenant_id: tenant,
        issuer,
        subject: GrantSubject::Role(recipient),
        actions: vec![GrantAction::MessageHandle],
        selector: TargetSelector::TenantWide,
        risk_ceiling: RiskClass::Low,
        spend_limits: None,
        auto_bounds: None,
        decision_rule_constraints: None,
        conditions: None,
        delegable: false,
        valid_from: UtcTimestamp::now(),
        expires_at: UtcTimestamp::now().checked_add_millis(1_800_000).unwrap(),
        status: GrantStatus::Active,
    };
    authority::create_grant(pool, &grant).await.unwrap();
}

#[tokio::test]
async fn finite_reservation_counts_holds_and_serializes_contenders() {
    let Some(pool) = super::pg_test_support::pool().await else {
        return;
    };
    println!("mailbox reservation control: owned PostgreSQL connected");
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(pool.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let admin = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"reservation-control"}),
    )
    .await;
    let tenant = admin["tenant_id"].as_str().unwrap();
    let a = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"reservation-sender","tenant_id":tenant}),
    )
    .await;
    let b = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"reservation-recipient","tenant_id":tenant}),
    )
    .await;
    let sender = a["principal_id"].as_str().unwrap();
    let recipient = b["principal_id"].as_str().unwrap();
    let first = source(&client, &base, sender, recipient, "reservation-first", None).await;
    let second = source(
        &client,
        &base,
        sender,
        recipient,
        "reservation-second",
        Some(&first),
    )
    .await;
    let third = source(&client, &base, sender, recipient, "reservation-third", None).await;
    let fourth = source(
        &client,
        &base,
        sender,
        recipient,
        "reservation-fourth",
        None,
    )
    .await;
    let actor = actor_handle_for_subject(&GrantSubject::Role(sender.parse().unwrap())).to_string();
    let audit: String = sqlx::query_scalar(
        "SELECT record_id FROM authorization_records
        WHERE tenant_id=$1 AND actor=$2 AND action='message_send' AND decision='allowed'
        ORDER BY decided_at LIMIT 1",
    )
    .bind(tenant)
    .bind(actor)
    .fetch_one(&pool)
    .await
    .unwrap();
    let fixture = Fixture {
        pool: &pool,
        tenant,
        recipient,
        audit: &audit,
    };
    // Data-only setup; no MessageHandle grant exists yet, despite live rows.
    policy(&fixture, 1, amount(10), amount(1), amount(1)).await;
    sqlx::query(
        "INSERT INTO mailbox_allocations VALUES($1,$2,1,clock_timestamp(),clock_timestamp())",
    )
    .bind(tenant)
    .bind(recipient)
    .execute(&pool)
    .await
    .unwrap();
    logical(&fixture, &first, &first, 0, 1).await;
    logical(&fixture, &second, &first, 1, 1).await;
    let input = MailboxMessageRef::new(first.clone()).unwrap();
    let second_input = MailboxMessageRef::new(second.clone()).unwrap();
    let mut request = Request {
        tenant: tenant.parse().unwrap(),
        recipient: recipient.parse().unwrap(),
        input: &input,
        command: MailboxCommandId::new(),
        node: NodeId::new().into(),
        lease_epoch: 1,
        not_after: UtcTimestamp::now().checked_add_millis(600_000).unwrap(),
    };
    assert!(matches!(
        outcome(&pool, &request).await,
        Outcome::Refused(Refusal::Authorization { .. })
    ));
    assert_eq!(effects(&pool, tenant).await, (0, 0));
    enable_handling(
        &pool,
        request.tenant,
        request.recipient,
        admin["principal_id"].as_str().unwrap().parse().unwrap(),
    )
    .await;
    let mut tx = crate::db::begin(&pool).await.unwrap();
    assert!(matches!(
        reserve_in_tx(&mut tx, &request).await.unwrap(),
        Outcome::Reserved(_)
    ));
    assert_eq!(effects(&mut *tx, tenant).await, (1, 1));
    assert_eq!(effects(&pool, tenant).await, (0, 0));
    tx.rollback().await.unwrap();
    assert_eq!(effects(&pool, tenant).await, (0, 0));

    // Force a fractional microsecond even on hosts whose natural clock has
    // only microsecond precision. The returned metadata must be SQL readback.
    let deadline = UtcTimestamp::now().checked_add_millis(6_000).unwrap();
    let deadline_micros = deadline.unix_nanoseconds().div_euclid(1_000);
    request.not_after = crate::db::from_timestamp_micros(deadline_micros)
        .unwrap()
        .checked_add_duration(Duration::from_nanos(123))
        .unwrap();
    let mut winner = crate::db::begin(&pool).await.unwrap();
    let winner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *winner)
        .await
        .unwrap();
    let Outcome::Reserved(stored) = reserve_in_tx(&mut winner, &request).await.unwrap() else {
        panic!("first hold")
    };
    assert_eq!(stored.held.0, serde_json::from_value(amount(1)).unwrap());
    assert_eq!(
        stored.expires_at.unix_nanoseconds() % 1_000,
        0,
        "reservation metadata must use stored microsecond precision"
    );
    assert_eq!(
        stored.expires_at.unix_nanoseconds() / 1_000,
        deadline_micros
    );
    assert!(
        stored.expires_at < request.not_after,
        "the original fractional Rust deadline must not escape as stored metadata"
    );
    let contender = Request {
        input: &second_input,
        command: MailboxCommandId::new(),
        not_after: UtcTimestamp::now().checked_add_millis(600_000).unwrap(),
        ..request.clone()
    };
    let contender_pool = pool.clone();
    let contender_input = second_input.clone();
    let tenant_id = contender.tenant;
    let role_id = contender.recipient;
    let command_id = contender.command;
    let node_id = contender.node;
    let not_after = contender.not_after;
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let waiting = tokio::spawn(async move {
        let mut tx = crate::db::begin(&contender_pool).await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        pid_tx.send(pid).unwrap();
        let request = Request {
            tenant: tenant_id,
            recipient: role_id,
            input: &contender_input,
            command: command_id,
            node: node_id,
            lease_epoch: 1,
            not_after,
        };
        let result = reserve_in_tx(&mut tx, &request).await.unwrap();
        tx.commit().await.unwrap();
        result
    });
    let contender_pid = pid_rx.await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let blocked:bool=sqlx::query_scalar("SELECT $1=ANY(pg_blocking_pids($2))
            AND EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%mailbox_allocations%')")
            .bind(winner_pid).bind(contender_pid).fetch_one(&pool).await.unwrap();
        if blocked {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "contender must actually wait on allocation"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(effects(&pool, tenant).await, (0, 0));
    winner.commit().await.unwrap();
    assert_eq!(
        waiting.await.unwrap(),
        Outcome::Refused(Refusal::NoHeadroom(Scope::Root))
    );
    assert_eq!(effects(&pool, tenant).await, (1, 1));
    assert_eq!(
        outcome(&pool, &request).await,
        Outcome::Existing(stored.clone())
    );
    let different = Request {
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    assert_eq!(
        outcome(&pool, &different).await,
        Outcome::Refused(Refusal::AlreadyAdmitted)
    );

    // Structural historical transitions, not a service exposure or host proof.
    sqlx::query("UPDATE mailbox_command_accounting SET state='offered',exposed_at=recorded_at WHERE command_id=$1")
        .bind(&stored.command_id).execute(&pool).await.unwrap();
    sqlx::query(
        "UPDATE mailbox_command_accounting SET state='outcome_unknown',
        closed_at=clock_timestamp(),observed_usage=$2 WHERE command_id=$1",
    )
    .bind(&stored.command_id)
    .bind(amount(0))
    .execute(&pool)
    .await
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !sqlx::query_scalar::<_, bool>("SELECT clock_timestamp()>$1")
        .bind(crate::db::encode_utc_timestamp(stored.expires_at).unwrap())
        .fetch_one(&pool)
        .await
        .unwrap()
    {
        assert!(Instant::now() < deadline, "original command must expire");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    full_hold(&pool, tenant, recipient, &first).await;
    assert_eq!(
        outcome(&pool, &contender).await,
        Outcome::Refused(Refusal::NoHeadroom(Scope::Root))
    );
    // Probe incomplete fixture snapshots under the same retained reservation
    // prefix, then roll back every fixture mutation. Committed unknown history
    // survives unchanged for the subsequent cross-version control.
    let mut history = crate::db::begin(&pool).await.unwrap();
    assert_eq!(
        reserve_in_tx(&mut history, &contender).await.unwrap(),
        Outcome::Refused(Refusal::NoHeadroom(Scope::Root))
    );
    sqlx::query("DELETE FROM mailbox_command_accounting WHERE command_id=$1")
        .bind(&stored.command_id)
        .execute(&mut *history)
        .await
        .unwrap();
    full_hold_in(&mut history, tenant, recipient, &first).await;
    assert_eq!(
        reserve_in_tx(&mut history, &contender).await.unwrap(),
        Outcome::Refused(Refusal::NoHeadroom(Scope::Root))
    );
    assert_eq!(effects(&mut *history, tenant).await, (1, 0));
    assert_eq!(effects(&pool, tenant).await, (1, 1));
    // Both temporary known snapshots are rolled back, never adjudicated.
    sqlx::query("SAVEPOINT known_snapshot")
        .execute(&mut *history)
        .await
        .unwrap();
    terminal_snapshot(&mut history, &stored, amount(0))
        .await
        .unwrap();
    full_hold_in(&mut history, tenant, recipient, &first).await;
    assert_eq!(
        reserve_in_tx(&mut history, &contender).await.unwrap(),
        Outcome::Refused(Refusal::NoHeadroom(Scope::Root))
    );
    sqlx::query("ROLLBACK TO SAVEPOINT known_snapshot")
        .execute(&mut *history)
        .await
        .unwrap();
    terminal_snapshot(
        &mut history,
        &stored,
        json!({"calls":0,"input_tokens":11,"output_tokens":0,"wall_clock_seconds":0}),
    )
    .await
    .unwrap();
    let valid: bool = sqlx::query_scalar(
        "SELECT accounting_valid FROM mailbox_accounting_effective WHERE command_id=$1",
    )
    .bind(&stored.command_id)
    .fetch_one(&mut *history)
    .await
    .unwrap();
    assert!(
        valid,
        "overrun fixture must be structurally valid known accounting"
    );
    let overrun = ledger::totals(&mut history, tenant, recipient, &first)
        .await
        .unwrap();
    assert_eq!(
        overrun.recipient,
        MailboxResources {
            calls: 1,
            input_tokens: 11,
            output_tokens: 1,
            wall_clock_seconds: 1
        },
        "incomplete known history cannot refund held dimensions or erase an overrun"
    );
    assert_eq!(overrun.root, overrun.recipient);
    assert_eq!((overrun.recipient_open, overrun.root_open), (1, 1));
    history.rollback().await.unwrap();
    let restored: String =
        sqlx::query_scalar("SELECT state FROM mailbox_command_accounting WHERE command_id=$1")
            .bind(&stored.command_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(restored, "outcome_unknown");
    full_hold(&pool, tenant, recipient, &first).await;

    policy(&fixture, 2, amount(1), amount(1), amount(1)).await;
    sqlx::query("UPDATE mailbox_allocations SET policy_version=2,updated_at=clock_timestamp() WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(tenant).bind(recipient).execute(&pool).await.unwrap();
    logical(&fixture, &third, &third, 0, 2).await;
    let third_input = MailboxMessageRef::new(third.clone()).unwrap();
    let next = Request {
        input: &third_input,
        command: MailboxCommandId::new(),
        not_after: UtcTimestamp::now().checked_add_millis(600_000).unwrap(),
        ..request.clone()
    };
    assert_eq!(
        outcome(&pool, &next).await,
        Outcome::Refused(Refusal::NoHeadroom(Scope::Recipient))
    );
    assert_eq!(effects(&pool, tenant).await, (1, 1));
    // A stored maximum finite command plus the old hold must overflow rather
    // than saturate, disappear under a new version, or create new headroom.
    policy(
        &fixture,
        3,
        amount(u64::MAX),
        amount(u64::MAX),
        amount(u64::MAX),
    )
    .await;
    logical(&fixture, &fourth, &fourth, 0, 3).await;
    sqlx::query("UPDATE mailbox_allocations SET policy_version=3,updated_at=clock_timestamp() WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(tenant).bind(recipient).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO mailbox_commands
        (command_id,tenant_id,input_message_id,recipient_role,policy_version,authz_ref,
         node_id,lease_epoch,reservation_id,held,input_body_sha256,issued_at,expires_at)
        SELECT $1,$2,m.message_id,m.recipient_role,3,$4,$5,1,$6,$7,sha256(convert_to(m.body,'UTF8')),
          clock_timestamp(),LEAST(m.expires_at,r.expires_at,clock_timestamp()+interval '10 minutes')
        FROM role_messages m JOIN mailbox_roots r
          ON r.tenant_id=m.tenant_id AND r.root_message_id=m.message_id
        WHERE m.tenant_id=$2 AND m.message_id=$3",
    )
    .bind(MailboxCommandId::new().to_string())
    .bind(tenant)
    .bind(&fourth)
    .bind(&stored.authz_ref)
    .bind(request.node.to_string())
    .bind(MailboxReservationId::new().to_string())
    .bind(amount(u64::MAX))
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        outcome(&pool, &next).await,
        Outcome::Refused(Refusal::ArithmeticOverflow)
    );
    assert_eq!(effects(&pool, tenant).await, (2, 1));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("mailbox reservation witness: allocation wait {winner_pid}->{contender_pid}; explicit authority; forced-nanos SQL readback; provisional rollback/commit; original root cap; version-spanning expired unknown/missing/incomplete-terminal hold floor and overrun; checked overflow; no second command");
}

#[tokio::test]
async fn admission_creates_root_and_logical_identity_atomically() {
    let Some(pool) = super::pg_test_support::pool().await else {
        return;
    };
    println!("mailbox admission control: owned PostgreSQL connected");
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(pool.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let admin = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"admission-control"}),
    )
    .await;
    let tenant = admin["tenant_id"].as_str().unwrap();
    let a = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"admission-sender","tenant_id":tenant}),
    )
    .await;
    let b = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"admission-recipient","tenant_id":tenant}),
    )
    .await;
    let sender = a["principal_id"].as_str().unwrap();
    let recipient = b["principal_id"].as_str().unwrap();
    let first = source(&client, &base, sender, recipient, "admission-first", None).await;
    let actor = actor_handle_for_subject(&GrantSubject::Role(sender.parse().unwrap())).to_string();
    let audit: String = sqlx::query_scalar(
        "SELECT record_id FROM authorization_records WHERE tenant_id=$1 AND actor=$2
         AND action='message_send' AND decision='allowed' ORDER BY decided_at LIMIT 1",
    )
    .bind(tenant)
    .bind(actor)
    .fetch_one(&pool)
    .await
    .unwrap();
    let fixture = Fixture {
        pool: &pool,
        tenant,
        recipient,
        audit: &audit,
    };
    policy_with_depth(&fixture, 1, amount(0), amount(1), amount(3), 2).await;
    sqlx::query(
        "INSERT INTO mailbox_allocations VALUES($1,$2,1,clock_timestamp(),clock_timestamp())",
    )
    .bind(tenant)
    .bind(recipient)
    .execute(&pool)
    .await
    .unwrap();
    let input = MailboxMessageRef::new(first.clone()).unwrap();
    let request = Request {
        tenant: tenant.parse().unwrap(),
        recipient: recipient.parse().unwrap(),
        input: &input,
        command: MailboxCommandId::new(),
        node: NodeId::new().into(),
        lease_epoch: 1,
        not_after: UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    };
    assert!(matches!(
        admitted_outcome(&pool, &request).await,
        Outcome::Refused(Refusal::Authorization { .. })
    ));
    assert_eq!(admission_effects(&pool, tenant).await, (0, 0, 0, 0, 0));
    enable_handling(
        &pool,
        request.tenant,
        request.recipient,
        admin["principal_id"].as_str().unwrap().parse().unwrap(),
    )
    .await;
    assert_eq!(
        admitted_outcome(&pool, &request).await,
        Outcome::Refused(Refusal::NoHeadroom(Scope::Recipient))
    );
    assert_eq!(admission_effects(&pool, tenant).await, (0, 0, 0, 0, 0));
    policy_with_depth(&fixture, 2, amount(10), amount(1), amount(3), 2).await;
    sqlx::query(
        "UPDATE mailbox_allocations SET policy_version=2 WHERE tenant_id=$1 AND recipient_role=$2",
    )
    .bind(tenant)
    .bind(recipient)
    .execute(&pool)
    .await
    .unwrap();
    let mut provisional = crate::db::begin(&pool).await.unwrap();
    assert!(matches!(
        admit_and_reserve_in_tx(&mut provisional, &request)
            .await
            .unwrap(),
        Outcome::Reserved(_)
    ));
    assert_eq!(
        admission_effects(&mut *provisional, tenant).await,
        (1, 1, 1, 1, 1)
    );
    assert_eq!(admission_effects(&pool, tenant).await, (0, 0, 0, 0, 0));
    provisional.rollback().await.unwrap();
    assert_eq!(admission_effects(&pool, tenant).await, (0, 0, 0, 0, 0));

    let mut winner = crate::db::begin(&pool).await.unwrap();
    let winner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *winner)
        .await
        .unwrap();
    let Outcome::Reserved(original) = admit_and_reserve_in_tx(&mut winner, &request)
        .await
        .unwrap()
    else {
        panic!("first admission")
    };
    let contender_pool = pool.clone();
    let contender_input = input.clone();
    let tenant_id = request.tenant;
    let recipient_id = request.recipient;
    let node = request.node;
    let not_after = request.not_after;
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let waiting = tokio::spawn(async move {
        let mut tx = crate::db::begin(&contender_pool).await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        pid_tx.send(pid).unwrap();
        let contender = Request {
            tenant: tenant_id,
            recipient: recipient_id,
            input: &contender_input,
            command: MailboxCommandId::new(),
            node,
            lease_epoch: 1,
            not_after,
        };
        let result = admit_and_reserve_in_tx(&mut tx, &contender).await.unwrap();
        assert!(!matches!(result, Outcome::Collision));
        tx.commit().await.unwrap();
        result
    });
    let contender_pid = pid_rx.await.unwrap();
    wait_on_allocation(&pool, winner_pid, contender_pid).await;
    assert_eq!(admission_effects(&pool, tenant).await, (0, 0, 0, 0, 0));
    winner.commit().await.unwrap();
    assert_eq!(
        waiting.await.unwrap(),
        Outcome::Refused(Refusal::AlreadyAdmitted)
    );
    assert_eq!(admission_effects(&pool, tenant).await, (1, 1, 1, 1, 1));
    assert_eq!(
        admitted_outcome(&pool, &request).await,
        Outcome::Existing(original.clone())
    );
    let (version,founder,root_expiry,root_audit,handling_audit):(i64,String,OffsetDateTime,String,String)=sqlx::query_as(
        "SELECT r.policy_version,r.founder_role,r.expires_at,r.authz_ref,h.initial_authz_ref
         FROM mailbox_roots r JOIN mailbox_handlings h
         ON (h.tenant_id,h.input_message_id,h.recipient_role)=(r.tenant_id,r.root_message_id,r.founder_role)
         WHERE r.tenant_id=$1 AND r.root_message_id=$2"
    ).bind(tenant).bind(&first).fetch_one(&pool).await.unwrap();
    assert_eq!((version, founder), (2, recipient.to_owned()));
    assert!(
        root_expiry.unix_timestamp_nanos() > original.expires_at.unix_nanoseconds(),
        "one physical cap must not shorten root lifetime"
    );
    assert_eq!(root_audit, original.authz_ref);
    assert_eq!(handling_audit, original.authz_ref);
    let authorized: bool = sqlx::query_scalar(
        "SELECT action='message_handle' AND decision='allowed' AND actor=$2
         FROM authorization_records WHERE record_id=$1 AND tenant_id=$3",
    )
    .bind(&original.authz_ref)
    .bind(actor_handle_for_subject(&GrantSubject::Role(request.recipient)).to_string())
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(authorized);

    let stamps: Vec<OffsetDateTime> = sqlx::query_scalar(
        "SELECT ARRAY[r.issued_at, r.created_at, l.created_at, h.admitted_at,
                      a.recorded_at, ar.decided_at, c.issued_at]
         FROM mailbox_commands c
         JOIN mailbox_command_accounting a ON (a.tenant_id, a.command_id) = (c.tenant_id, c.command_id)
         JOIN mailbox_message_lineage l
           ON (l.tenant_id, l.message_id, l.recipient_role) =
              (c.tenant_id, c.input_message_id, c.recipient_role)
         JOIN mailbox_roots r ON (r.tenant_id, r.root_message_id) = (l.tenant_id, l.root_message_id)
         JOIN mailbox_handlings h
           ON (h.tenant_id, h.input_message_id, h.recipient_role) =
              (c.tenant_id, c.input_message_id, c.recipient_role)
         JOIN authorization_records ar ON (ar.tenant_id, ar.record_id) = (c.tenant_id, c.authz_ref)
         WHERE c.tenant_id = $1 AND c.command_id = $2",
    )
    .bind(tenant)
    .bind(&original.command_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stamps.len(), 7);
    let issued_at = original.issued_at.unix_nanoseconds();
    assert!(stamps
        .iter()
        .all(|stamp| stamp.unix_timestamp_nanos() == issued_at));

    // A newer policy can set this attempt's hold, never reset founding limits.
    policy_with_depth(&fixture, 3, amount(10), amount(2), amount(99), 4).await;
    sqlx::query(
        "UPDATE mailbox_allocations SET policy_version=3 WHERE tenant_id=$1 AND recipient_role=$2",
    )
    .bind(tenant)
    .bind(recipient)
    .execute(&pool)
    .await
    .unwrap();
    let second = source(
        &client,
        &base,
        sender,
        recipient,
        "admission-second",
        Some(&first),
    )
    .await;
    let second_input = MailboxMessageRef::new(second.clone()).unwrap();
    assert_eq!(
        stored_lineage(&pool, tenant, &second).await,
        Some((first.clone(), Some(1)))
    );
    assert_eq!(admission_effects(&pool, tenant).await, (1, 2, 1, 1, 1));
    let inherited = Request {
        input: &second_input,
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    let Outcome::Reserved(reply) = admitted_outcome(&pool, &inherited).await else {
        panic!("direct inherited admission")
    };
    assert_eq!(reply.root_message_id, first);
    assert_eq!(reply.policy_version, 3);
    assert_eq!(reply.held.0, serde_json::from_value(amount(2)).unwrap());
    let depth: i64 = sqlx::query_scalar(
        "SELECT input_depth FROM mailbox_message_lineage WHERE tenant_id=$1 AND message_id=$2",
    )
    .bind(tenant)
    .bind(&second)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(depth, 1);
    assert_eq!(admission_effects(&pool, tenant).await, (1, 2, 2, 2, 2));
    for (key, parent, reason) in [
        ("admission-depth", second.as_str(), Refusal::DepthStopped),
        (
            "admission-root-cap",
            first.as_str(),
            Refusal::NoHeadroom(Scope::Root),
        ),
    ] {
        let message = source(&client, &base, sender, recipient, key, Some(parent)).await;
        let message = MailboxMessageRef::new(message).unwrap();
        let before = admission_effects(&pool, tenant).await;
        let refused = Request {
            input: &message,
            command: MailboxCommandId::new(),
            ..request.clone()
        };
        assert_eq!(
            admitted_outcome(&pool, &refused).await,
            Outcome::Refused(reason)
        );
        assert_eq!(admission_effects(&pool, tenant).await, before);
    }
    // A linked message with no proved parent lineage cannot found a new budget.
    let unrelated = source(
        &client,
        &base,
        sender,
        recipient,
        "admission-unlinked-parent",
        None,
    )
    .await;
    let unknown = source(
        &client,
        &base,
        sender,
        recipient,
        "admission-unknown-ancestry",
        Some(&unrelated),
    )
    .await;
    let unknown = MailboxMessageRef::new(unknown).unwrap();
    let refused = Request {
        input: &unknown,
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    assert_eq!(
        admitted_outcome(&pool, &refused).await,
        Outcome::Refused(Refusal::Ineligible)
    );
    assert_eq!(admission_effects(&pool, tenant).await, (1, 4, 2, 2, 2));
    let gap1 = source(
        &client,
        &base,
        sender,
        recipient,
        "ancestry-gap-one",
        Some(&unrelated),
    )
    .await;
    let gap2 = source(
        &client,
        &base,
        sender,
        recipient,
        "ancestry-gap-two",
        Some(&gap1),
    )
    .await;
    let paid_parent = source(
        &client,
        &base,
        sender,
        recipient,
        "catchup-paid-parent",
        Some(&unrelated),
    )
    .await;
    let paid_input = source(
        &client,
        &base,
        sender,
        recipient,
        "catchup-paid-input",
        Some(&paid_parent),
    )
    .await;
    let refused_parent = source(
        &client,
        &base,
        sender,
        recipient,
        "catchup-refused-parent",
        Some(&unrelated),
    )
    .await;
    let refused_input = source(
        &client,
        &base,
        sender,
        recipient,
        "catchup-refused-input",
        Some(&refused_parent),
    )
    .await;
    let mut hint_tx = crate::db::begin(&pool).await.unwrap();
    assert!(
        super::super::ancestry::capture_in_tx(&mut hint_tx, request.tenant, &gap2, recipient)
            .await
            .unwrap()
            .is_none()
    );
    hint_tx.rollback().await.unwrap();
    // Structural history cannot recreate a lost original physical command.
    let incomplete = source(
        &client,
        &base,
        sender,
        recipient,
        "admission-incomplete",
        Some(&first),
    )
    .await;
    sqlx::query("INSERT INTO mailbox_handlings (tenant_id,input_message_id,recipient_role,initial_authz_ref,admitted_at) VALUES($1,$2,$3,$4,clock_timestamp())")
        .bind(tenant).bind(&incomplete).bind(recipient).bind(&audit).execute(&pool).await.unwrap();
    let incomplete = MailboxMessageRef::new(incomplete).unwrap();
    let refused = Request {
        input: &incomplete,
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    assert_eq!(
        admitted_outcome(&pool, &refused).await,
        Outcome::Refused(Refusal::Ineligible)
    );
    assert_eq!(admission_effects(&pool, tenant).await, (1, 5, 3, 2, 2));

    // Known lineage must wait on root BEFORE taking sender quota.
    let mut root_owner = crate::db::begin(&pool).await.unwrap();
    let root_owner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *root_owner)
        .await
        .unwrap();
    sqlx::query("SELECT root_message_id FROM mailbox_roots WHERE tenant_id=$1 AND root_message_id=$2 FOR UPDATE")
        .bind(tenant).bind(&first).execute(&mut *root_owner).await.unwrap();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let known = ManualReply {
        tenant: request.tenant,
        sender: sender.parse().unwrap(),
        recipient: recipient.to_owned(),
        parent: first.clone(),
        key: "manual-known-root",
    };
    let waiting = tokio::spawn(manual_reply(pool.clone(), known, pid_tx));
    let known_pid = pid_rx.await.unwrap();
    wait_on_query(&pool, root_owner_pid, known_pid, "mailbox_roots").await;
    sqlx::query("SELECT quota_id FROM usage_quotas WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2 FOR UPDATE NOWAIT")
        .bind(tenant).bind(sender).execute(&mut *root_owner).await.unwrap();
    root_owner.commit().await.unwrap();
    let known = tokio::time::timeout(Duration::from_secs(5), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored_lineage(&pool, tenant, &known).await,
        Some((first.clone(), Some(1)))
    );
    let before_replay = admission_effects(&pool, tenant).await;
    let replay = client
        .post(format!("{base}/v1/messages"))
        .header(crate::PRINCIPAL_HEADER, sender)
        .json(
            &json!({"recipient_role":recipient,"kind":"reply","body":"reservation input é🦀",
            "reply_to":first,"idempotency_key":"manual-known-root"}),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(replay.status(), 200);
    let replay: Value = replay.json().await.unwrap();
    assert_eq!(replay["message_id"].as_str().unwrap(), known);
    assert_eq!(admission_effects(&pool, tenant).await, before_replay);

    // Absence was captured before quota. Another transaction may found this
    // root during the wait, but this send must not acquire it in reverse order.
    let mut quota_owner = crate::db::begin(&pool).await.unwrap();
    let quota_owner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *quota_owner)
        .await
        .unwrap();
    sqlx::query("SELECT quota_id FROM usage_quotas WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2 FOR UPDATE")
        .bind(tenant).bind(sender).execute(&mut *quota_owner).await.unwrap();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let late = ManualReply {
        tenant: request.tenant,
        sender: sender.parse().unwrap(),
        recipient: recipient.to_owned(),
        parent: unrelated.clone(),
        key: "manual-parent-founded-during-wait",
    };
    let waiting = tokio::spawn(manual_reply(pool.clone(), late, pid_tx));
    let late_pid = pid_rx.await.unwrap();
    wait_on_query(&pool, quota_owner_pid, late_pid, "usage_quotas").await;
    let unrelated_input = MailboxMessageRef::new(unrelated.clone()).unwrap();
    let founding = Request {
        input: &unrelated_input,
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    assert!(matches!(
        admitted_outcome(&pool, &founding).await,
        Outcome::Reserved(_)
    ));
    let mut new_root_owner = crate::db::begin(&pool).await.unwrap();
    sqlx::query("SELECT root_message_id FROM mailbox_roots WHERE tenant_id=$1 AND root_message_id=$2 FOR UPDATE")
        .bind(tenant).bind(&unrelated).execute(&mut *new_root_owner).await.unwrap();
    quota_owner.commit().await.unwrap();
    let late = tokio::time::timeout(Duration::from_secs(5), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_lineage(&pool, tenant, &late).await, None);
    new_root_owner.commit().await.unwrap();

    // Actual atomic catch-up, using a separate real pre-root source chain.
    let before_catchup = admission_effects(&pool, tenant).await;
    let paid_ref = MailboxMessageRef::new(paid_input.clone()).unwrap();
    let paid_request = Request {
        input: &paid_ref,
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    let mut provisional = crate::db::begin(&pool).await.unwrap();
    let Outcome::Reserved(provisional_command) =
        admit_and_reserve_in_tx(&mut provisional, &paid_request)
            .await
            .unwrap()
    else {
        panic!("pre-root multi-hop admission must reserve")
    };
    assert_eq!(provisional_command.root_message_id, unrelated);
    assert_eq!(
        admission_effects(&mut *provisional, tenant).await,
        (
            before_catchup.0,
            before_catchup.1 + 2,
            before_catchup.2 + 1,
            before_catchup.3 + 1,
            before_catchup.4 + 1
        )
    );
    assert_eq!(admission_effects(&pool, tenant).await, before_catchup);
    provisional.rollback().await.unwrap();
    assert_eq!(admission_effects(&pool, tenant).await, before_catchup);
    assert_eq!(stored_lineage(&pool, tenant, &paid_parent).await, None);
    assert_eq!(stored_lineage(&pool, tenant, &paid_input).await, None);
    let Outcome::Reserved(caught_up) = admitted_outcome(&pool, &paid_request).await else {
        panic!("committed pre-root catch-up")
    };
    assert_eq!(caught_up.root_message_id, unrelated);
    assert_eq!(caught_up.policy_version, 3);
    assert_eq!(caught_up.held.0, serde_json::from_value(amount(2)).unwrap());
    assert_eq!(
        stored_lineage(&pool, tenant, &paid_parent).await,
        Some((unrelated.clone(), Some(1)))
    );
    assert_eq!(
        stored_lineage(&pool, tenant, &paid_input).await,
        Some((unrelated.clone(), Some(2)))
    );
    let parent_paid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_handlings WHERE tenant_id=$1 AND input_message_id=$2) OR EXISTS(SELECT 1 FROM mailbox_commands WHERE tenant_id=$1 AND input_message_id=$2)")
        .bind(tenant).bind(&paid_parent).fetch_one(&pool).await.unwrap();
    assert!(!parent_paid, "ancestor metadata is not a paid handling");
    let committed_catchup = admission_effects(&pool, tenant).await;
    assert_eq!(
        committed_catchup,
        (
            before_catchup.0,
            before_catchup.1 + 2,
            before_catchup.2 + 1,
            before_catchup.3 + 1,
            before_catchup.4 + 1
        )
    );
    assert_eq!(
        admitted_outcome(&pool, &paid_request).await,
        Outcome::Existing(caught_up)
    );
    let refused_ref = MailboxMessageRef::new(refused_input.clone()).unwrap();
    let refused_request = Request {
        input: &refused_ref,
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    assert_eq!(
        admitted_outcome(&pool, &refused_request).await,
        Outcome::Refused(Refusal::NoSlot(Scope::Recipient))
    );
    assert_eq!(stored_lineage(&pool, tenant, &refused_parent).await, None);
    assert_eq!(stored_lineage(&pool, tenant, &refused_input).await, None);
    assert_eq!(admission_effects(&pool, tenant).await, committed_catchup);
    println!("atomic ancestry witness: real missing parent/input lineage rolls back or commits together; one requested handling, original root retained; slot refusal leaves both ancestors absent");

    // Resolver data alone: a real pre-root chain reaches the newly founded U.
    let before_resolver = admission_effects(&pool, tenant).await;
    let mut hint_tx = crate::db::begin(&pool).await.unwrap();
    let path =
        super::super::ancestry::capture_in_tx(&mut hint_tx, request.tenant, &gap2, recipient)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(path.root(), unrelated);
    hint_tx.rollback().await.unwrap();
    let mut resolver_owner = crate::db::begin(&pool).await.unwrap();
    let resolver_owner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *resolver_owner)
        .await
        .unwrap();
    sqlx::query("SELECT root_message_id FROM mailbox_roots WHERE tenant_id=$1 AND root_message_id=$2 FOR UPDATE")
        .bind(tenant).bind(&unrelated).execute(&mut *resolver_owner).await.unwrap();
    let resolver_pool = pool.clone();
    let tenant_id = request.tenant;
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let (data_tx, data_rx) = tokio::sync::oneshot::channel();
    let (finish_tx, finish_rx) = tokio::sync::oneshot::channel();
    let resolving = tokio::spawn(async move {
        let mut tx = crate::db::begin(&resolver_pool).await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        pid_tx.send(pid).unwrap();
        let data = path
            .lock_and_derive_in_tx(&mut tx, tenant_id)
            .await
            .unwrap()
            .unwrap();
        data_tx.send(data).unwrap();
        finish_rx.await.unwrap();
        tx.rollback().await.unwrap();
    });
    let resolver_pid = pid_rx.await.unwrap();
    wait_on_query(&pool, resolver_owner_pid, resolver_pid, "mailbox_roots").await;
    // A valid intermediate lineage appears during the actual root wait. The
    // resolver must use it, not return the earlier two-missing-row snapshot.
    sqlx::query("INSERT INTO mailbox_message_lineage (tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at) SELECT tenant_id,message_id,recipient_role,$3,1,created_at FROM role_messages WHERE tenant_id=$1 AND message_id=$2")
        .bind(tenant).bind(&gap1).bind(&unrelated).execute(&mut *resolver_owner).await.unwrap();
    resolver_owner.commit().await.unwrap();
    let data = data_rx.await.unwrap();
    assert_eq!(data.input_depth, Some(2));
    assert_eq!(data.parent_depth, Some(1));
    assert_eq!(
        data.missing,
        vec![super::super::ancestry::Missing {
            message_id: gap2.clone(),
            recipient_role: recipient.to_owned(),
            input_depth: Some(2)
        }]
    );
    // Check every captured actual source is still locked, not only its root.
    for message in [&unrelated, &gap1, &gap2] {
        let mut probe = crate::db::begin(&pool).await.unwrap();
        let error=sqlx::query("SELECT message_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2 FOR UPDATE NOWAIT")
            .bind(tenant).bind(message).execute(&mut *probe).await.unwrap_err();
        assert_eq!(
            error
                .as_database_error()
                .and_then(|error| error.code())
                .as_deref(),
            Some("55P03")
        );
        probe.rollback().await.unwrap();
    }
    finish_tx.send(()).unwrap();
    resolving.await.unwrap();
    let mut released = crate::db::begin(&pool).await.unwrap();
    sqlx::query("SELECT message_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2 FOR UPDATE NOWAIT")
        .bind(tenant).bind(&gap2).execute(&mut *released).await.unwrap();
    released.rollback().await.unwrap();
    assert_eq!(stored_lineage(&pool, tenant, &gap2).await, None);
    assert_eq!(
        admission_effects(&pool, tenant).await,
        (
            before_resolver.0,
            before_resolver.1 + 1,
            before_resolver.2,
            before_resolver.3,
            before_resolver.4
        )
    );

    // A joined lineage snapshot must also be fresh after SOURCE waits. This
    // conflicting-root insert is owned malformed-history data, never authority.
    let mut hint_tx = crate::db::begin(&pool).await.unwrap();
    let source_path =
        super::super::ancestry::capture_in_tx(&mut hint_tx, request.tenant, &gap2, recipient)
            .await
            .unwrap()
            .unwrap();
    hint_tx.rollback().await.unwrap();
    let mut source_owner = crate::db::begin(&pool).await.unwrap();
    let source_owner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *source_owner)
        .await
        .unwrap();
    sqlx::query(
        "SELECT message_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(&gap2)
    .execute(&mut *source_owner)
    .await
    .unwrap();
    let source_pool = pool.clone();
    let tenant_id = request.tenant;
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let source_waiting = tokio::spawn(async move {
        let mut tx = crate::db::begin(&source_pool).await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        pid_tx.send(pid).unwrap();
        let data = source_path
            .lock_and_derive_in_tx(&mut tx, tenant_id)
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        data
    });
    let source_pid = pid_rx.await.unwrap();
    wait_on_query(&pool, source_owner_pid, source_pid, "role_messages").await;
    sqlx::query("INSERT INTO mailbox_message_lineage (tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at) SELECT tenant_id,message_id,recipient_role,$3,1,created_at FROM role_messages WHERE tenant_id=$1 AND message_id=$2")
        .bind(tenant).bind(&gap2).bind(&first).execute(&mut *source_owner).await.unwrap();
    source_owner.commit().await.unwrap();
    assert_eq!(
        stored_lineage(&pool, tenant, &gap2).await,
        Some((first.clone(), Some(1)))
    );
    let changed = source_waiting.await.unwrap();
    assert!(
        changed.is_none(),
        "lineage committed during source wait must reject a switched root: {changed:?}"
    );
    println!("ancestry source-wait witness: actual source wait {source_owner_pid}->{source_pid}; conflicting root committed during wait rejected");

    // Owned malformed-history/boundary fixtures, not actual send permissions.
    let prefix = format!("ancestry_{}", uuid::Uuid::now_v7().simple());
    let cycle_a = format!("{prefix}_a");
    let cycle_b = format!("{prefix}_b");
    let dangling = format!("{prefix}_dangling");
    for (message, parent) in [
        (&cycle_a, &cycle_b),
        (&cycle_b, &cycle_a),
        (&dangling, &format!("{prefix}_absent")),
    ] {
        sqlx::query("INSERT INTO role_messages (message_id,tenant_id,sender_id,recipient_role,kind,body,reply_to,idempotency_key,created_at,expires_at) SELECT $3,tenant_id,sender_id,recipient_role,'reply','owned ancestry fixture',$4,$3,created_at,expires_at FROM role_messages WHERE tenant_id=$1 AND message_id=$2")
            .bind(tenant).bind(&unrelated).bind(message).bind(parent).execute(&pool).await.unwrap();
    }
    // 1,024 missing replies plus the existing anchor exceeds the source bound.
    sqlx::query("INSERT INTO role_messages (message_id,tenant_id,sender_id,recipient_role,kind,body,reply_to,idempotency_key,created_at,expires_at) SELECT $3 || i::text,m.tenant_id,m.sender_id,m.recipient_role,'reply','owned hop fixture',CASE WHEN i=1023 THEN m.message_id ELSE $3 || (i+1)::text END,$3 || i::text,m.created_at,m.expires_at FROM role_messages m CROSS JOIN generate_series(0,1023) i WHERE m.tenant_id=$1 AND m.message_id=$2")
        .bind(tenant).bind(&unrelated).bind(format!("{prefix}_hop_")).execute(&pool).await.unwrap();
    let too_far = format!("{prefix}_hop_0");
    let mut tx = crate::db::begin(&pool).await.unwrap();
    let at_bound = format!("{prefix}_hop_1");
    let bound_path =
        super::super::ancestry::capture_in_tx(&mut tx, request.tenant, &at_bound, recipient)
            .await
            .unwrap()
            .expect("exactly 1024 sources includes a valid existing anchor");
    assert_eq!(bound_path.root(), unrelated);
    for input in [&cycle_a, &dangling, &too_far] {
        assert!(
            super::super::ancestry::capture_in_tx(&mut tx, request.tenant, input, recipient)
                .await
                .unwrap()
                .is_none()
        );
    }
    assert!(
        super::super::ancestry::capture_in_tx(&mut tx, TenantId::new(), &gap2, recipient)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        super::super::ancestry::capture_in_tx(&mut tx, request.tenant, &gap2, sender)
            .await
            .unwrap()
            .is_none()
    );
    tx.rollback().await.unwrap();
    println!("ancestry data witness: root wait {resolver_owner_pid}->{resolver_pid}; fresh intermediate lineage, all source locks retained/released, no data writes, scoped cycle/missing/hop refusal");

    // Owned arithmetic-boundary snapshot, not proof of 2^32 real ancestors.
    // The actual parent/source/root keys remain scoped; no handling is seeded.
    sqlx::query("INSERT INTO mailbox_message_lineage (tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at) VALUES($1,$2,$3,$4,4294967295,clock_timestamp())")
        .bind(tenant).bind(unknown.as_str()).bind(recipient).bind(&unrelated).execute(&pool).await.unwrap();
    let before_manual = admission_effects(&pool, tenant).await;
    let stopped = source(
        &client,
        &base,
        sender,
        recipient,
        "manual-depth-overflow",
        Some(unknown.as_str()),
    )
    .await;
    assert_eq!(
        stored_lineage(&pool, tenant, &stopped).await,
        Some((unrelated.clone(), None))
    );
    let descendant = source(
        &client,
        &base,
        sender,
        recipient,
        "manual-stop-descendant",
        Some(&stopped),
    )
    .await;
    assert_eq!(
        stored_lineage(&pool, tenant, &descendant).await,
        Some((unrelated.clone(), None))
    );
    let mut stopped_tx = crate::db::begin(&pool).await.unwrap();
    let stopped_path = super::super::ancestry::capture_in_tx(
        &mut stopped_tx,
        request.tenant,
        &descendant,
        recipient,
    )
    .await
    .unwrap()
    .unwrap();
    let stopped_data = stopped_path
        .lock_and_derive_in_tx(&mut stopped_tx, request.tenant)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stopped_data.input_depth, None);
    assert!(stopped_data.missing.is_empty());
    stopped_tx.rollback().await.unwrap();
    let after_manual = admission_effects(&pool, tenant).await;
    assert_eq!(
        after_manual,
        (
            before_manual.0,
            before_manual.1 + 2,
            before_manual.2,
            before_manual.3,
            before_manual.4
        )
    );
    let descendant = MailboxMessageRef::new(descendant).unwrap();
    let refused = Request {
        input: &descendant,
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    assert_eq!(
        admitted_outcome(&pool, &refused).await,
        Outcome::Refused(Refusal::DepthStopped)
    );
    assert_eq!(admission_effects(&pool, tenant).await, after_manual);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("mailbox admission witness: observed allocation wait {winner_pid}->{contender_pid}; atomic rollback/commit/once, fresh authority, inherited original caps/depth, unknown ancestry and incomplete history; manual root-before-quota {root_owner_pid}->{known_pid}, captured absence quota {quota_owner_pid}->{late_pid}, replay and stopped descendants checked");
}

pub(crate) mod breaker;
