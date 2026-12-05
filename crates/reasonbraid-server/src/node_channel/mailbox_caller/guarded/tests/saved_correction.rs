//! Signed caller/correction with synthetic saved Answer/unknown originals.
//! The existing private uncertainty producer is a fixture, not a wire/host proof.
use super::factory_replay::unchanged;
use super::offer_reader::{imported, Session};
use super::ordinary_answer::wait_quota;
use super::transport_receipt::{held, offer, policy};
use super::*;
use crate::mailbox::{
    claim::first::Offer,
    settlement::{
        self,
        report::{
            self,
            correction::{self, guarded},
        },
    },
};
use reasonbraid_core::{
    AdministrativeReason, AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject,
    MailboxBody, MailboxOutcome, MailboxReport, ProviderAttemptId, RiskClass, TargetSelector,
    UtcTimestamp,
};

pub(super) struct Saved {
    pub(super) offer: Offer,
    pub(super) event: EventId,
    pub(super) body: String,
}
pub(super) async fn saved(
    session: &Session,
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    key: &str,
) -> Saved {
    let original = offer(session, client, base, sender, key).await;
    let (command, authz) = (original.command_id, original.authz_ref);
    let event = EventId::new();
    let body = format!("retained original answer 🦀\r\n{key}");
    let payload = MailboxReport {
        command_id: command,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::Answer {
            body: MailboxBody::new(&body).unwrap(),
        },
        usage: None,
    };
    let result = session
        .state
        .with_mailbox_caller(
            &session.node,
            &session.token,
            session.epoch,
            move |mut caller| {
                Box::pin(async move {
                    let context = report::Context {
                        scope: settlement::Scope {
                            tenant: caller.route().tenant_id(),
                            node: caller.route().node_id().parse().unwrap(),
                        },
                        event,
                        lease_epoch: caller.lease_epoch(),
                        channel_version: 9,
                        authz_ref: authz,
                    };
                    Ok::<_, report::guarded::Error>(
                        report::accept_in_tx(
                            caller.transaction()?,
                            &context,
                            &payload,
                            settlement::Disposition::CompletionUncertain,
                        )
                        .await?,
                    )
                })
            },
        )
        .await
        .unwrap();
    assert!(matches!(result, report::Outcome::Recorded(_)));
    Saved {
        offer: original,
        event,
        body,
    }
}
pub(super) async fn publish(
    session: &Session,
    event: EventId,
    correction: EventId,
    reason: &str,
) -> Result<correction::Outcome, report::guarded::Error> {
    guarded::publish(
        &session.state,
        &session.node,
        &session.token,
        session.epoch,
        guarded::Intent {
            report_event: event,
            correction,
            reason: AdministrativeReason::new(reason).unwrap(),
        },
    )
    .await
}
pub(super) async fn grant_admin(pool: &PgPool, tenant: &str, owner: &str, role: &str, key: &str) {
    // Owned explicit fixture copied from the enrolled human's applicable ceiling.
    // No claim of legitimate issuance and no product default is changed.
    let rows=sqlx::query("INSERT INTO authority_grants (grant_id,boundary_id,tenant_id,issuer,subject_kind,subject_id,actions,selector,risk_ceiling,spend_limits,delegable,valid_from,expires_at,status) SELECT $1,boundary_id,tenant_id,issuer,'role',$2,'[\"tenant_admin\"]'::jsonb,selector,risk_ceiling,spend_limits,false,valid_from,expires_at,status FROM authority_grants WHERE tenant_id=$3 AND subject_kind='human' AND subject_id=$4 AND status='active' AND actions @> '[\"tenant_admin\"]'::jsonb LIMIT 1")
        .bind(key).bind(role).bind(tenant).bind(owner).execute(pool).await.unwrap().rows_affected();
    assert_eq!(rows, 1);
}
async fn originals(pool: &PgPool, saved: &Saved) -> (Value, Value) {
    sqlx::query_as("SELECT to_jsonb(a),to_jsonb(r) FROM mailbox_command_accounting a JOIN mailbox_report_receipts r USING(tenant_id,command_id) WHERE a.command_id=$1")
        .bind(saved.offer.command_id.to_string()).fetch_one(pool).await.unwrap()
}
async fn audits(pool: &PgPool, tenant: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id=$1")
        .bind(tenant)
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn no_ops(pool: &PgPool, tenant: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM administrative_effects WHERE tenant_id=$1 AND outcome->>'kind'='no_op'").bind(tenant).fetch_one(pool).await.unwrap()
}
fn equal_paid_allow_one_effect(mut before: Vec<Value>, mut after: Vec<Value>) {
    let previous = before.pop().unwrap();
    let current = after.pop().unwrap();
    assert_eq!(before, after);
    assert_eq!(previous[0], current[0], "no new quota use");
    assert_eq!(
        current[1].as_i64().unwrap(),
        previous[1].as_i64().unwrap() + 1,
        "one actual final effect"
    );
}

#[tokio::test]
async fn explicit_current_role_correction_keeps_unknown_and_rolls_back_after_quota_wait() {
    let Some(pool) = pg_test_support::pool().await else {
        return;
    };
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let ca = Arc::new(ensure_server_ca(&pool).await.unwrap());
    let channel_state = Arc::new(NodeChannelState::new(pool.clone(), ca.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(pool.clone()).merge(crate::node_router(pool.clone(), ca));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let human = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"report-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"report-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"report-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, role).await;
    let mut session = Session {
        state: channel_state.clone(),
        node: role.into(),
        token,
        epoch,
    };
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("report-{role}"),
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
    let until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let until = crate::db::decode_utc_timestamp(until, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, None, until).await;
    let first = saved(&session, &client, &base, sender, "correction-first").await;
    let waiting = saved(&session, &client, &base, sender, "correction-waiting").await;
    let first_id = EventId::new();
    let waiting_id = EventId::new();
    let reason = "Publish the exact retained answer without resolving unknown execution";
    let before = unchanged(&pool, tenant).await;
    let denied = publish(&session, first.event, first_id, reason)
        .await
        .unwrap();
    let correction::Outcome::Denied { record_id, .. } = denied else {
        panic!("ordinary H-only node must not adjudicate");
    };
    let actual:bool=sqlx::query_scalar("SELECT action='tenant_admin' AND decision='denied' FROM authorization_records WHERE record_id=$1").bind(record_id).fetch_one(&pool).await.unwrap();
    assert!(actual);
    assert_eq!(unchanged(&pool, tenant).await, before);
    grant_admin(
        &pool,
        tenant,
        owner,
        role,
        &format!("correction-admin-{role}"),
    )
    .await;
    let target = first.event;
    imported(
        &pool,
        tenant,
        role,
        first.offer.request_id,
        epoch,
        move |destination, _| {
            Box::pin(async move {
                assert!(
                    matches!(
                        publish(&destination, target, first_id, reason)
                            .await
                            .unwrap(),
                        correction::Outcome::Refused {
                            reason: correction::Refusal::Incomplete,
                            ..
                        }
                    ),
                    "coincident imported caller cannot recreate original local binding"
                );
            })
        },
    )
    .await;
    sqlx::query("UPDATE authority_grants SET status='revoked' WHERE grant_id=$1")
        .bind(&grant.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    let original = originals(&pool, &first).await;
    let hold = held(&pool, tenant).await;
    let fixed = match publish(&session, first.event, first_id, reason)
        .await
        .unwrap()
    {
        correction::Outcome::Published(value) => value,
        other => {
            panic!("actual Admin+Send publishes with no current Handle prerequisite: {other:?}")
        }
    };
    let actual: (String, String, String, bool, bool, time::OffsetDateTime) = sqlx::query_as(
        "SELECT reply.body, reply.sender_id, reply.recipient_role,
                m.acknowledged_at=reply.created_at AND ans.published_at=reply.created_at,
                eff.outcome->>'kind'='applied' AND eff.effected_at=reply.created_at
                  AND cor.recorded_at=reply.created_at,
                cor.recorded_at
         FROM mailbox_corrections cor
         JOIN mailbox_answers ans USING (tenant_id, input_message_id, recipient_role, report_event_id)
         JOIN role_messages reply ON (reply.tenant_id, reply.message_id)=(ans.tenant_id, ans.reply_message_id)
         JOIN role_messages m ON (m.tenant_id, m.message_id, m.recipient_role)=
            (cor.tenant_id, cor.input_message_id, cor.recipient_role)
         JOIN administrative_effects eff ON (eff.tenant_id, eff.record_id)=(cor.tenant_id, cor.authz_ref)
         WHERE cor.correction_id=$1",
    )
    .bind(first_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (actual.0.as_str(), actual.1.as_str(), actual.2.as_str()),
        (first.body.as_str(), role, sender)
    );
    assert!(actual.3 && actual.4);
    assert_eq!(
        fixed.recorded_at.unix_nanoseconds(),
        actual.5.unix_timestamp_nanos()
    );
    assert_eq!(
        originals(&pool, &first).await,
        original,
        "original unknown accounting and acceptance are immutable"
    );
    assert_eq!(held(&pool, tenant).await, hold);
    let previous = unchanged(&pool, tenant).await;
    let n = no_ops(&pool, tenant).await;
    assert!(
        matches!(publish(&session,first.event,first_id,reason).await.unwrap(),correction::Outcome::Existing(ref receipt) if receipt==&fixed)
    );
    equal_paid_allow_one_effect(previous, unchanged(&pool, tenant).await);
    assert_eq!(no_ops(&pool, tenant).await, n + 1);
    let obsolete = session.clone();
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    assert!(session.epoch > epoch);
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    let previous = unchanged(&pool, tenant).await;
    assert!(matches!(
        publish(&obsolete, first.event, first_id, reason).await,
        Err(report::guarded::Error::Caller(
            MailboxCallerError::Ineligible
        ))
    ));
    assert_eq!(unchanged(&pool, tenant).await, previous);
    assert!(
        matches!(publish(&session,first.event,first_id,reason).await.unwrap(),correction::Outcome::Existing(ref receipt) if receipt==&fixed)
    );
    equal_paid_allow_one_effect(previous, unchanged(&pool, tenant).await);
    assert_eq!(originals(&pool, &first).await, original);
    for (id, why) in [
        (EventId::new(), reason),
        (first_id, "Changed adjudication reason"),
    ] {
        let previous = unchanged(&pool, tenant).await;
        assert!(matches!(
            publish(&session, first.event, id, why).await.unwrap(),
            correction::Outcome::Refused {
                reason: correction::Refusal::Conflict,
                ..
            }
        ));
        equal_paid_allow_one_effect(previous, unchanged(&pool, tenant).await);
    }

    let effect:Value=sqlx::query_scalar("SELECT to_jsonb(eff) FROM administrative_effects eff JOIN mailbox_corrections cor ON(cor.tenant_id,cor.authz_ref)=(eff.tenant_id,eff.record_id) WHERE cor.correction_id=$1").bind(first_id.to_string()).fetch_one(&pool).await.unwrap();
    let effect_id = effect["record_id"].as_str().unwrap();
    sqlx::query("DELETE FROM administrative_effects WHERE record_id=$1")
        .bind(effect_id)
        .execute(&pool)
        .await
        .unwrap();
    let previous = unchanged(&pool, tenant).await;
    assert!(matches!(
        publish(&session, first.event, first_id, reason)
            .await
            .unwrap(),
        correction::Outcome::Refused {
            reason: correction::Refusal::Incomplete,
            ..
        }
    ));
    equal_paid_allow_one_effect(previous, unchanged(&pool, tenant).await);
    sqlx::query("INSERT INTO administrative_effects SELECT * FROM jsonb_populate_record(NULL::administrative_effects,$1)").bind(effect).execute(&pool).await.unwrap();
    let binding: Value =
        sqlx::query_scalar("SELECT to_jsonb(b) FROM mailbox_local_bindings b WHERE command_id=$1")
            .bind(waiting.offer.command_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("DELETE FROM mailbox_local_bindings WHERE command_id=$1")
        .bind(waiting.offer.command_id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    let previous = unchanged(&pool, tenant).await;
    assert!(matches!(
        publish(&session, waiting.event, waiting_id, reason)
            .await
            .unwrap(),
        correction::Outcome::Refused {
            reason: correction::Refusal::Incomplete,
            ..
        }
    ));
    equal_paid_allow_one_effect(previous, unchanged(&pool, tenant).await);
    sqlx::query("INSERT INTO mailbox_local_bindings SELECT * FROM jsonb_populate_record(NULL::mailbox_local_bindings,$1)").bind(binding).execute(&pool).await.unwrap();
    let (foreign_channel, token, other_epoch, _) =
        registered_session(&pool, &base, tenant, sender).await;
    grant_admin(
        &pool,
        tenant,
        owner,
        sender,
        &format!("correction-admin-{sender}"),
    )
    .await;
    let foreign = Session {
        state: channel_state.clone(),
        node: sender.into(),
        token,
        epoch: other_epoch,
    };
    let previous = unchanged(&pool, tenant).await;
    assert!(matches!(
        publish(&foreign, first.event, first_id, reason)
            .await
            .unwrap(),
        correction::Outcome::Refused {
            reason: correction::Refusal::NotFound,
            ..
        }
    ));
    equal_paid_allow_one_effect(previous, unchanged(&pool, tenant).await);

    let previous = unchanged(&pool, tenant).await;
    let audit_before = audits(&pool, tenant).await;
    sqlx::query("CREATE FUNCTION correction_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned correction storage fault'; END $$").execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER correction_fault BEFORE INSERT ON mailbox_corrections FOR EACH ROW EXECUTE FUNCTION correction_fault()").execute(&pool).await.unwrap();
    assert!(matches!(
        publish(&session, waiting.event, waiting_id, reason).await,
        Err(report::guarded::Error::Caller(MailboxCallerError::Guard(
            GuardError::Storage(_)
        )))
    ));
    assert_eq!(unchanged(&pool, tenant).await, previous);
    assert_eq!(audits(&pool, tenant).await, audit_before);
    sqlx::query("DROP TRIGGER correction_fault ON mailbox_corrections")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION correction_fault()")
        .execute(&pool)
        .await
        .unwrap();
    let mut holder = crate::db::begin(&pool).await.unwrap();
    crate::authority::transaction::acquire_in_tx(
        &mut holder,
        tenant.parse().unwrap(),
        GuardMode::Shared,
    )
    .await
    .unwrap();
    sqlx::query("SELECT quota_id FROM usage_quotas WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2 FOR UPDATE").bind(tenant).bind(role).fetch_one(&mut *holder).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let at:time::OffsetDateTime=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at").bind(role).fetch_one(&pool).await.unwrap();
    let worker = session.clone();
    let event = waiting.event;
    let job = tokio::spawn(async move { publish(&worker, event, waiting_id, reason).await });
    let waiter = wait_quota(&pool, holder_pid, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(at, "lease_expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    assert!(matches!(
        job.await.unwrap(),
        Err(report::guarded::Error::Caller(
            MailboxCallerError::Ineligible
        ))
    ));
    assert_eq!(
        unchanged(&pool, tenant).await,
        previous,
        "whole correction tuple and effect rolled back after quota wait"
    );
    assert_eq!(audits(&pool, tenant).await, audit_before);
    assert_eq!(held(&pool, tenant).await, hold);
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    assert!(matches!(
        publish(&session, waiting.event, waiting_id, reason)
            .await
            .unwrap(),
        correction::Outcome::Published(_)
    ));
    assert_eq!(originals(&pool, &first).await, original);
    assert_eq!(held(&pool, tenant).await, hold);
    println!("guarded correction witness: actual signed H-only denial, independent Admin+Send with revoked H, immutable saved unknown/accounting/full holds, exact body and Applied effect; newer-lease fixed replay with NoOp/no extra quota; imported/missing binding or Applied effect and changed id/reason refuse, foreign Admin Role hidden; storage fault and actual no-update quota wait {holder_pid}->{waiter} crossing lease expiry roll back complete reply/quota/ACK/answer/correction/effect/audits; no new attempt or host proof");
    drop((channel, foreign_channel));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
