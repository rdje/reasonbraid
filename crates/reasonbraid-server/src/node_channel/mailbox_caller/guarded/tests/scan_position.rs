//! Signed caller/store control. Explicit H setup is fixture authority, not a
//! qualified issuer, complete selector, paid original or activated channel9.
use super::*;
use crate::mailbox::claim::{
    self,
    scan::{self, Move, Open},
    sources::{self, Cursor},
};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, RiskClass, TargetSelector, UtcTimestamp,
};

#[path = "../../../../../tests/support/cleanup.rs"]
mod pg_cleanup;

#[derive(Clone)]
struct Session {
    state: Arc<NodeChannelState>,
    node: String,
    token: String,
    epoch: i64,
}
#[derive(Clone, Copy)]
enum Action {
    Keep,
    Restore,
    Fail,
}
#[derive(Debug, PartialEq, Eq)]
enum ResultData {
    Denied,
    Stored(Option<Cursor>),
}
impl Session {
    async fn read(&self) -> Result<ResultData, claim::Error> {
        self.state
            .with_mailbox_caller(&self.node, &self.token, self.epoch, |mut caller| {
                Box::pin(async move {
                    match scan::open(&mut caller).await? {
                        Open::Opened(position) => {
                            let cursor = position.cursor()?;
                            position.finish();
                            Ok(ResultData::Stored(cursor))
                        }
                        Open::Denied { record_id, reason } => {
                            assert!(!record_id.is_empty() && !reason.is_empty());
                            Ok(ResultData::Denied)
                        }
                    }
                })
            })
            .await
    }

    async fn capture(&self) -> Cursor {
        self.state
            .with_mailbox_caller(&self.node, &self.token, self.epoch, |mut caller| {
                Box::pin(async move {
                    match sources::capture_in_caller(&mut caller, None).await? {
                        sources::Outcome::Captured { page, .. } => {
                            Ok::<_, claim::Error>(page.first_cursor.unwrap())
                        }
                        _ => panic!("fixture H must permit actual source capture"),
                    }
                })
            })
            .await
            .unwrap()
    }

    async fn run(&self, next: Option<Cursor>, action: Action) -> Result<ResultData, claim::Error> {
        let pool = self.state.pool.clone();
        self.state.with_mailbox_caller(&self.node, &self.token, self.epoch, move |mut caller| {
            Box::pin(async move {
                let position = match scan::open(&mut caller).await? {
                    Open::Opened(position) => position,
                    Open::Denied { record_id, reason } => {
                        assert!(!record_id.is_empty() && !reason.is_empty());
                        return Ok(ResultData::Denied);
                    }
                };
                let mut position = match position.advance(next.as_ref()).await? {
                    Move::Moved(position) => position,
                    Move::Denied { record_id, reason } => {
                        assert!(!record_id.is_empty() && !reason.is_empty());
                        return Ok(ResultData::Denied);
                    }
                };
                let tenant = position.caller().route().tenant_id().to_string();
                let role = position.caller().route().role_id().to_string();
                let stamps:(i64,i64,String)=sqlx::query_as("SELECT txid_current(),s.xmin::text::bigint,a.decision FROM mailbox_scan_positions s JOIN authorization_records a ON (a.record_id,a.tenant_id)=(s.authz_ref,s.tenant_id) WHERE s.tenant_id=$1 AND s.recipient_role=$2")
                    .bind(&tenant).bind(&role).fetch_one(&mut **position.caller().transaction()?).await?;
                assert_eq!(stamps.0,stamps.1,"actual metadata mutation uses the creating transaction");
                assert_eq!(stamps.2,"allowed");
                let visible:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_scan_positions WHERE tenant_id=$1 AND recipient_role=$2 AND xmin::text::bigint=$3)")
                    .bind(&tenant).bind(&role).bind(stamps.0).fetch_one(&pool).await?;
                assert!(!visible,"pool cannot observe this transaction's provisional cursor write");
                let cursor=position.cursor()?;
                match action {
                    Action::Keep => position.finish(),
                    Action::Restore => position.restore().await?,
                    Action::Fail => return Err(claim::Error::Incomplete),
                }
                Ok(ResultData::Stored(cursor))
            })
        }).await
    }
}
type Stored = (Option<time::OffsetDateTime>, Option<String>, String);
async fn stored(pool: &PgPool, tenant: &str, role: &str) -> Option<Stored> {
    sqlx::query_as("SELECT cursor_created_at,cursor_message_id,authz_ref FROM mailbox_scan_positions WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(tenant).bind(role).fetch_optional(pool).await.unwrap()
}
async fn schema_refuses(pool: &PgPool, statement: &str, code: &str) {
    let mut tx = crate::db::begin(pool).await.unwrap();
    let error = sqlx::query(statement).execute(&mut *tx).await.unwrap_err();
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some(code)
    );
    tx.rollback().await.unwrap();
}
async fn transfer(pool: &PgPool, tenant: &str, role: &str) {
    use crate::{site_authority, tenant_export};
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-scan-position", "identities").unwrap();
    let identity = tenant_export::ExportIdentity::load_or_create(&fixture.join("a.pk8")).unwrap();
    let reason = |text: &str| site_authority::Reason::new(text).unwrap();
    let (_, bytes) = site_authority::export_tenant(
        pool,
        tenant,
        &identity,
        &reason("Carry guarded scan ordering data"),
    )
    .await
    .unwrap();
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        bundle["rows"]["mailbox_scan_positions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(bundle["rows"].get("mailbox_local_bindings").is_none());
    let database = format!("rb_scan_site_b_{}", uuid::Uuid::now_v7().simple());
    sqlx::query(&format!("CREATE DATABASE {database}"))
        .execute(pool)
        .await
        .unwrap();
    let b = PgPool::connect_with((*pool.connect_options()).clone().database(&database))
        .await
        .unwrap();
    sqlx::migrate!("../../migrations").run(&b).await.unwrap();
    site_authority::trust_exporter(
        &b,
        &identity.public_key(),
        &reason("Trust the explicit test source"),
    )
    .await
    .unwrap();
    site_authority::import_tenant(&b, &bytes, &reason("Import guarded scan ordering data"))
        .await
        .unwrap();
    assert_eq!(
        stored(&b, tenant, role).await,
        stored(pool, tenant, role).await
    );
    assert_eq!(
        tenant_export::collect(&b, tenant).await.unwrap(),
        tenant_export::collect(pool, tenant).await.unwrap(),
        "exact carried rows including existing H traces/grants, without new authority"
    );
    let local:(i64,i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM mailbox_local_bindings),(SELECT count(*) FROM nodes),(SELECT count(*) FROM mailbox_commands),(SELECT count(*) FROM mailbox_handlings)")
        .fetch_one(&b).await.unwrap();
    assert_eq!(
        local,
        (0, 0, 0, 0),
        "imported ordering cannot supply an execution owner"
    );
    b.close().await;
    sqlx::query(&format!("DROP DATABASE {database}"))
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn scan_position_is_guarded_restorable_and_portable_after_real_wait() {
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
    let human = enroll(&client, &base, json!({"kind":"human","name":"scan-owner"})).await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"scan-recipient","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"scan-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, role).await;
    let session = Session {
        state: state.clone(),
        node: role.into(),
        token,
        epoch,
    };
    assert_eq!(
        session.run(None, Action::Keep).await.unwrap(),
        ResultData::Denied
    );
    assert!(
        stored(&pool, tenant, role).await.is_none(),
        "default no H creates no position"
    );
    // Explicit finite fixture H; neither a new legitimate issuer nor an API activation.
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    for subject in [role, sender] {
        let grant = AuthorityGrant {
            grant_id: format!("scan-position-{subject}"),
            boundary_id: boundary.clone(),
            tenant_id: tenant.parse().unwrap(),
            issuer: owner.parse().unwrap(),
            subject: GrantSubject::Role(subject.parse().unwrap()),
            actions: vec![GrantAction::MessageHandle],
            selector: TargetSelector::TenantWide,
            risk_ceiling: RiskClass::Low,
            spend_limits: None,
            auto_bounds: None,
            decision_rule_constraints: None,
            conditions: None,
            delegable: false,
            valid_from: UtcTimestamp::now(),
            expires_at: UtcTimestamp::now().checked_add_millis(1_200_000).unwrap(),
            status: GrantStatus::Active,
        };
        crate::authority::create_grant(&pool, &grant).await.unwrap();
    }
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    let response=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":role,"kind":"question","body":"untrusted scan input","idempotency_key":"scan-position"})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    let message = response.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let cursor = session.capture().await;
    assert_eq!(
        session
            .run(Some(cursor.clone()), Action::Keep)
            .await
            .unwrap(),
        ResultData::Stored(Some(cursor.clone()))
    );
    let baseline = stored(&pool, tenant, role).await.unwrap();
    assert_eq!(
        session.read().await.unwrap(),
        ResultData::Stored(Some(cursor.clone()))
    );
    let actual: (time::OffsetDateTime, String) =
        sqlx::query_as("SELECT created_at,message_id FROM role_messages WHERE message_id=$1")
            .bind(&message)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        (baseline.0, baseline.1.clone()),
        (Some(actual.0), Some(actual.1)),
        "exact stored SQL timestamp and opaque source reference"
    );
    session.run(None, Action::Restore).await.unwrap();
    assert_eq!(stored(&pool, tenant, role).await, Some(baseline.clone()));
    assert!(matches!(
        session.run(None, Action::Fail).await,
        Err(claim::Error::Incomplete)
    ));
    assert_eq!(stored(&pool, tenant, role).await, Some(baseline.clone()));
    // Missing progress is legitimately a fresh start; restore deletes only this actual seed.
    sqlx::query("DELETE FROM mailbox_scan_positions WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(tenant)
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();
    session
        .run(Some(cursor.clone()), Action::Restore)
        .await
        .unwrap();
    assert!(stored(&pool, tenant, role).await.is_none());
    session
        .run(Some(cursor.clone()), Action::Keep)
        .await
        .unwrap();
    let baseline = stored(&pool, tenant, role).await.unwrap();
    let (other_channel, other_token, other_epoch, _) =
        registered_session(&pool, &base, tenant, sender).await;
    let other = Session {
        state: state.clone(),
        node: sender.into(),
        token: other_token,
        epoch: other_epoch,
    };
    let response=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,role)
        .json(&json!({"recipient_role":sender,"kind":"question","body":"other scoped input","idempotency_key":"scan-other"})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    let foreign = other.capture().await;
    assert!(matches!(
        session.run(Some(foreign), Action::Keep).await,
        Err(claim::Error::CursorScope)
    ));
    assert_eq!(stored(&pool, tenant, role).await, Some(baseline.clone()));
    assert!(stored(&pool, tenant, sender).await.is_none());
    for (statement, code) in [
        (
            "UPDATE mailbox_scan_positions SET cursor_created_at='infinity'",
            "23514",
        ),
        (
            "UPDATE mailbox_scan_positions SET cursor_message_id=NULL",
            "23514",
        ),
        (
            "UPDATE mailbox_scan_positions SET cursor_message_id=''",
            "23514",
        ),
        (
            "UPDATE mailbox_scan_positions SET authz_ref='missing-scan-audit'",
            "23503",
        ),
    ] {
        schema_refuses(&pool, statement, code).await;
    }
    let until:time::OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
        .bind(format!("scan-position-{role}")).fetch_one(&pool).await.unwrap();
    let mut holder = crate::db::begin(&pool).await.unwrap();
    sqlx::query("SELECT recipient_role FROM mailbox_scan_positions WHERE tenant_id=$1 AND recipient_role=$2 FOR UPDATE")
        .bind(tenant).bind(role).execute(&mut *holder).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let worker = session.clone();
    let job = tokio::spawn(async move { worker.read().await });
    let waiter=tokio::time::timeout(Duration::from_secs(4),async {
        loop {
            assert!(!job.is_finished(),"actual position row wait must occur");
            let pid:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%mailbox_scan_positions%' LIMIT 1")
                .bind(holder_pid).fetch_optional(&pool).await.unwrap();
            if let Some(pid)=pid {break pid;}
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    expired(
        &pool,
        crate::db::decode_utc_timestamp(until, "expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    assert_eq!(
        job.await.unwrap().unwrap(),
        ResultData::Denied,
        "fresh H after actual row wait refuses old permission"
    );
    assert_eq!(stored(&pool, tenant, role).await, Some(baseline));
    let live:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM node_leases l JOIN enrollment_boundaries b ON b.tenant_id=$1 WHERE l.node_id=$2 AND l.lease_expires_at>clock_timestamp() AND b.expires_at>clock_timestamp() AND b.status='active')")
        .bind(tenant).bind(role).fetch_one(&pool).await.unwrap();
    assert!(live, "H expired while actual parent/session remained live");
    transfer(&pool, tenant, role).await;
    let paid:(i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_handlings WHERE tenant_id=$1)").bind(tenant).fetch_one(&pool).await.unwrap();
    assert_eq!(paid, (0, 0, 0));
    pg_cleanup::delete_tables(
        &pool,
        &[
            "mailbox_corrections",
            "mailbox_answers",
            "mailbox_claim_receipts",
            "mailbox_report_receipts",
            "mailbox_command_accounting",
            "mailbox_local_bindings",
            "mailbox_commands",
            "mailbox_handlings",
            "mailbox_message_lineage",
            "mailbox_scan_positions",
            "quota_events",
        ],
    )
    .await
    .unwrap();
    assert!(
        stored(&pool, tenant, role).await.is_none(),
        "owned child-table cleanup removes the portable hint"
    );
    drop((channel, other_channel));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("scan position witness: actual signed caller, current H/own scope, creating tx and uncommitted visibility, exact SQL cursor, restore existing/absence and whole rollback, schema refusals, holder={holder_pid} waiter={waiter} H expiry after actual row wait, exact public tenant transfer without execution owner; complete selector/body/channel9 pending");
}
