//! Actual private correction transaction; no legitimate issuer/host qualification.

use super::super::publication::tests::{configure, offer, report, source};
use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::mailbox::{ledger, reservation::Stored as Command, settlement::Disposition};
use reasonbraid_core::{AuthorizationRecordId, TargetSelector};
use serde_json::Value;
use sqlx::PgPool;

fn delegation(role: &GrantSubject) -> DelegationConstraints {
    DelegationConstraints {
        on_behalf_of: role.clone(),
        scope: TargetSelector::TenantWide,
        purpose: Some("Publish archived original answer".into()),
    }
}
fn reason() -> AdministrativeReason {
    AdministrativeReason::new(
        "Publish retained original answer without resolving unknown execution",
    )
    .unwrap()
}
fn request<'a>(
    tenant: TenantId,
    principal: &'a GrantSubject,
    delegation: Option<&'a DelegationConstraints>,
    ids: (EventId, EventId),
    reason: &'a AdministrativeReason,
) -> Request<'a> {
    Request {
        tenant,
        principal,
        delegation,
        event: ids.0,
        correction: ids.1,
        reason,
    }
}
async fn run(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
    delegation: Option<DelegationConstraints>,
    ids: (EventId, EventId),
    reason: AdministrativeReason,
) -> Result<Outcome, Error> {
    transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                publish_in_tx(
                    context,
                    &request(tenant, &principal, delegation.as_ref(), ids, &reason),
                )
                .await
            })
        },
    )
    .await
}
async fn history(pool: &PgPool, original: &Command) -> (Value, Value) {
    sqlx::query_as("SELECT to_jsonb(a),to_jsonb(r) FROM mailbox_command_accounting a JOIN mailbox_report_receipts r USING(tenant_id,command_id) WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(pool).await.unwrap()
}
async fn counts(pool: &PgPool, original: &Command) -> (i64, i64, bool, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM role_messages WHERE tenant_id=c.tenant_id AND reply_to=c.input_message_id),(SELECT count(*) FROM quota_events e JOIN usage_quotas q USING(quota_id) WHERE q.tenant_id=c.tenant_id AND q.scope_kind='sender' AND q.scope_id=c.recipient_role),(SELECT acknowledged_at IS NOT NULL FROM role_messages WHERE tenant_id=c.tenant_id AND message_id=c.input_message_id),(SELECT count(*) FROM mailbox_answers WHERE tenant_id=c.tenant_id AND input_message_id=c.input_message_id AND recipient_role=c.recipient_role),(SELECT count(*) FROM mailbox_corrections WHERE tenant_id=c.tenant_id AND input_message_id=c.input_message_id AND recipient_role=c.recipient_role) FROM mailbox_commands c WHERE c.tenant_id=$1 AND c.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(pool).await.unwrap()
}

pub(crate) async fn saved_answer_flow(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
    peer: &str,
    transport: (&reqwest::Client, &str),
) {
    let audit:String=sqlx::query_scalar("SELECT record_id FROM authorization_records WHERE tenant_id=$1 AND actor=$2 AND action='message_send' AND decision='allowed' LIMIT 1")
        .bind(tenant.to_string()).bind(reasonbraid_core::actor_handle_for_subject(role).to_string()).fetch_one(pool).await.unwrap();
    let input = source(
        transport,
        peer,
        &role.id_string(),
        "correction-original-fifth",
    )
    .await;
    configure(pool, tenant, &role.id_string(), 5, &audit, false).await;
    let original = offer(pool, tenant, role, &input).await;
    let saved = report(&original);
    let ids = (EventId::new(), EventId::new());
    let mut tx = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut tx, tenant, GuardMode::Shared)
        .await
        .unwrap();
    assert!(matches!(
        super::super::accept_in_tx(
            &mut tx,
            &super::super::Context {
                scope: Scope {
                    tenant,
                    node: original.node_id.parse().unwrap()
                },
                event: ids.0,
                lease_epoch: 1,
                channel_version: 9,
                authz_ref: original.authz_ref.parse::<AuthorizationRecordId>().unwrap(),
            },
            &saved,
            Disposition::CompletionUncertain
        )
        .await
        .unwrap(),
        super::super::Outcome::Recorded(_)
    ));
    tx.commit().await.unwrap();
    let baseline = history(pool, &original).await;
    let before = counts(pool, &original).await;
    let delegated = delegation(role);
    assert!(
        matches!(
            run(pool, tenant, role.clone(), None, ids, reason())
                .await
                .unwrap(),
            Outcome::Denied { .. }
        ),
        "Role Send/Handle cannot supply administrative authority"
    );
    for acknowledged in [false, true] {
        let (caller, delegated, original_copy) =
            (administrator.clone(), delegated.clone(), original.clone());
        let result:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move{
            // Owned rollback-only source DATA edits, not a public mutation API.
            let sql=if acknowledged {"UPDATE role_messages SET acknowledged_at=clock_timestamp() WHERE tenant_id=$1 AND message_id=$2"} else {"UPDATE role_messages SET body=body||' drift' WHERE tenant_id=$1 AND message_id=$2"};
            sqlx::query(sql).bind(tenant.to_string()).bind(&original_copy.input_message_id).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
            let result=publish_in_tx(context,&request(tenant,&caller,Some(&delegated),ids,&reason())).await?;
            assert!(matches!(result,Outcome::Refused {reason:Refusal::Publication(found),..} if found==if acknowledged {MailboxNoReplyReason::InputAcknowledged} else {MailboxNoReplyReason::ReplyRefused}),"actual current source gate refuses: {result:?}");
            Err(Error::RollbackRequired)
        })).await;
        assert!(matches!(result, Err(Error::RollbackRequired)));
        assert_eq!(counts(pool, &original).await, before);
    }
    let (caller, delegated_copy, pool_read, original_copy) = (
        administrator.clone(),
        delegated.clone(),
        pool.clone(),
        original.clone(),
    );
    let result: Result<(), Error> = transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                assert!(matches!(
                    publish_in_tx(
                        context,
                        &request(tenant, &caller, Some(&delegated_copy), ids, &reason())
                    )
                    .await?,
                    Outcome::Published(_)
                ));
                assert_eq!(
                    counts(&pool_read, &original_copy).await,
                    before,
                    "all provisional publication effects invisible before caller commit"
                );
                Err(Error::RollbackRequired)
            })
        },
    )
    .await;
    assert!(matches!(result, Err(Error::RollbackRequired)));
    assert_eq!(counts(pool, &original).await, before);
    assert_eq!(history(pool, &original).await, baseline);
    let Outcome::Published(receipt) = run(
        pool,
        tenant,
        administrator.clone(),
        Some(delegated.clone()),
        ids,
        reason(),
    )
    .await
    .unwrap() else {
        panic!("current actual admin and caller/source Send publish saved original")
    };
    let committed = counts(pool, &original).await;
    assert_eq!(committed, (1, before.1 + 1, true, 1, 1));
    assert_eq!(
        history(pool, &original).await,
        baseline,
        "unknown accounting and original receipt remain byte-for-byte data equal"
    );
    let body: String =
        sqlx::query_scalar("SELECT body FROM role_messages WHERE tenant_id=$1 AND message_id=$2")
            .bind(tenant.to_string())
            .bind(&receipt.reply_message_id)
            .fetch_one(pool)
            .await
            .unwrap();
    let MailboxOutcome::Answer { body: expected } = &saved.outcome else {
        unreachable!()
    };
    assert_eq!(body, expected.as_str());
    assert_eq!(
        run(
            pool,
            tenant,
            administrator.clone(),
            Some(delegated.clone()),
            ids,
            reason()
        )
        .await
        .unwrap(),
        Outcome::Existing(receipt)
    );
    assert_eq!(
        counts(pool, &original).await,
        committed,
        "exact replay creates no publication/quota/ACK"
    );
    assert!(matches!(
        run(
            pool,
            tenant,
            administrator.clone(),
            Some(delegated.clone()),
            ids,
            AdministrativeReason::new("Different requested reason").unwrap()
        )
        .await
        .unwrap(),
        Outcome::Refused {
            reason: Refusal::Conflict,
            ..
        }
    ));
    let (caller, delegated_copy) = (administrator.clone(), delegated.clone());
    let result:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move{
        sqlx::query("DELETE FROM administrative_effects e USING mailbox_corrections c WHERE (e.tenant_id,e.record_id)=(c.tenant_id,c.authz_ref) AND c.tenant_id=$1 AND c.report_event_id=$2")
            .bind(tenant.to_string()).bind(ids.0.to_string()).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
        let replay=publish_in_tx(context,&request(tenant,&caller,Some(&delegated_copy),ids,&reason())).await?;
        assert!(matches!(replay,Outcome::Refused {reason:Refusal::Incomplete,..}),"missing actual applied effect must refuse replay, not repair history: {replay:?}");
        Err(Error::RollbackRequired)
    })).await;
    assert!(matches!(result, Err(Error::RollbackRequired)));
    let (caller, delegated_copy) = (administrator.clone(), delegated.clone());
    let result:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move{
        sqlx::query("UPDATE authority_grants SET status='revoked' WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"message_send\"]'::jsonb")
            .bind(tenant.to_string()).bind(caller.id_string()).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
        assert!(matches!(publish_in_tx(context,&request(tenant,&caller,Some(&delegated_copy),ids,&reason())).await?,Outcome::Refused {reason:Refusal::SendPermission,..}),"complete old history cannot replace actual caller's current Send");
        Err(Error::RollbackRequired)
    })).await;
    assert!(matches!(result, Err(Error::RollbackRequired)));
    assert_eq!(counts(pool, &original).await, committed);
    assert_eq!(history(pool, &original).await, baseline);
    let mut tx = crate::db::begin(pool).await.unwrap();
    let totals = ledger::totals(
        &mut tx,
        &original.tenant_id,
        &original.recipient_role,
        &original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(totals.root_open, 1);
    assert_eq!(
        totals.root,
        serde_json::from_value(
            serde_json::json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1})
        )
        .unwrap()
    );
    tx.rollback().await.unwrap();
    let no_op:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM administrative_effects WHERE tenant_id=$1 AND operation->>'report_event_id'=$2 AND outcome->>'kind'='no_op')")
        .bind(tenant.to_string()).bind(ids.0.to_string()).fetch_one(pool).await.unwrap();
    assert!(
        no_op,
        "replay records a fresh typed NoOp under current permission"
    );
    println!("saved-answer correction witness: actual caller/delegation/current admin+Send, exact archived body and current source/ACK refusals, whole rollback/commit reply/quota/ACK/answer/correction/Applied effect, same first replay/conflict/current denial/required effect, immutable unknown receipt/accounting/full hold and slot");
}
