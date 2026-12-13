//! Signed actual controller; H/root metadata setup is explicit fixture data.
//! No provider, BODY, legitimate issuer, complete replay or channel9 proof.
use super::*;
use crate::mailbox::claim::{
    select::{self, Outcome},
    Error, Request,
};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, RequestId, RiskClass, TargetSelector,
    UtcTimestamp,
};
use std::sync::atomic::AtomicUsize;

#[derive(Clone)]
struct Session {
    state: Arc<NodeChannelState>,
    node: String,
    token: String,
    epoch: i64,
}
#[derive(Debug, PartialEq, Eq)]
struct Witness {
    input: String,
    marker: String,
    xid: i64,
}
impl Session {
    async fn run(
        &self,
        key: RequestId,
        calls: Arc<AtomicUsize>,
        previous: Option<String>,
    ) -> Result<Outcome<Witness>, Error> {
        let pool = self.state.pool.clone();
        // Moving the Box out inside the callback makes it FnOnce. Neither a
        // cloned closure nor reconstructed result can satisfy this ownership.
        let marker = Box::new(format!("actual-once-{key}"));
        select::admit(&self.state,&self.node,&self.token,self.epoch,Request{request_id:key},move |mut exposure| {
            let marker=*marker;
            Box::pin(async move {
                calls.fetch_add(1,Ordering::SeqCst);
                let stored=exposure.stored().clone();
                let xid:(i64,i64)=sqlx::query_as("SELECT txid_current(),xmin::text::bigint FROM mailbox_commands WHERE tenant_id=$1 AND command_id=$2")
                    .bind(&stored.tenant_id).bind(&stored.command_id).fetch_one(&mut **exposure.transaction()).await?;
                assert_eq!(xid.0,xid.1,"actual paid creating transaction");
                let invisible:i64=sqlx::query_scalar("SELECT count(*) FROM mailbox_commands WHERE command_id=$1")
                    .bind(&stored.command_id).fetch_one(&pool).await?;
                assert_eq!(invisible,0);
                let local:(String,i64,time::OffsetDateTime)=sqlx::query_as("SELECT node_id,lease_epoch,bound_at FROM mailbox_local_bindings WHERE command_id=$1")
                    .bind(&stored.command_id).fetch_one(&mut **exposure.transaction()).await?;
                let at = crate::db::encode_utc_timestamp(exposure.exposed_at())?;
                assert_eq!(local,(stored.node_id.clone(),stored.lease_epoch,at));
                let receipt:(String,String,time::OffsetDateTime)=sqlx::query_as("SELECT command_id,authz_ref,decided_at FROM mailbox_claim_receipts WHERE request_id=$1 AND tenant_id=$2")
                    .bind(key.to_string()).bind(&stored.tenant_id).fetch_one(&mut **exposure.transaction()).await?;
                assert_eq!(receipt,(stored.command_id.clone(),stored.authz_ref.clone(),at));
                if let Some(previous)=previous {
                    let committed:Option<String>=sqlx::query_scalar("SELECT cursor_message_id FROM mailbox_scan_positions WHERE tenant_id=$1 AND recipient_role=$2")
                        .bind(&stored.tenant_id).bind(&stored.recipient_role).fetch_one(&pool).await?;
                    assert_eq!(committed,Some(previous.clone()),"previous no-offer cursor COMMITTED before this original");
                    sqlx::query("SELECT root_message_id FROM mailbox_roots WHERE tenant_id=$1 AND root_message_id=$2 FOR UPDATE NOWAIT")
                        .bind(&stored.tenant_id).bind(previous).fetch_one(&pool).await?;
                }
                Ok(Witness{input:stored.input_message_id,marker,xid:xid.0})
            })
        }).await
    }
}
async fn send(
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    recipient: &str,
    key: &str,
) -> String {
    let response=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":recipient,"kind":"question","body":format!("untrusted {key}"),"idempotency_key":key})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    response.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned()
}
async fn cursor(pool: &PgPool, tenant: &str, recipient: &str) -> Option<String> {
    sqlx::query_scalar("SELECT cursor_message_id FROM mailbox_scan_positions WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(tenant).bind(recipient).fetch_one(pool).await.unwrap()
}
async fn counts(pool: &PgPool, tenant: &str) -> (i64, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_handlings WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1)")
        .bind(tenant).fetch_one(pool).await.unwrap()
}

#[tokio::test]
async fn bounded_selection_retains_original_callback_only_across_confirmed_probes() {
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
        json!({"kind":"human","name":"selection-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"selection-recipient","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"selection-sender","tenant_id":tenant}),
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
            .run(RequestId::new(), calls.clone(), None)
            .await
            .unwrap(),
        Outcome::Denied { .. }
    ));
    assert_eq!(counts(&pool, tenant).await, (0, 0, 0));
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("selection-{role}"),
        boundary_id: boundary,
        tenant_id: tenant.parse().unwrap(),
        issuer: owner.parse().unwrap(),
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
        expires_at: UtcTimestamp::now().checked_add_millis(1_200_000).unwrap(),
        status: GrantStatus::Active,
    };
    crate::authority::create_grant(&pool, &grant).await.unwrap();
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    let empty_key = RequestId::new();
    let empty = match session.run(empty_key, calls.clone(), None).await.unwrap() {
        Outcome::Empty {
            receipt,
            replayed: false,
        } => receipt,
        other => panic!("actual raw empty: {other:?}"),
    };
    // A live unsupported person-source is still readable, never a false Empty.
    let unsupported = send(&client, &base, owner, role, "person-source").await;
    assert!(matches!(
        session.run(RequestId::new(), calls.clone(), None).await,
        Err(Error::NonEmpty)
    ));
    assert_eq!(counts(&pool, tenant).await, (0, 0, 1));
    assert!(
        matches!(session.run(empty_key,calls.clone(),None).await.unwrap(),Outcome::Empty{receipt,replayed:true} if receipt==empty)
    );
    let response = client
        .post(format!("{base}/v1/messages/{unsupported}/ack"))
        .header(crate::PRINCIPAL_HEADER, role)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let response=client.post(format!("{base}/v1/admin/mailbox/policies")).header(crate::PRINCIPAL_HEADER,owner)
        .json(&json!({"tenant_id":tenant,"recipient_role":role,"expected_version":null,"reason":"bounded actual selection control",
            "config":{"enabled":true,"total_dimensions":{"calls":100,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":100},
                "per_attempt":{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1},
                "per_root":{"calls":10,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":10},"max_reply_depth":4,"max_concurrent":8,
                "expires_at":policy_expiry_wire(until)}})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    let mut refused = vec![];
    for index in 0..=select::MAX_PROBES {
        let input = send(&client, &base, sender, role, &format!("refused-{index}")).await;
        // Finite expired-root DATA inside the actual original source/policy
        // windows; no handling/command/owner or legitimate root issuer proof.
        sqlx::query("INSERT INTO mailbox_roots(tenant_id,root_message_id,founder_role,policy_version,issued_at,expires_at,authz_ref,created_at)
            SELECT m.tenant_id,m.message_id,m.recipient_role,p.policy_version,m.created_at,m.created_at+interval '1 microsecond',a.record_id,clock_timestamp()
            FROM role_messages m JOIN mailbox_policy_versions p ON p.tenant_id=m.tenant_id AND p.recipient_role=m.recipient_role
            JOIN LATERAL(SELECT record_id FROM authorization_records WHERE tenant_id=m.tenant_id AND action='message_handle' AND decision='allowed' ORDER BY decided_at DESC LIMIT 1)a ON TRUE
            WHERE m.message_id=$1")
            .bind(&input).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO mailbox_message_lineage(tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at)
            SELECT tenant_id,message_id,recipient_role,message_id,0,clock_timestamp() FROM role_messages WHERE message_id=$1")
            .bind(&input).execute(&pool).await.unwrap();
        refused.push(input);
    }
    let eligible = send(&client, &base, sender, role, "eligible-after-bound").await;
    let bounded = session
        .run(RequestId::new(), calls.clone(), None)
        .await
        .unwrap();
    assert_eq!(
        bounded,
        Outcome::NotAdmitted {
            scanned: select::MAX_PROBES
        }
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        counts(&pool, tenant).await,
        (0, 0, 1),
        "bounded refusal never saves an Empty/paid attempt"
    );
    assert_eq!(
        cursor(&pool, tenant, role).await,
        Some(refused[select::MAX_PROBES - 1].clone())
    );
    let key = RequestId::new();
    let offered = match session
        .run(
            key,
            calls.clone(),
            Some(refused[select::MAX_PROBES].clone()),
        )
        .await
        .unwrap()
    {
        Outcome::Original { receipt, value } => {
            assert_eq!(value.input, eligible);
            assert_eq!(value.marker, format!("actual-once-{key}"));
            assert!(value.xid > 0);
            receipt
        }
        other => panic!("later actual original: {other:?}"),
    };
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(counts(&pool, tenant).await, (1, 1, 2));
    assert_eq!(cursor(&pool, tenant, role).await, Some(eligible.clone()));
    assert!(matches!(
        session.run(key, calls.clone(), None).await.unwrap(),
        Outcome::OfferedReplay(receipt) if receipt == offered
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    // No potential after the end commits a separate wrap, then bounded refused
    // heads. The wrap consumes one probe, and never masquerades as raw empty.
    assert_eq!(
        session
            .run(RequestId::new(), calls.clone(), None)
            .await
            .unwrap(),
        Outcome::NotAdmitted {
            scanned: select::MAX_PROBES - 1
        }
    );
    assert_eq!(
        cursor(&pool, tenant, role).await,
        Some(refused[select::MAX_PROBES - 2].clone())
    );
    let failed = send(&client, &base, sender, role, "storage-fault-source").await;
    let untouched = send(&client, &base, sender, role, "must-not-follow-fault").await;
    sqlx::query("CREATE FUNCTION test_selection_receipt_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned selection receipt fault' USING ERRCODE='23514'; END $$")
        .execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER test_selection_receipt_fault BEFORE INSERT ON mailbox_claim_receipts FOR EACH ROW EXECUTE FUNCTION test_selection_receipt_fault()")
        .execute(&pool).await.unwrap();
    let error = session
        .run(RequestId::new(), calls.clone(), None)
        .await
        .unwrap_err();
    match &error {
        Error::Caller(MailboxCallerError::Guard(GuardError::Storage(storage))) => {
            assert_eq!(
                storage.as_database_error().unwrap().code().as_deref(),
                Some("23514")
            );
        }
        other => panic!("original receipt SQL23514 must propagate: {other:?}"),
    }
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "fault before callback cannot automatically move to next source"
    );
    assert_eq!(
        cursor(&pool, tenant, role).await,
        Some(refused[select::MAX_PROBES].clone()),
        "only previous confirmed refusals persist; failing candidate cursor rolls back"
    );
    assert_eq!(counts(&pool, tenant).await, (1, 1, 2));
    let absent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM mailbox_handlings WHERE tenant_id=$1 AND input_message_id=ANY($2)",
    )
    .bind(tenant)
    .bind(vec![failed, untouched])
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(absent, 0);
    sqlx::query("DROP TRIGGER test_selection_receipt_fault ON mailbox_claim_receipts")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION test_selection_receipt_fault()")
        .execute(&pool)
        .await
        .unwrap();
    // An actual successful earlier caller does not renew a supplied deadline.
    let deadline = Instant::now() + Duration::from_secs(2);
    state
        .with_mailbox_caller_before(role, &session.token, epoch, deadline, |_| {
            Box::pin(async { Ok::<_, Error>(()) })
        })
        .await
        .unwrap();
    tokio::time::sleep_until(tokio::time::Instant::from_std(
        deadline + Duration::from_millis(10),
    ))
    .await;
    let started = Arc::new(AtomicBool::new(false));
    let mark = started.clone();
    let result = state
        .with_mailbox_caller_before(role, &session.token, epoch, deadline, move |_| {
            Box::pin(async move {
                mark.store(true, Ordering::SeqCst);
                Ok::<_, Error>(())
            })
        })
        .await;
    assert!(matches!(result, Err(Error::Caller(_))));
    assert!(!started.load(Ordering::SeqCst));
    assert_eq!(counts(&pool, tenant).await, (1, 1, 2));
    drop(channel);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("bounded selection witness:64 refused roots persist no-offer progress, actual unused FnOnce retained into later original on a distinct confirmed transaction; prior root NOWAIT lockable/committed prior cursor visible, creating tx/binding/once stamps exact, wrap/bound/raw-empty/replay/unsupported truthful, receipt SQL fault stops/whole candidate rollback, original deadline cannot renew; command={} no BODY/provider/channel9",offered.command_id);
}
