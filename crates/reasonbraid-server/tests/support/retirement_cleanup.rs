//! Matched R0741 post-commit controls under owner-accepted Option A (R0743).
//! The immutable original failure producer remains unchanged.
use super::*;
#[derive(Clone, Copy, Debug)]
enum SettlementOrder {
    Live,
    FreshWriterFirst,
    QueuedWriterFirst,
    EarlierCommandFirst,
    SelfRetirement,
}

#[derive(Debug)]
struct RetirementReply {
    status: u16,
    body: Value,
    receipt: Option<String>,
}

async fn retirement_reply(
    client: &reqwest::Client,
    base: &str,
    principal: &str,
    tenant: &str,
    role: &str,
) -> RetirementReply {
    let response = client
        .post(format!("{base}/v1/admin/roles/{role}/retire"))
        .header(PRINCIPAL_HEADER, principal)
        .json(&json!({"tenant_id":tenant,"reason":"controlled retirement cleanup"}))
        .send()
        .await
        .expect("public retirement request");
    let status = response.status().as_u16();
    let receipt = response
        .headers()
        .get("x-reasonbraid-authorization")
        .map(|value| value.to_str().unwrap().to_owned());
    let body = response.json().await.expect("retirement JSON");
    RetirementReply {
        status,
        body,
        receipt,
    }
}

fn spawn_retirement_reply(
    client: &reqwest::Client,
    base: &str,
    principal: &str,
    tenant: &str,
    role: &str,
) -> tokio::task::JoinHandle<RetirementReply> {
    let (client, base, principal, tenant, role) = (
        client.clone(),
        base.to_owned(),
        principal.to_owned(),
        tenant.to_owned(),
        role.to_owned(),
    );
    tokio::spawn(async move { retirement_reply(&client, &base, &principal, &tenant, &role).await })
}

async fn consume_retirement_reply(
    mut job: tokio::task::JoinHandle<RetirementReply>,
) -> Result<RetirementReply, String> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), &mut job).await {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => {
            job.abort();
            let _ = job.await;
            Err("settlement HTTP task exceeded consumed deadline".to_owned())
        }
    }
}

#[derive(Debug)]
struct SettlementSnapshot {
    participants: Vec<(String, Option<String>)>,
    removals: Vec<(String, String, Value)>,
    idempotency: Vec<(String, String, Value)>,
}

async fn settlement_snapshot(
    pool: &PgPool,
    tenant: &str,
    role: &str,
    threads: &[String],
) -> Result<SettlementSnapshot, sqlx::Error> {
    let participants = sqlx::query_as(
        "SELECT aggregate_id,state->'participants'->>$2 FROM aggregate_state \
         WHERE tenant_id=$1 AND aggregate_id=ANY($3) ORDER BY aggregate_id",
    )
    .bind(tenant)
    .bind(role)
    .bind(threads)
    .fetch_all(pool)
    .await?;
    let removals = sqlx::query_as(
        "SELECT aggregate_id,event_id,body FROM event_log \
         WHERE tenant_id=$1 AND aggregate_id=ANY($2) \
           AND event_type='thread.participant_removed' ORDER BY aggregate_id,event_id",
    )
    .bind(tenant)
    .bind(threads)
    .fetch_all(pool)
    .await?;
    let idempotency = sqlx::query_as(
        "SELECT idempotency_key,request_hash,response_result FROM idempotency \
         WHERE tenant_id=$1 AND idempotency_key LIKE $2 ORDER BY idempotency_key",
    )
    .bind(tenant)
    .bind(format!("retirement-cleanup:{role}:%"))
    .fetch_all(pool)
    .await?;
    Ok(SettlementSnapshot {
        participants,
        removals,
        idempotency,
    })
}

const SETTLEMENT_HOLD: i64 = 70_021_471;

// Only the first sorted A removal waits. B retirement and setup commands never
// match this trigger, so they cannot appear coordinated through the fixture.
async fn hold_settlement(
    pool: &PgPool,
    tenant: &str,
    role: &str,
    first_thread: &str,
    order: SettlementOrder,
) -> (
    sqlx::Transaction<'static, sqlx::Postgres>,
    i32,
    &'static str,
) {
    let mut held = pool.begin().await.unwrap();
    let backend = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *held)
        .await
        .unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(SETTLEMENT_HOLD)
        .execute(&mut *held)
        .await
        .unwrap();
    let (table, predicate) = match order {
        SettlementOrder::QueuedWriterFirst => (
            "idempotency",
            format!("NEW.idempotency_key LIKE 'retirement-cleanup:{role}:%:{first_thread}'"),
        ),
        SettlementOrder::EarlierCommandFirst => (
            "event_log",
            format!("NEW.aggregate_id='{first_thread}' AND NEW.event_type='thread.participant_removed' \
                     AND NEW.body->>'removed_principal'='{role}'"),
        ),
        _ => unreachable!("only ordered settlement controls hold an INSERT"),
    };
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION peer_admin_settlement_hold() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.tenant_id='{tenant}' AND {predicate} THEN \
           PERFORM pg_advisory_xact_lock({SETTLEMENT_HOLD}); END IF; RETURN NEW; END $$; \
         CREATE TRIGGER peer_admin_settlement_hold BEFORE INSERT ON {table} \
         FOR EACH ROW EXECUTE FUNCTION peer_admin_settlement_hold()"
    ))
    .execute(pool)
    .await
    .unwrap();
    (held, backend, table)
}

async fn release_settlement(
    pool: &PgPool,
    held: sqlx::Transaction<'static, sqlx::Postgres>,
    table: &str,
) -> Result<(), sqlx::Error> {
    held.commit().await?;
    sqlx::raw_sql(&format!(
        "DROP TRIGGER peer_admin_settlement_hold ON {table}; DROP FUNCTION peer_admin_settlement_hold()"
    )).execute(pool).await?;
    Ok(())
}

async fn settlement_control(order: SettlementOrder) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let administered = world(&client, &base, "settlement-target").await;
    let foreign = world(&client, &base, "settlement-caller").await;
    let identity = if matches!(order, SettlementOrder::SelfRetirement) {
        &administered
    } else {
        &foreign
    };
    let role = &administered.roles[0];
    let caller = &identity.roles[0];
    let grant = issue(&pool, &administered, caller.parse().unwrap()).await;
    let actor = actor_handle_for_subject(&GrantSubject::Role(caller.parse().unwrap())).to_string();
    let fixture = Fixture {
        administered: &administered,
        identity,
        grant: &grant,
        actor: &actor,
        pool: &pool,
    };
    let invited = open_thread(
        &client,
        &base,
        &administered.human_id,
        &administered.tenant,
        "settlement-invited",
    )
    .await;
    let accepted = open_thread(
        &client,
        &base,
        &administered.human_id,
        &administered.tenant,
        "settlement-accepted",
    )
    .await;
    for (thread, key) in [
        (&invited, "settlement-invite1"),
        (&accepted, "settlement-invite2"),
    ] {
        let result = thread_op(
            &client,
            &base,
            &administered.human_id,
            thread,
            "thread.invite",
            key,
            json!({"tenant_id":administered.tenant,"agent_role":role}),
        )
        .await;
        assert_eq!(result.0, 200, "public invitation: {result:?}");
    }
    let acceptance = thread_op(
        &client,
        &base,
        role,
        &accepted,
        "thread.accept_invitation",
        "settlement-accept",
        json!({"tenant_id":administered.tenant}),
    )
    .await;
    assert_eq!(acceptance.0, 200, "public acceptance: {acceptance:?}");
    assert_eq!(
        seat(&pool, &invited, role).await.as_deref(),
        Some("invited")
    );
    assert_eq!(
        seat(&pool, &accepted, role).await.as_deref(),
        Some("accepted")
    );
    let mut threads = vec![invited, accepted];
    threads.sort();
    let before = snapshot(&fixture).await.unwrap();
    let initial_threads = settlement_snapshot(&pool, &administered.tenant, role, &threads)
        .await
        .unwrap();
    assert!(
        before.admissions.is_empty() && before.retirements.is_empty() && before.effects.is_empty()
    );
    assert!(initial_threads.removals.is_empty() && initial_threads.idempotency.is_empty());
    assert_eq!(before.source.status, "active");
    assert_eq!(before.source.subject, *caller);
    let mut observed = None;
    let mut writer_finished = None;
    let outcome;
    let writer_result;
    let during;
    let during_threads;
    match order {
        SettlementOrder::Live
        | SettlementOrder::FreshWriterFirst
        | SettlementOrder::SelfRetirement => {
            writer_result = if matches!(order, SettlementOrder::FreshWriterFirst) {
                Some(
                    retirement_reply(&client, &base, &identity.human_id, &identity.tenant, caller)
                        .await,
                )
            } else {
                None
            };
            during = snapshot(&fixture).await;
            during_threads = settlement_snapshot(&pool, &administered.tenant, role, &threads).await;
            outcome = retirement_reply(&client, &base, caller, &administered.tenant, role).await;
        }
        SettlementOrder::QueuedWriterFirst | SettlementOrder::EarlierCommandFirst => {
            let (held, blocker, table) =
                hold_settlement(&pool, &administered.tenant, role, &threads[0], order).await;
            let admin = spawn_retirement_reply(&client, &base, caller, &administered.tenant, role);
            let wait = observe(&pool, blocker, &[], &admin).await;
            let writer = spawn_retirement_reply(
                &client,
                &base,
                &identity.human_id,
                &identity.tenant,
                caller,
            );
            // The cause no longer belongs to B's live authority scope. B can
            // retire while either the claim or earlier thread write is held.
            let retired = consume_retirement_reply(writer).await;
            writer_finished = Some(true);
            during = snapshot(&fixture).await;
            during_threads = settlement_snapshot(&pool, &administered.tenant, role, &threads).await;
            let released = release_settlement(&pool, held, table).await;
            let result = consume_retirement_reply(admin).await;
            released.expect("settlement holder/trigger consumed before assertions");
            outcome = result.unwrap();
            writer_result = Some(retired.unwrap());
            let wait = wait
                .unwrap()
                .expect("actual per-thread INSERT wait after administrative commit");
            assert!(
                wait.query.contains(&format!("INSERT INTO {table}"))
                    && wait.blockers.contains(&blocker),
                "{wait:?}"
            );
            observed = Some((blocker, wait));
        }
    }
    let during = during.expect("held/synchronous administration readback");
    let during_threads = during_threads.expect("held/synchronous thread readback");
    let after = snapshot(&fixture).await.unwrap();
    let after_threads = settlement_snapshot(&pool, &administered.tenant, role, &threads)
        .await
        .unwrap();
    let recovery = if matches!(order, SettlementOrder::SelfRetirement) {
        Some(
            retirement_reply(
                &client,
                &base,
                &administered.human_id,
                &administered.tenant,
                role,
            )
            .await,
        )
    } else {
        None
    };
    let recovery_admin = snapshot(&fixture)
        .await
        .expect("post-retry administration readback");
    let recovered_threads = settlement_snapshot(&pool, &administered.tenant, role, &threads)
        .await
        .unwrap();
    eprintln!("RETIREMENT_CLEANUP {order:?} tenant={} caller_tenant={} role={role} caller={caller} source_before={before:?} during={during:?} after={after:?} initial_threads={initial_threads:?} during_threads={during_threads:?} after_threads={after_threads:?} recovered_threads={recovered_threads:?} recovery_admin={recovery_admin:?} observed={observed:?} writer_finished={writer_finished:?} admin={outcome:?} writer={writer_result:?} recovery={recovery:?}",administered.tenant,identity.tenant);
    if matches!(order, SettlementOrder::FreshWriterFirst) {
        assert_eq!(
            outcome.status, 403,
            "fresh retired administrator: {outcome:?}"
        );
        assert!(outcome.receipt.is_none());
        assert_eq!(after_threads.participants, initial_threads.participants);
        assert!(after_threads.removals.is_empty() && after_threads.idempotency.is_empty());
        assert!(after.admissions.is_empty());
        assert_eq!(
            epoch(&after, &administered.tenant),
            epoch(&before, &administered.tenant)
        );
        assert!(!after.retirements.iter().any(|row| row.1 == *role));
    } else {
        assert_eq!(
            outcome.status, 200,
            "retirement's committed administrative result: {outcome:?}"
        );
        let stored_receipt: String =
            sqlx::query_scalar("SELECT record_id FROM role_retirements WHERE role_id=$1")
                .bind(role)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(outcome.receipt.as_deref(), Some(stored_receipt.as_str()));
        assert_eq!(
            epoch(&after, &administered.tenant),
            epoch(&before, &administered.tenant) + 1
        );
        assert!(after
            .retirements
            .contains(&(administered.tenant.clone(), role.clone())));
    }
    if let Some(writer) = &writer_result {
        assert_eq!(writer.status, 200, "public B retirement: {writer:?}");
        assert!(writer.receipt.is_some());
        assert!(after
            .retirements
            .contains(&(identity.tenant.clone(), caller.clone())));
        assert_eq!(
            epoch(&after, &identity.tenant),
            epoch(&before, &identity.tenant) + 1
        );
    }
    if !matches!(order, SettlementOrder::SelfRetirement) {
        assert_eq!(
            after.source, before.source,
            "nine foreign grant fields unchanged"
        );
    }
    for (operation, effect, decision, action, _) in &after.effects {
        assert_eq!(operation["kind"], "role_retire");
        assert_eq!(effect["kind"], "applied");
        assert_eq!(decision, "allowed");
        assert_eq!(action, "tenant_admin");
    }
    if !matches!(order, SettlementOrder::FreshWriterFirst) {
        let cause = outcome.receipt.as_ref().unwrap();
        assert_eq!(outcome.body["threads_removed"], 2);
        assert_eq!(after_threads.removals.len(), 2);
        assert_eq!(after_threads.idempotency.len(), 2);
        assert!(after_threads
            .participants
            .iter()
            .all(|r| r.1.as_deref() == Some("revoked")));
        for (thread, event, body) in &after_threads.removals {
            assert_eq!(body["actor_principal_id"], *caller);
            assert_eq!(body["removed_principal"], *role);
            assert_eq!(
                body["retirement_cause"],
                json!({
                    "kind":"committed_role_retirement", "authorization_record_id":cause,
                    "tenant_id":administered.tenant, "role_id":role, "actor":actor,
                })
            );
            assert!(after_threads.idempotency.iter().any(|r| r.0
                == format!("retirement-cleanup:{role}:{cause}:{thread}")
                && r.2["event_id"] == *event
                && r.2["ok"] == true
                && r.2["retirement_cause"] == body["retirement_cause"]));
        }
        assert_eq!(after.admissions.len(), 1, "no fresh cleanup admissions");
        assert!(after
            .admissions
            .iter()
            .all(|r| r.1 == "allowed" && r.2.as_deref() == Some(grant.grant_id.as_str())));
    }
    if matches!(
        order,
        SettlementOrder::QueuedWriterFirst | SettlementOrder::EarlierCommandFirst
    ) {
        assert!(during
            .retirements
            .contains(&(administered.tenant.clone(), role.clone())));
        assert!(during_threads.removals.is_empty());
        assert!(
            writer_finished.unwrap(),
            "B retirement consumed while A cleanup held"
        );
        assert!(observed.is_some());
    }
    if let Some(recovery) = recovery {
        assert_eq!(recovery.status, 409);
        assert!(recovery.body["message"]
            .as_str()
            .unwrap()
            .contains("(0 removed)"));
        assert_ne!(recovery.receipt, outcome.receipt);
        assert_eq!(recovered_threads.participants, after_threads.participants);
        assert_eq!(recovered_threads.removals, after_threads.removals);
        assert_eq!(recovered_threads.idempotency, after_threads.idempotency);
        assert_eq!(
            epoch(&recovery_admin, &administered.tenant),
            epoch(&after, &administered.tenant)
        );
        assert_eq!(recovery_admin.source.status, "revoked");
        assert_eq!(recovery_admin.admissions.len(), 1);
        let evidence: (String, Value) = sqlx::query_as(
            "SELECT a.decision,e.outcome FROM authorization_records a JOIN administrative_effects e \
             ON e.record_id=a.record_id WHERE a.record_id=$1 AND a.tenant_id=$2",
        ).bind(recovery.receipt.unwrap()).bind(&administered.tenant).fetch_one(&pool).await.unwrap();
        assert_eq!(evidence.0, "allowed");
        assert_eq!(evidence.1["kind"], "no_op");
    }
}

#[tokio::test]
async fn g_live_foreign_administrator_settles_real_participation() {
    settlement_control(SettlementOrder::Live).await;
}
#[tokio::test]
async fn h_fresh_retired_foreign_administrator_changes_no_participation() {
    settlement_control(SettlementOrder::FreshWriterFirst).await;
}
#[tokio::test]
async fn i_queued_cause_cleanup_survives_foreign_administrator_retirement() {
    settlement_control(SettlementOrder::QueuedWriterFirst).await;
}
#[tokio::test]
async fn j_earlier_cause_cleanup_is_independent_of_foreign_administrator_lifetime() {
    settlement_control(SettlementOrder::EarlierCommandFirst).await;
}
#[tokio::test]
async fn k_self_retirement_settles_its_real_participation() {
    settlement_control(SettlementOrder::SelfRetirement).await;
}

async fn pending(
    pool: &PgPool,
    client: &reqwest::Client,
    base: &str,
) -> (World, World, AuthorityGrant, Vec<String>) {
    let a = world(client, base, "cleanup-target").await;
    let b = world(client, base, "cleanup-caller").await;
    let grant = issue(pool, &a, b.roles[0].parse().unwrap()).await;
    let mut threads = Vec::new();
    for index in 0..2 {
        let thread = open_thread(
            client,
            base,
            &a.human_id,
            &a.tenant,
            &format!("cleanup-{index}"),
        )
        .await;
        let invite = thread_op(
            client,
            base,
            &a.human_id,
            &thread,
            "thread.invite",
            &format!("cleanup-invite-{index}"),
            json!({"tenant_id":a.tenant,"agent_role":a.roles[0]}),
        )
        .await;
        assert_eq!(invite.0, 200, "{invite:?}");
        if index == 1 {
            let accepted = thread_op(
                client,
                base,
                &a.roles[0],
                &thread,
                "thread.accept_invitation",
                "cleanup-accept",
                json!({"tenant_id":a.tenant}),
            )
            .await;
            assert_eq!(accepted.0, 200, "{accepted:?}");
        }
        threads.push(thread);
    }
    threads.sort();
    (a, b, grant, threads)
}

// Fault injection is scoped to one actual internal intent, after the independent
// administrative commit. It is not a public proof-construction interface.
async fn fail_cleanup(pool: &PgPool, tenant: &str, thread: &str) {
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION peer_cleanup_fault() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.tenant_id='{tenant}' AND NEW.idempotency_key LIKE \
           'retirement-cleanup:%:{thread}' THEN RAISE EXCEPTION 'controlled cleanup failure'; \
         END IF; RETURN NEW; END $$; CREATE TRIGGER peer_cleanup_fault BEFORE INSERT ON idempotency \
         FOR EACH ROW EXECUTE FUNCTION peer_cleanup_fault()"
    )).execute(pool).await.unwrap();
}

async fn clear_cleanup_fault(pool: &PgPool) {
    sqlx::raw_sql(
        "DROP TRIGGER peer_cleanup_fault ON idempotency; DROP FUNCTION peer_cleanup_fault()",
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn receipt_effect(pool: &PgPool, tenant: &str, receipt: &str) -> (String, Value, Value) {
    sqlx::query_as(
        "SELECT a.decision,e.operation,e.outcome FROM authorization_records a \
        JOIN administrative_effects e ON e.record_id=a.record_id AND e.tenant_id=a.tenant_id \
        WHERE a.tenant_id=$1 AND a.record_id=$2",
    )
    .bind(tenant)
    .bind(receipt)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn l_partial_failure_keeps_real_receipt_and_recovers_as_original_actor() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (a, b, _grant, threads) = pending(&pool, &client, &base).await;
    fail_cleanup(&pool, &a.tenant, &threads[1]).await;
    let failed = retirement_reply(&client, &base, &b.roles[0], &a.tenant, &a.roles[0]).await;
    clear_cleanup_fault(&pool).await;
    let before_retry = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    let recovered = retirement_reply(&client, &base, &a.human_id, &a.tenant, &a.roles[0]).await;
    let after = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    eprintln!("CLEANUP_PARTIAL failed={failed:?} before_retry={before_retry:?} recovered={recovered:?} after={after:?}");
    assert_eq!(failed.status, 500);
    assert!(failed.body["message"]
        .as_str()
        .unwrap()
        .contains("cleanup is incomplete (1 removals confirmed"));
    let cause = failed.receipt.unwrap();
    let original = receipt_effect(&pool, &a.tenant, &cause).await;
    assert_eq!(original.0, "allowed");
    assert_eq!(original.1["role_id"], a.roles[0]);
    assert_eq!(original.2["kind"], "applied");
    assert_eq!(before_retry.removals.len(), 1);
    assert_eq!(before_retry.idempotency.len(), 1);
    assert_eq!(before_retry.participants[0].1.as_deref(), Some("revoked"));
    assert_ne!(before_retry.participants[1].1.as_deref(), Some("revoked"));
    assert_eq!(recovered.status, 409);
    assert!(recovered.body["message"]
        .as_str()
        .unwrap()
        .contains("(1 removed)"));
    let retry = recovered.receipt.unwrap();
    assert_ne!(retry, cause);
    assert_eq!(
        receipt_effect(&pool, &a.tenant, &retry).await.2["kind"],
        "no_op"
    );
    assert_eq!(after.removals.len(), 2);
    assert!(after
        .participants
        .iter()
        .all(|r| r.1.as_deref() == Some("revoked")));
    for (_, _, event) in &after.removals {
        assert_eq!(event["actor_principal_id"], b.roles[0]);
        assert_eq!(event["retirement_cause"]["authorization_record_id"], cause);
    }
    let epoch: i64 = sqlx::query_scalar("SELECT revocation_epoch FROM tenants WHERE tenant_id=$1")
        .bind(&a.tenant)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(epoch, 1);
}

#[tokio::test]
async fn m_legacy_denied_results_survive_causal_recovery_byte_for_byte() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (a, b, _grant, threads) = pending(&pool, &client, &base).await;
    fail_cleanup(&pool, &a.tenant, &threads[0]).await;
    let failed = retirement_reply(&client, &base, &b.roles[0], &a.tenant, &a.roles[0]).await;
    clear_cleanup_fault(&pool).await;
    // Simulate retained rows written by the immutable R0741 producer. Their
    // bytes are supplied by this fixture; no new claim about legacy issuance.
    for thread in &threads {
        sqlx::query(
            "INSERT INTO idempotency (tenant_id,idempotency_key,request_hash,response_result) \
            VALUES ($1,$2,$3,$4)",
        )
        .bind(&a.tenant)
        .bind(format!("retire:{}:{thread}", a.roles[0]))
        .bind("retained-legacy-request-hash")
        .bind(json!({"ok":false,"error":{"code":"unauthorized","message":"retained denial"}}))
        .execute(&pool)
        .await
        .unwrap();
    }
    let legacy_sql = "SELECT idempotency_key,request_hash,response_result::text,created_at \
        FROM idempotency WHERE tenant_id=$1 AND idempotency_key LIKE 'retire:%' ORDER BY idempotency_key";
    type Legacy = (String, String, String, chrono::DateTime<chrono::Utc>);
    let before: Vec<Legacy> = sqlx::query_as(legacy_sql)
        .bind(&a.tenant)
        .fetch_all(&pool)
        .await
        .unwrap();
    let recovered = retirement_reply(&client, &base, &a.human_id, &a.tenant, &a.roles[0]).await;
    let after: Vec<Legacy> = sqlx::query_as(legacy_sql)
        .bind(&a.tenant)
        .fetch_all(&pool)
        .await
        .unwrap();
    let settled = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    assert_eq!(failed.status, 500);
    assert_eq!(recovered.status, 409);
    assert!(recovered.body["message"]
        .as_str()
        .unwrap()
        .contains("(2 removed)"));
    assert_eq!(before.len(), 2);
    assert_eq!(after, before, "every retained legacy field is unchanged");
    assert_eq!(settled.removals.len(), 2);
    for (_, _, body) in settled.removals {
        assert_eq!(body["actor_principal_id"], b.roles[0]);
        assert_eq!(
            body["retirement_cause"]["authorization_record_id"],
            failed.receipt.as_ref().unwrap().as_str()
        );
    }
}

#[tokio::test]
async fn n_public_commands_cannot_claim_the_internal_namespace() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (a, b, _grant, threads) = pending(&pool, &client, &base).await;
    let before = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    for key in [
        "retirement-cleanup:external".to_owned(),
        format!("retirement-cleanup:{}:fake:{}", a.roles[0], threads[0]),
    ] {
        let result = thread_op(
            &client,
            &base,
            &a.human_id,
            &threads[0],
            "thread.remove_participant",
            &key,
            json!({"tenant_id":a.tenant,"participant":a.roles[0]}),
        )
        .await;
        assert_eq!(result.0, 400, "{result:?}");
        assert_eq!(result.1["code"], "invalid_command");
        let claims: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM idempotency WHERE tenant_id=$1 AND idempotency_key=$2",
        )
        .bind(&a.tenant)
        .bind(key)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(claims, 0);
    }
    let unchanged = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    assert_eq!(unchanged.participants, before.participants);
    assert!(unchanged.removals.is_empty() && unchanged.idempotency.is_empty());
    let legitimate = retirement_reply(&client, &base, &b.roles[0], &a.tenant, &a.roles[0]).await;
    assert_eq!(legitimate.status, 200);
    assert_eq!(legitimate.body["threads_removed"], 2);
}

#[derive(Clone, Copy, Debug)]
enum CauseFault {
    MissingEffect,
    MalformedEffect,
    DeniedAdmission,
    NoOpEffect,
    WrongRole,
    WrongActor,
    MissingGrant,
    UnreadableRetiredAt,
}

async fn invalid_cause(fault: CauseFault) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (a, b, grant, threads) = pending(&pool, &client, &base).await;
    fail_cleanup(&pool, &a.tenant, &threads[0]).await;
    let failed = retirement_reply(&client, &base, &b.roles[0], &a.tenant, &a.roles[0]).await;
    clear_cleanup_fault(&pool).await;
    let cause = failed.receipt.as_ref().unwrap();
    let original = receipt_effect(&pool, &a.tenant, cause).await;
    match fault {
        CauseFault::MissingEffect => {
            sqlx::query("DELETE FROM administrative_effects WHERE record_id=$1")
                .bind(cause)
                .execute(&pool)
                .await
                .unwrap();
        }
        CauseFault::MalformedEffect | CauseFault::NoOpEffect => {
            let outcome = if matches!(fault, CauseFault::MalformedEffect) {
                json!({"kind":"applied","extra":true})
            } else {
                json!({"kind":"no_op","detail":"controlled no-op"})
            };
            sqlx::query("UPDATE administrative_effects SET outcome=$2 WHERE record_id=$1")
                .bind(cause)
                .bind(outcome)
                .execute(&pool)
                .await
                .unwrap();
        }
        CauseFault::DeniedAdmission => {
            sqlx::query("UPDATE authorization_records SET decision='denied',reason='controlled denial' WHERE record_id=$1").bind(cause).execute(&pool).await.unwrap();
        }
        CauseFault::WrongRole => {
            sqlx::query("UPDATE administrative_effects SET operation=$2 WHERE record_id=$1")
                .bind(cause)
                .bind(json!({"kind":"role_retire","role_id":b.roles[0]}))
                .execute(&pool)
                .await
                .unwrap();
        }
        CauseFault::WrongActor => {
            sqlx::query("UPDATE authorization_records SET actor=$2 WHERE record_id=$1")
                .bind(cause)
                .bind(
                    actor_handle_for_subject(&GrantSubject::Human(a.human_id.parse().unwrap()))
                        .to_string(),
                )
                .execute(&pool)
                .await
                .unwrap();
        }
        CauseFault::MissingGrant => {
            sqlx::query("UPDATE authorization_records SET grant_id='controlled-missing-grant' WHERE record_id=$1").bind(cause).execute(&pool).await.unwrap();
        }
        CauseFault::UnreadableRetiredAt => {
            sqlx::query(
                "UPDATE role_retirements SET retired_at = TIMESTAMPTZ '270000-01-01 00:00:00+00' \
                 WHERE record_id = $1",
            )
            .bind(cause)
            .execute(&pool)
            .await
            .unwrap();
        }
    }
    let refused = retirement_reply(&client, &base, &a.human_id, &a.tenant, &a.roles[0]).await;
    let unchanged = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    eprintln!(
        "CLEANUP_INVALID {fault:?} initial={failed:?} refusal={refused:?} unchanged={unchanged:?}"
    );
    assert_eq!(failed.status, 500);
    assert_eq!(refused.status, 500, "{fault:?}");
    let retry_receipt = refused.receipt.as_ref().unwrap();
    assert_ne!(retry_receipt, cause);
    assert_eq!(
        receipt_effect(&pool, &a.tenant, retry_receipt).await.2["kind"],
        "no_op"
    );
    assert!(unchanged.removals.is_empty() && unchanged.idempotency.is_empty());
    assert!(unchanged
        .participants
        .iter()
        .all(|r| r.1.as_deref() != Some("revoked")));
    // Restore exactly the evidence changed by the fault so an eligible request
    // proves the refusal did not poison an internal key or fabricate a denial.
    sqlx::query("UPDATE authorization_records SET decision='allowed',reason=NULL,actor=$2,grant_id=$3 WHERE record_id=$1")
        .bind(cause).bind(actor_handle_for_subject(&GrantSubject::Role(b.roles[0].parse().unwrap())).to_string())
        .bind(&grant.grant_id).execute(&pool).await.unwrap();
    if matches!(fault, CauseFault::MissingEffect) {
        sqlx::query("INSERT INTO administrative_effects (record_id,tenant_id,operation,submitted_reason,outcome,effected_at) \
            SELECT record_id,tenant_id,$2,reason,$3,retired_at FROM role_retirements WHERE record_id=$1")
            .bind(cause).bind(&original.1).bind(&original.2).execute(&pool).await.unwrap();
    } else {
        sqlx::query("UPDATE administrative_effects SET operation=$2,outcome=$3 WHERE record_id=$1")
            .bind(cause)
            .bind(&original.1)
            .bind(&original.2)
            .execute(&pool)
            .await
            .unwrap();
    }
    if matches!(fault, CauseFault::UnreadableRetiredAt) {
        sqlx::query(
            "UPDATE role_retirements r SET retired_at = a.decided_at FROM authorization_records a \
             WHERE r.record_id = $1 AND a.record_id = r.record_id AND a.tenant_id = r.tenant_id",
        )
        .bind(cause)
        .execute(&pool)
        .await
        .unwrap();
    }
    let repaired = retirement_reply(&client, &base, &a.human_id, &a.tenant, &a.roles[0]).await;
    assert_eq!(repaired.status, 409);
    assert!(repaired.body["message"]
        .as_str()
        .unwrap()
        .contains("(2 removed)"));
}

#[tokio::test]
async fn o_missing_applied_effect_fails_closed() {
    invalid_cause(CauseFault::MissingEffect).await;
}
#[tokio::test]
async fn p_malformed_effect_fails_closed() {
    invalid_cause(CauseFault::MalformedEffect).await;
}
#[tokio::test]
async fn q_denied_original_admission_fails_closed() {
    invalid_cause(CauseFault::DeniedAdmission).await;
}
#[tokio::test]
async fn r_noop_effect_cannot_authorize_cleanup() {
    invalid_cause(CauseFault::NoOpEffect).await;
}
#[tokio::test]
async fn s_wrong_role_effect_fails_closed() {
    invalid_cause(CauseFault::WrongRole).await;
}
#[tokio::test]
async fn t_original_actor_must_match_source_grant() {
    invalid_cause(CauseFault::WrongActor).await;
}
#[tokio::test]
async fn u_missing_original_source_grant_fails_closed() {
    invalid_cause(CauseFault::MissingGrant).await;
}

#[tokio::test]
async fn unreadable_original_retirement_time_fails_closed() {
    invalid_cause(CauseFault::UnreadableRetiredAt).await;
}

#[tokio::test]
async fn v_each_fresh_thread_rechecks_cause_after_its_claim_wait() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (a, b, _grant, threads) = pending(&pool, &client, &base).await;
    let (held, blocker, table) = hold_settlement(
        &pool,
        &a.tenant,
        &a.roles[0],
        &threads[0],
        SettlementOrder::QueuedWriterFirst,
    )
    .await;
    let request = spawn_retirement_reply(&client, &base, &b.roles[0], &a.tenant, &a.roles[0]);
    let observed = observe(&pool, blocker, &[], &request).await;
    let cause: String =
        sqlx::query_scalar("SELECT record_id FROM role_retirements WHERE role_id=$1")
            .bind(&a.roles[0])
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("UPDATE administrative_effects SET outcome=$2 WHERE record_id=$1")
        .bind(&cause)
        .bind(json!({"kind":"no_op","detail":"controlled corruption after proof load"}))
        .execute(&pool)
        .await
        .unwrap();
    let released = release_settlement(&pool, held, table).await;
    let failed = consume_retirement_reply(request).await;
    released.unwrap();
    let failed = failed.unwrap();
    let after = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    let wait = observed
        .unwrap()
        .expect("actual claim wait after initial proof load");
    assert!(wait.query.contains("INSERT INTO idempotency") && wait.blockers.contains(&blocker));
    assert_eq!(failed.status, 500);
    assert_eq!(failed.receipt.as_deref(), Some(cause.as_str()));
    assert!(after.removals.is_empty() && after.idempotency.is_empty());
    sqlx::query("UPDATE administrative_effects SET outcome=$2 WHERE record_id=$1")
        .bind(&cause)
        .bind(json!({"kind":"applied"}))
        .execute(&pool)
        .await
        .unwrap();
    let recovered = retirement_reply(&client, &base, &a.human_id, &a.tenant, &a.roles[0]).await;
    assert_eq!(recovered.status, 409);
    assert!(recovered.body["message"]
        .as_str()
        .unwrap()
        .contains("(2 removed)"));
}

#[tokio::test]
async fn w_domain_change_during_claim_wait_skips_already_removed_participation() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (a, b, _grant, threads) = pending(&pool, &client, &base).await;
    let (held, blocker, table) = hold_settlement(
        &pool,
        &a.tenant,
        &a.roles[0],
        &threads[0],
        SettlementOrder::QueuedWriterFirst,
    )
    .await;
    let request = spawn_retirement_reply(&client, &base, &b.roles[0], &a.tenant, &a.roles[0]);
    let observed = observe(&pool, blocker, &[], &request).await;
    let ordinary = thread_op(
        &client,
        &base,
        &a.human_id,
        &threads[0],
        "thread.remove_participant",
        "ordinary-removal-during-cleanup",
        json!({"tenant_id":a.tenant,"participant":a.roles[0]}),
    )
    .await;
    let released = release_settlement(&pool, held, table).await;
    let result = consume_retirement_reply(request).await;
    released.unwrap();
    let result = result.unwrap();
    let after = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    assert!(observed.unwrap().is_some());
    assert_eq!(ordinary.0, 200, "{ordinary:?}");
    assert_eq!(result.status, 200, "{result:?}");
    assert_eq!(result.body["threads_removed"], 1);
    assert_eq!(after.idempotency.len(), 1, "skipped fresh claim rolls back");
    assert_eq!(after.removals.len(), 2);
    assert_eq!(after.removals[0].2["actor_principal_id"], a.human_id);
    assert!(after.removals[0].2.get("retirement_cause").is_none());
    assert_eq!(after.removals[1].2["actor_principal_id"], b.roles[0]);
    assert_eq!(
        after.removals[1].2["retirement_cause"]["authorization_record_id"],
        result.receipt.unwrap()
    );
}

#[tokio::test]
async fn x_concurrent_duplicate_request_counts_no_removal_twice() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (a, b, _grant, threads) = pending(&pool, &client, &base).await;
    let (held, blocker, table) = hold_settlement(
        &pool,
        &a.tenant,
        &a.roles[0],
        &threads[0],
        SettlementOrder::QueuedWriterFirst,
    )
    .await;
    let original = spawn_retirement_reply(&client, &base, &b.roles[0], &a.tenant, &a.roles[0]);
    let claim_wait = observe(&pool, blocker, &[], &original).await;
    let retry = spawn_retirement_reply(&client, &base, &a.human_id, &a.tenant, &a.roles[0]);
    let retry_wait = if let Ok(Some(wait)) = &claim_wait {
        observe(&pool, wait.pid, &[wait.pid], &retry).await
    } else {
        Ok(None)
    };
    let released = release_settlement(&pool, held, table).await;
    let original = consume_retirement_reply(original).await;
    let retry = consume_retirement_reply(retry).await;
    released.unwrap();
    let original = original.unwrap();
    let retry = retry.unwrap();
    let after = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    let claim = claim_wait.unwrap().expect("actual held claim");
    let waiting_retry = retry_wait.unwrap().expect("actual retry tenant guard wait");
    assert!(
        waiting_retry.query.contains("tenant_authority_guards")
            && waiting_retry.blockers.contains(&claim.pid)
    );
    assert_eq!(original.status, 200);
    assert_eq!(retry.status, 409);
    // Depending on which request obtains the next per-thread guard, either may
    // finish the second removal. Across both requests exactly two are new.
    let message = retry.body["message"].as_str().unwrap();
    let retry_count = if message.contains("(0 removed)") {
        0
    } else if message.contains("(1 removed)") {
        1
    } else {
        panic!("{retry:?}")
    };
    assert_eq!(
        original.body["threads_removed"].as_u64().unwrap() + retry_count,
        2
    );
    assert_ne!(original.receipt, retry.receipt);
    assert_eq!(
        receipt_effect(&pool, &a.tenant, retry.receipt.as_ref().unwrap())
            .await
            .2["kind"],
        "no_op"
    );
    assert_eq!(after.removals.len(), 2);
    assert_eq!(after.idempotency.len(), 2);
    assert!(after
        .participants
        .iter()
        .all(|r| r.1.as_deref() == Some("revoked")));
    for (_, _, body) in after.removals {
        assert_eq!(body["actor_principal_id"], b.roles[0]);
        assert_eq!(
            body["retirement_cause"]["authorization_record_id"],
            original.receipt.as_ref().unwrap().as_str()
        );
    }
}

async fn occupied_namespace(same_hash: bool) {
    use sha2::{Digest, Sha256};
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (a, b, _grant, threads) = pending(&pool, &client, &base).await;
    fail_cleanup(&pool, &a.tenant, &threads[0]).await;
    let initial = retirement_reply(&client, &base, &b.roles[0], &a.tenant, &a.roles[0]).await;
    clear_cleanup_fault(&pool).await;
    let cause = initial.receipt.as_ref().unwrap();
    let key = format!("retirement-cleanup:{}:{cause}:{}", a.roles[0], threads[0]);
    let body = json!({"tenant_id":a.tenant,"participant":a.roles[0]});
    let input = format!(
        "thread.remove_participant\nrole:{}\n{}\ntarget={}",
        b.roles[0],
        serde_json::to_string(&body).unwrap(),
        threads[0]
    );
    let hash = if same_hash {
        format!("{:x}", Sha256::digest(input.as_bytes()))
    } else {
        "retained-public-conflicting-hash".to_owned()
    };
    let noncausal = json!({"ok":true,"thread_id":threads[0],"event_id":"retained-public-event","event_type":"thread.participant_removed"});
    sqlx::query("INSERT INTO idempotency (tenant_id,idempotency_key,request_hash,response_result) VALUES ($1,$2,$3,$4)")
        .bind(&a.tenant).bind(&key).bind(&hash).bind(&noncausal).execute(&pool).await.unwrap();
    let retained_sql = "SELECT request_hash,response_result::text,created_at FROM idempotency WHERE tenant_id=$1 AND idempotency_key=$2";
    type Retained = (String, String, chrono::DateTime<chrono::Utc>);
    let before: Retained = sqlx::query_as(retained_sql)
        .bind(&a.tenant)
        .bind(&key)
        .fetch_one(&pool)
        .await
        .unwrap();
    let refused = retirement_reply(&client, &base, &a.human_id, &a.tenant, &a.roles[0]).await;
    let after: Retained = sqlx::query_as(retained_sql)
        .bind(&a.tenant)
        .bind(&key)
        .fetch_one(&pool)
        .await
        .unwrap();
    let state = settlement_snapshot(&pool, &a.tenant, &a.roles[0], &threads)
        .await
        .unwrap();
    eprintln!("CLEANUP_OCCUPIED same_hash={same_hash} initial={initial:?} refused={refused:?} state={state:?}");
    assert_eq!(initial.status, 500);
    assert_eq!(refused.status, 500);
    assert!(refused.body["message"]
        .as_str()
        .unwrap()
        .contains("cleanup is incomplete (0 removals confirmed"));
    assert_ne!(refused.receipt, initial.receipt);
    assert_eq!(
        receipt_effect(&pool, &a.tenant, refused.receipt.as_ref().unwrap())
            .await
            .2["kind"],
        "no_op"
    );
    assert_eq!(
        before, after,
        "unrecognized historical row is not rewritten"
    );
    assert!(state.removals.is_empty());
    assert!(state
        .participants
        .iter()
        .all(|r| r.1.as_deref() != Some("revoked")));
}

#[tokio::test]
async fn y_preupgrade_internal_key_conflict_reports_incomplete_cleanup() {
    occupied_namespace(false).await;
}
#[tokio::test]
async fn z_preupgrade_same_hash_noncausal_result_is_not_cleanup_replay() {
    occupied_namespace(true).await;
}
