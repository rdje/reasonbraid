//! Real signed caller and public messages/policy. H boundary/grant setup is
//! explicit fixture data, not new issuer authority or channel9/BODY proof.
use super::*;
use crate::mailbox::{
    claim::{
        self,
        first::{self, NoAdmission, Outcome},
        Error, Request,
    },
    reservation,
};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, RequestId, RiskClass, TargetSelector,
    UtcTimestamp,
};
use std::sync::atomic::AtomicUsize;
use time::OffsetDateTime;

#[derive(Clone)]
struct Session {
    state: Arc<NodeChannelState>,
    node: String,
    token: String,
    epoch: i64,
}
#[derive(Debug, PartialEq, Eq)]
struct Witness {
    command: String,
    input: String,
    node: String,
    epoch: i64,
    xid: i64,
}
impl Session {
    async fn run(
        &self,
        request: Request,
        pool: PgPool,
        calls: Arc<AtomicUsize>,
        fail: bool,
    ) -> Result<Outcome<Witness>, Error> {
        let key = request.request_id;
        first::admit(&self.state,&self.node,&self.token,self.epoch,request,move |mut exposure| {
            Box::pin(async move {
                calls.fetch_add(1,Ordering::SeqCst);
                let stored=exposure.stored().clone();
                let exposed_at = exposure.exposed_at();
                let at = crate::db::encode_utc_timestamp(exposed_at)?;
                let visible:i64=sqlx::query_scalar("SELECT count(*) FROM mailbox_commands WHERE command_id=$1")
                    .bind(&stored.command_id).fetch_one(&pool).await?;
                assert_eq!(visible,0,"actual original command remains uncommitted during callback");
                let binding:(String,i64,OffsetDateTime)=sqlx::query_as("SELECT node_id,lease_epoch,bound_at FROM mailbox_local_bindings WHERE command_id=$1 AND tenant_id=$2")
                    .bind(&stored.command_id).bind(&stored.tenant_id).fetch_one(&mut **exposure.transaction()).await?;
                assert_eq!(binding,(stored.node_id.clone(),stored.lease_epoch,at),"actual new original binding precedes callback");
                let receipt:(String,String,i64,String,OffsetDateTime)=sqlx::query_as("SELECT command_id,node_id,issuing_lease_epoch,authz_ref,decided_at FROM mailbox_claim_receipts WHERE request_id=$1 AND tenant_id=$2 AND result='offered'")
                    .bind(key.to_string()).bind(&stored.tenant_id).fetch_one(&mut **exposure.transaction()).await?;
                assert_eq!(receipt,(stored.command_id.clone(),stored.node_id.clone(),stored.lease_epoch,stored.authz_ref.clone(),at));
                let stamps:(i64,i64,OffsetDateTime,String)=sqlx::query_as("SELECT txid_current(),c.xmin::text::bigint,r.decided_at,r.decision FROM mailbox_commands c JOIN authorization_records r ON r.record_id=c.authz_ref AND r.tenant_id=c.tenant_id WHERE c.command_id=$1")
                    .bind(&stored.command_id).fetch_one(&mut **exposure.transaction()).await?;
                assert_eq!(stamps.0,stamps.1,"actual creating transaction, not copied metadata");
                assert_eq!(stamps.2.unix_timestamp_nanos(), stored.issued_at.unix_nanoseconds());
                assert_eq!(stamps.3,"allowed");
                assert!(exposed_at >= stored.issued_at && exposed_at < stored.expires_at);
                if fail {return Err(Error::Incomplete);}
                Ok(Witness{command:stored.command_id,input:stored.input_message_id,node:stored.node_id,epoch:stored.lease_epoch,xid:stamps.0})
            })
        }).await
    }
}
fn request() -> Request {
    Request {
        request_id: RequestId::new(),
    }
}
async fn send(
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    recipient: &str,
    key: &str,
) -> String {
    let r=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":recipient,"kind":"question","body":format!("untrusted question {key}"),"idempotency_key":key})).send().await.unwrap();
    assert_eq!(r.status(), 201);
    r.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned()
}
async fn counts(pool: &PgPool, tenant: &str) -> [i64; 8] {
    let row:(i64,i64,i64,i64,i64,i64,i64,i64)=sqlx::query_as(
        "SELECT (SELECT count(*) FROM mailbox_roots WHERE tenant_id=$1),
        (SELECT count(*) FROM mailbox_message_lineage WHERE tenant_id=$1),
        (SELECT count(*) FROM mailbox_handlings WHERE tenant_id=$1),
        (SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1),
        (SELECT count(*) FROM mailbox_command_accounting WHERE tenant_id=$1),
        (SELECT count(*) FROM mailbox_local_bindings WHERE tenant_id=$1),
        (SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1),
        (SELECT count(*) FROM authorization_records WHERE tenant_id=$1 AND action='message_handle')")
        .bind(tenant).fetch_one(pool).await.unwrap();
    [row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7]
}
async fn block_source<'a>(pool: &'a PgPool, input: &str) -> (Transaction<'a, Postgres>, i32) {
    let mut tx = crate::db::begin(pool).await.unwrap();
    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    sqlx::query("SELECT message_id FROM role_messages WHERE message_id=$1 FOR UPDATE")
        .bind(input)
        .execute(&mut *tx)
        .await
        .unwrap();
    (tx, pid)
}
async fn waiting<T>(
    pool: &PgPool,
    holder: i32,
    job: &tokio::task::JoinHandle<T>,
    pattern: &str,
) -> i32 {
    tokio::time::timeout(Duration::from_secs(4),async {
        loop {
            assert!(!job.is_finished(),"actual source operation must queue");
            let pid:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE $2 LIMIT 1")
                .bind(holder).bind(pattern).fetch_optional(pool).await.unwrap();
            if let Some(pid)=pid {return pid;}
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap()
}

#[tokio::test]
async fn first_candidate_uses_original_transaction_and_rolls_back_after_waits() {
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
        json!({"kind":"human","name":"first-admission-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let principal = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"first-admission-recipient","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"first-admission-sender","tenant_id":tenant}),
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
    let calls = Arc::new(AtomicUsize::new(0));
    assert!(matches!(
        session
            .run(request(), pool.clone(), calls.clone(), false)
            .await
            .unwrap(),
        Outcome::Denied { .. }
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(&counts(&pool, tenant).await[..7], &[0; 7]);
    // Finite explicit H fixture, not a legitimate issuer qualification.
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("first-admission-{role}"),
        boundary_id: boundary,
        tenant_id: tenant.parse().unwrap(),
        issuer: principal.parse().unwrap(),
        subject: GrantSubject::Role(role.parse().unwrap()),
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
    crate::authority::create_grant(&pool, &grant).await.unwrap();
    let until: OffsetDateTime =
        sqlx::query_scalar("SELECT date_trunc('second',clock_timestamp()+interval '20 minutes')")
            .fetch_one(&pool)
            .await
            .unwrap();
    let policy=client.post(format!("{base}/v1/admin/mailbox/policies")).header(crate::PRINCIPAL_HEADER,principal)
        .json(&json!({"tenant_id":tenant,"recipient_role":role,"expected_version":null,"reason":"original admission control",
            "config":{"enabled":true,"total_dimensions":{"calls":100,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":100},
            "per_attempt":{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1},
            "per_root":{"calls":10,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":10},"max_reply_depth":4,"max_concurrent":8,
            "expires_at":policy_expiry_wire(until)}})).send().await.unwrap();
    assert_eq!(policy.status(), 201);
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    let old_empty = request();
    let old = match claim::empty(&state, role, &session.token, epoch, old_empty.clone())
        .await
        .unwrap()
    {
        claim::Outcome::Empty {
            receipt,
            replayed: false,
        } => receipt,
        other => panic!("original empty: {other:?}"),
    };
    assert!(matches!(
        session
            .run(request(), pool.clone(), calls.clone(), false)
            .await
            .unwrap(),
        Outcome::NotAdmitted(NoAdmission::NoPotentialSource)
    ));
    assert_eq!(
        counts(&pool, tenant).await[6],
        1,
        "no potential DATA creates no terminal claim result"
    );
    let input = send(&client, &base, sender, role, "original").await;
    let key = request();
    let offered = match session
        .run(key.clone(), pool.clone(), calls.clone(), false)
        .await
        .unwrap()
    {
        Outcome::Original { receipt, value } => {
            assert_eq!(value.input, input);
            assert_eq!(value.node, role);
            assert_eq!(value.epoch, epoch);
            assert!(value.xid > 0);
            assert_eq!(receipt.command_id.to_string(), value.command);
            receipt
        }
        other => panic!("actual original: {other:?}"),
    };
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    type StoredBindingRow = (
        String,
        i64,
        OffsetDateTime,
        String,
        Option<OffsetDateTime>,
        OffsetDateTime,
        OffsetDateTime,
    );
    let binding: StoredBindingRow = sqlx::query_as(
        "SELECT b.node_id,b.lease_epoch,b.bound_at,a.state,a.exposed_at,c.expires_at,l.lease_expires_at
        FROM mailbox_local_bindings b JOIN mailbox_commands c USING(command_id,tenant_id)
        JOIN mailbox_command_accounting a USING(command_id,tenant_id) JOIN node_leases l ON l.node_id=b.node_id WHERE b.command_id=$1")
        .bind(offered.command_id.to_string()).fetch_one(&pool).await.unwrap();
    let exposed_at = binding.2.unix_timestamp_nanos();
    let accounting_exposed_at = binding.4.map(OffsetDateTime::unix_timestamp_nanos);
    assert_eq!(
        (
            binding.0.as_str(),
            binding.1,
            exposed_at,
            binding.3.as_str(),
            accounting_exposed_at
        ),
        (
            role,
            epoch,
            offered.decided_at.unix_nanoseconds(),
            "offered",
            Some(offered.decided_at.unix_nanoseconds())
        )
    );
    assert!(binding.5 <= binding.6);
    assert_eq!(offered.decided_at.unix_nanoseconds() % 1_000, 0);
    let before = counts(&pool, tenant).await;
    assert!(matches!(
        session.run(key, pool.clone(), calls.clone(), false).await.unwrap(),
        Outcome::OfferedReplay(receipt) if receipt == offered
    ));
    let after = counts(&pool, tenant).await;
    assert_eq!(
        &after[..7],
        &before[..7],
        "replay changes no paid/claim/binding data"
    );
    assert!(
        after[7] > before[7],
        "successful replay retains current Handle audits"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        session
            .run(old_empty, pool.clone(), calls.clone(), false)
            .await
            .unwrap(),
        Outcome::EmptyReplay(old)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let failed_input = send(&client, &base, sender, role, "callback-and-storage-fault").await;
    let before = counts(&pool, tenant).await;
    assert!(matches!(
        session
            .run(request(), pool.clone(), calls.clone(), true)
            .await,
        Err(Error::Incomplete)
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        counts(&pool, tenant).await,
        before,
        "callback error rolls back every provisional family and H audit"
    );
    let fault = request();
    let ddl=format!("CREATE FUNCTION first_admission_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.request_id='{}' THEN RAISE EXCEPTION 'owned original receipt fault' USING ERRCODE='23514'; END IF; RETURN NEW; END $$",fault.request_id);
    sqlx::query(&ddl).execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER first_admission_fault BEFORE INSERT ON mailbox_claim_receipts FOR EACH ROW EXECUTE FUNCTION first_admission_fault()")
        .execute(&pool).await.unwrap();
    let failed = session.run(fault, pool.clone(), calls.clone(), false).await;
    let Err(Error::Caller(MailboxCallerError::Guard(GuardError::Storage(error)))) = failed else {
        panic!("original SQL error: {failed:?}")
    };
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    assert_eq!(counts(&pool, tenant).await, before);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "receipt SQL failure precedes original callback"
    );
    sqlx::query("DROP TRIGGER first_admission_fault ON mailbox_claim_receipts")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION first_admission_fault()")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        client
            .post(format!("{base}/v1/messages/{failed_input}/ack"))
            .header(crate::PRINCIPAL_HEADER, role)
            .query(&[("allow_unread", true)])
            .send()
            .await
            .unwrap()
            .status(),
        200
    );

    let ack_input = send(&client, &base, sender, role, "manual-ack-wins").await;
    let (holder, pid) = block_source(&pool, &ack_input).await;
    let ack = {
        let client = client.clone();
        let url = format!("{base}/v1/messages/{ack_input}/ack");
        let role = role.to_owned();
        tokio::spawn(async move {
            client
                .post(url)
                .header(crate::PRINCIPAL_HEADER, role)
                .query(&[("allow_unread", true)])
                .send()
                .await
                .unwrap()
                .status()
        })
    };
    let ack_waiter = waiting(&pool, pid, &ack, "%role_messages%FOR UPDATE%").await;
    let worker = {
        let session = session.clone();
        let pool = pool.clone();
        let calls = calls.clone();
        tokio::spawn(async move { session.run(request(), pool, calls, false).await })
    };
    let waiter = waiting(&pool, ack_waiter, &worker, "%FOR UPDATE OF m%").await;
    let before = counts(&pool, tenant).await;
    holder.commit().await.unwrap();
    assert_eq!(ack.await.unwrap(), 200);
    assert!(matches!(
        worker.await.unwrap().unwrap(),
        Outcome::NotAdmitted(NoAdmission::Refused {
            reason: reservation::Refusal::InputAcknowledged,
            ..
        })
    ));
    assert_eq!(&counts(&pool, tenant).await[..7], &before[..7]);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    println!("actual manual ACK wait holder={pid} ack={ack_waiter} original={waiter}; no new original owner");

    let timed_input = send(&client, &base, sender, role, "post-wait-h-and-session").await;
    let ends:OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
        .bind(&grant.grant_id).fetch_one(&pool).await.unwrap();
    let (holder, pid) = block_source(&pool, &timed_input).await;
    let worker = {
        let session = session.clone();
        let pool = pool.clone();
        let calls = calls.clone();
        tokio::spawn(async move { session.run(request(), pool, calls, false).await })
    };
    let waiter = waiting(&pool, pid, &worker, "%FOR UPDATE OF m%").await;
    let before = counts(&pool, tenant).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(ends, "expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    let denied = match worker.await.unwrap().unwrap() {
        Outcome::NotAdmitted(NoAdmission::Refused {
            reason: reservation::Refusal::Authorization { record_id, .. },
            ..
        }) => record_id,
        other => panic!("fresh H after actual source wait: {other:?}"),
    };
    let at: OffsetDateTime = sqlx::query_scalar(
        "SELECT decided_at FROM authorization_records WHERE record_id=$1 AND decision='denied'",
    )
    .bind(denied)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(at >= ends);
    assert_eq!(&counts(&pool, tenant).await[..7], &before[..7]);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    println!(
        "actual admission H-expiry source wait holder={pid} waiter={waiter}, denied after expiry"
    );
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '30 minutes' WHERE grant_id=$1").bind(&grant.grant_id).execute(&pool).await.unwrap();
    let ends:OffsetDateTime=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at")
        .bind(role).fetch_one(&pool).await.unwrap();
    let (holder, pid) = block_source(&pool, &timed_input).await;
    let worker = {
        let session = session.clone();
        let pool = pool.clone();
        let calls = calls.clone();
        tokio::spawn(async move { session.run(request(), pool, calls, false).await })
    };
    let waiter = waiting(&pool, pid, &worker, "%FOR UPDATE OF m%").await;
    let before = counts(&pool, tenant).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(ends, "lease_expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    assert!(matches!(
        worker.await.unwrap(),
        Err(Error::Caller(MailboxCallerError::Ineligible))
    ));
    assert_eq!(
        counts(&pool, tenant).await,
        before,
        "final original caller refusal rolls back all provisional writes and H audits"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let acked: bool = sqlx::query_scalar(
        "SELECT acknowledged_at IS NOT NULL FROM role_messages WHERE message_id=$1",
    )
    .bind(&input)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!acked, "offer does not ACK its input");
    let _ = channel;
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("actual original first admission witness: signed role-derived node/epoch/lease cap, first source, same creating transaction/original H/exposure stamp, local binding and once offer, confirmed commit and no input ACK; exact replay refuses new owner, old Empty stays original, callback/SQL23514 whole rollback; actual ACK/H/session waits, final lease holder={pid} waiter={waiter}; no BODY/9wire/provider/full-selection claim");
}
