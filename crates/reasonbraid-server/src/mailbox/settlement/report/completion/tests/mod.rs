//! Actual caller transaction completion, not authenticated node/host qualification.

use super::super::{
    publication::tests::{configure, offer, report as answer_report, source},
    Receipt,
};
use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::mailbox::{ledger, reservation::Stored as Command};
use reasonbraid_core::{
    EventId, MailboxFailureReason, MailboxUnknownReason, MailboxUsage, TenantId,
};
use serde_json::json;
use sqlx::PgPool;

fn context(original: &Command, event: EventId, epoch: i64) -> Context {
    Context {
        scope: super::super::super::Scope {
            tenant: original.tenant_id.parse().unwrap(),
            node: original.node_id.parse().unwrap(),
        },
        event,
        lease_epoch: epoch,
        channel_version: 9,
        authz_ref: original.authz_ref.parse().unwrap(),
    }
}
async fn run(
    pool: &PgPool,
    principal: &GrantSubject,
    original: &Command,
    report: &MailboxReport,
    event: EventId,
    epoch: i64,
) -> Result<Outcome, Error> {
    let (principal, report, context) = (
        principal.clone(),
        report.clone(),
        context(original, event, epoch),
    );
    let tenant = context.scope.tenant;
    transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        Limits::default(),
        move |transaction| {
            Box::pin(
                async move { complete_in_tx(transaction, &principal, &context, &report).await },
            )
        },
    )
    .await
}
async fn snapshot(pool: &PgPool, original: &Command) -> (String, i64, i64, bool, i64, i64) {
    sqlx::query_as("SELECT a.state,(SELECT count(*) FROM mailbox_report_receipts r WHERE r.tenant_id=c.tenant_id AND r.command_id=c.command_id),(SELECT count(*) FROM mailbox_answers ans WHERE ans.tenant_id=c.tenant_id AND ans.input_message_id=c.input_message_id),(SELECT acknowledged_at IS NOT NULL FROM role_messages WHERE tenant_id=c.tenant_id AND message_id=c.input_message_id),(SELECT count(*) FROM role_messages reply WHERE reply.tenant_id=c.tenant_id AND reply.reply_to=c.input_message_id),(SELECT count(*) FROM quota_events e JOIN usage_quotas q USING(quota_id) WHERE q.tenant_id=c.tenant_id AND q.scope_kind='sender' AND q.scope_id=c.recipient_role) FROM mailbox_commands c JOIN mailbox_command_accounting a ON(a.tenant_id,a.command_id)=(c.tenant_id,c.command_id) WHERE c.tenant_id=$1 AND c.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(pool).await.unwrap()
}
fn recorded(outcome: Outcome) -> Receipt {
    let Outcome::Recorded(receipt) = outcome else {
        panic!("complete actual caller transaction must record: {outcome:?}")
    };
    receipt
}

pub(crate) async fn terminal_flow(
    pool: &PgPool,
    tenant: TenantId,
    principal: &GrantSubject,
    peer: &str,
    transport: (&reqwest::Client, &str),
    originals: &[Command; 2],
) {
    let role = principal.id_string();
    let grant = format!("grt_{}", uuid::Uuid::now_v7().simple());
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    // Owned fresh explicit Handle fixture AFTER prior expiry assertion; no live issuer claim.
    sqlx::query("INSERT INTO authority_grants (grant_id,boundary_id,tenant_id,issuer,subject_kind,subject_id,actions,selector,risk_ceiling,spend_limits,delegable,valid_from,expires_at,status) SELECT $1,boundary_id,tenant_id,issuer,subject_kind,subject_id,'[\"message_handle\"]'::jsonb,selector,risk_ceiling,spend_limits,false,valid_from,expires_at,status FROM authority_grants WHERE tenant_id=$2 AND subject_kind='role' AND subject_id=$3 AND status='active' AND actions @> '[\"message_send\"]'::jsonb LIMIT 1")
        .bind(grant).bind(tenant.to_string()).bind(&role).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let input = source(transport, peer, &role, "terminal-original-third").await;
    configure(pool, tenant, &role, 3, &originals[0].authz_ref, false).await;
    let original = offer(pool, tenant, principal, &input).await;
    let report = answer_report(&original);
    let event = EventId::new();
    let before = snapshot(pool, &original).await;
    let (caller, report_copy, ctx) = (
        principal.clone(),
        report.clone(),
        context(&original, event, 1),
    );
    let aborted: Result<(), Error> = transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        Limits::default(),
        move |transaction| {
            Box::pin(async move {
                assert!(matches!(
                    complete_in_tx(transaction, &caller, &ctx, &report_copy).await?,
                    Outcome::Recorded(_)
                ));
                Err(Error::RollbackRequired)
            })
        },
    )
    .await;
    assert!(matches!(aborted, Err(Error::RollbackRequired)));
    assert_eq!(
        snapshot(pool, &original).await,
        before,
        "caller rollback includes reply/quota/ACK/accounting/receipt/answer"
    );
    let receipt = recorded(
        run(pool, principal, &original, &report, event, 1)
            .await
            .unwrap(),
    );
    let committed = snapshot(pool, &original).await;
    assert_eq!(committed, ("answered".into(), 1, 1, true, 1, before.5 + 1));
    let linked:bool=sqlx::query_scalar("SELECT a.action='message_send' AND a.decision='allowed' AND r.authz_ref=ans.authz_ref AND a.decided_at=reply.created_at AND input.acknowledged_at=reply.created_at AND r.report_json=$3 FROM mailbox_report_receipts r JOIN mailbox_answers ans ON (ans.tenant_id,ans.report_event_id)=(r.tenant_id,r.event_id) JOIN authorization_records a ON (a.tenant_id,a.record_id)=(r.tenant_id,r.authz_ref) JOIN role_messages reply ON (reply.tenant_id,reply.message_id)=(r.tenant_id,r.reply_message_id) JOIN role_messages input ON (input.tenant_id,input.message_id)=(r.tenant_id,r.input_message_id) WHERE r.tenant_id=$1 AND r.command_id=$2")
        .bind(tenant.to_string()).bind(&original.command_id).bind(serde_json::to_string(&report).unwrap()).fetch_one(pool).await.unwrap();
    assert!(
        linked,
        "actual current send audit and exact canonical report bind terminal effects"
    );
    let replay = run(pool, principal, &original, &report, event, 2)
        .await
        .unwrap();
    assert!(
        matches!(replay,Outcome::Existing(ref first) if first==&receipt),
        "first replay precedes today's source/ACK gates: {replay:?}"
    );
    assert_eq!(
        snapshot(pool, &original).await,
        committed,
        "replay adds no quota/reply/ACK or terminal mutation"
    );
    let mut changed = report.clone();
    changed.usage.as_mut().unwrap().calls = Some(1);
    assert_eq!(
        run(pool, principal, &original, &changed, event, 2)
            .await
            .unwrap(),
        Outcome::Refused(Refusal::Conflict)
    );

    let mut failed = answer_report(&originals[0]);
    failed.outcome = MailboxOutcome::KnownFailure {
        reason: MailboxFailureReason::ExecutionFailed,
    };
    recorded(
        run(pool, principal, &originals[0], &failed, EventId::new(), 1)
            .await
            .unwrap(),
    );
    let failure = snapshot(pool, &originals[0]).await;
    assert_eq!(
        (failure.0, failure.1, failure.2, failure.3, failure.4),
        ("closed_no_reply".into(), 1, 0, false, 0)
    );
    let late = answer_report(&originals[1]);
    recorded(
        run(pool, principal, &originals[1], &late, EventId::new(), 1)
            .await
            .unwrap(),
    );
    let policy = snapshot(pool, &originals[1]).await;
    assert_eq!(
        (policy.0, policy.1, policy.2, policy.3, policy.4),
        ("closed_no_reply".into(), 1, 0, false, 0)
    );
    let reason:String=sqlx::query_scalar("SELECT no_reply_reason FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2").bind(tenant.to_string()).bind(&originals[1].command_id).fetch_one(pool).await.unwrap();
    assert_eq!(reason, "policy_changed");

    let fourth = source(transport, peer, &role, "terminal-original-fourth").await;
    configure(pool, tenant, &role, 4, &originals[0].authz_ref, false).await;
    let unknown_original = offer(pool, tenant, principal, &fourth).await;
    let mut unknown = answer_report(&unknown_original);
    unknown.outcome = MailboxOutcome::OutcomeUnknown {
        reason: MailboxUnknownReason::CompletionUnavailable,
    };
    unknown.usage = Some(MailboxUsage {
        calls: Some(0),
        input_tokens: Some(0),
        output_tokens: Some(0),
        wall_clock_seconds: Some(0),
    });
    let unknown_event = EventId::new();
    let accepted = recorded(
        run(
            pool,
            principal,
            &unknown_original,
            &unknown,
            unknown_event,
            1,
        )
        .await
        .unwrap(),
    );
    let state = snapshot(pool, &unknown_original).await;
    assert_eq!(
        (state.0, state.1, state.2, state.3, state.4),
        ("outcome_unknown".into(), 1, 0, false, 0)
    );
    let mut tx = crate::db::begin(pool).await.unwrap();
    let totals = ledger::totals(
        &mut tx,
        &unknown_original.tenant_id,
        &unknown_original.recipient_role,
        &unknown_original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(
        totals.root,
        serde_json::from_value(
            json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1})
        )
        .unwrap()
    );
    assert_eq!(totals.root_open, 1);
    tx.rollback().await.unwrap();
    assert_eq!(
        run(
            pool,
            principal,
            &unknown_original,
            &unknown,
            unknown_event,
            2
        )
        .await
        .unwrap(),
        Outcome::Existing(accepted)
    );
    assert_eq!(
        snapshot(pool, &original).await,
        committed,
        "new policy and unknown handling never rewrite first answered history"
    );
    println!("ordinary completion witness: whole caller rollback/commit of reply/quota/ACK/accounting/receipt/answer, actual current send audit, first replay/newer epoch/conflict, known failure/policy no-reply, sticky unknown observed-zero full hold");
}
