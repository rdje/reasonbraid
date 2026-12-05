//! Actual shared latch/current gates; controlled fixtures, no node/host qualification.

use super::super::{admit_and_reserve_in_tx, Outcome, Refusal, Request};
use crate::authority::{
    transaction::{acquire_in_tx, transact_with_error, GuardError, Limits},
    GuardMode,
};
use crate::budget;
use crate::mailbox::settlement::report::publication::tests::{configure, source};
use crate::mailbox::{
    ledger,
    pending::{self, ExposureOutcome, PendingOutcome},
};
use chrono::{Duration as ChronoDuration, Utc};
use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, BudgetDimensions, BudgetError, GrantSubject,
    MailboxCommandId, MailboxMessageRef, NodeId, TenantId, ThreadId,
};
use sqlx::{PgPool, Postgres, Transaction};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

#[derive(Clone, Copy)]
struct Binding {
    tenant: TenantId,
    role: AgentRoleId,
    node: NodeId,
}
impl Binding {
    fn request<'a>(&self, input: &'a MailboxMessageRef) -> Request<'a> {
        Request {
            tenant: self.tenant,
            recipient: self.role,
            input,
            command: MailboxCommandId::new(),
            node: self.node.into(),
            lease_epoch: 1,
            not_after: (Utc::now() + ChronoDuration::minutes(1)).into(),
        }
    }
}
async fn pid(tx: &mut Transaction<'_, Postgres>) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut **tx)
        .await
        .unwrap()
}
async fn arm(pool: &PgPool, tenant: TenantId, calls: u64) {
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let threshold = BudgetDimensions {
        calls: Some(calls),
        ..Default::default()
    };
    let changed=sqlx::query("UPDATE spend_breakers SET threshold=$2,tripped_at=NULL,tripped_reason=NULL WHERE tenant_id=$1")
        .bind(tenant.to_string()).bind(serde_json::to_value(threshold).unwrap()).execute(&mut *fixture).await.unwrap();
    assert_eq!(
        changed.rows_affected(),
        1,
        "controlled preceding breaker exists"
    );
    fixture.commit().await.unwrap();
}
async fn ceiling(pool: &PgPool, tenant: TenantId) -> (String, String) {
    let id = format!("ceil_{}", uuid::Uuid::now_v7().simple());
    let thread = ThreadId::new().to_string();
    budget::create_ceiling(
        pool,
        &id,
        &tenant.to_string(),
        &thread,
        &BudgetDimensions {
            calls: Some(10),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    (id, thread)
}
async fn empty_admission(pool: &PgPool, binding: Binding, input: &MailboxMessageRef) {
    let count:(i64,i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM mailbox_roots WHERE tenant_id=$1 AND root_message_id=$2),(SELECT count(*) FROM mailbox_message_lineage WHERE tenant_id=$1 AND message_id=$2),(SELECT count(*) FROM mailbox_handlings WHERE tenant_id=$1 AND input_message_id=$2),(SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1 AND input_message_id=$2)")
        .bind(binding.tenant.to_string()).bind(input.as_str()).fetch_one(pool).await.unwrap();
    assert_eq!(
        count,
        (0, 0, 0, 0),
        "refused new input has no root/lineage/handling/command"
    );
}
async fn blocked(pool: &PgPool, holder: i32, receiver: oneshot::Receiver<i32>) -> i32 {
    let waiter = receiver.await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let observed:bool=sqlx::query_scalar("SELECT $1=ANY(pg_blocking_pids($2)) AND EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%spend_breakers%')")
            .bind(holder).bind(waiter).fetch_one(pool).await.unwrap();
        if observed {
            return waiter;
        }
        assert!(
            Instant::now() < deadline,
            "actual waiter must block on shared tenant breaker"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
async fn thread_waiter(
    pool: PgPool,
    tenant: TenantId,
    target: (String, String),
    sender: oneshot::Sender<i32>,
) -> Result<budget::Reservation, BudgetError> {
    let mut tx = crate::db::begin(&pool).await.unwrap();
    acquire_in_tx(&mut tx, tenant, GuardMode::Shared)
        .await
        .unwrap();
    sender.send(pid(&mut tx).await).unwrap();
    let at = crate::authority::transaction::database_now_in_tx(&mut tx)
        .await
        .unwrap();
    let result = budget::create_reservation_in_tx(
        &mut *tx,
        &target.0,
        &tenant.to_string(),
        &target.1,
        &BudgetDimensions {
            calls: Some(1),
            ..Default::default()
        },
        time::Duration::minutes(5),
        at.into(),
    )
    .await;
    tx.commit().await.unwrap();
    result
}
async fn mailbox_waiter(
    pool: PgPool,
    binding: Binding,
    input: MailboxMessageRef,
    sender: oneshot::Sender<i32>,
) -> Outcome {
    let mut tx = crate::db::begin(&pool).await.unwrap();
    acquire_in_tx(&mut tx, binding.tenant, GuardMode::Shared)
        .await
        .unwrap();
    sender.send(pid(&mut tx).await).unwrap();
    let result = admit_and_reserve_in_tx(&mut tx, &binding.request(&input))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    result
}

pub(crate) async fn shared_admission(
    pool: &PgPool,
    tenant: TenantId,
    principal: &GrantSubject,
    peer: &str,
    transport: (&reqwest::Client, &str),
) {
    let GrantSubject::Role(role) = principal else {
        panic!("supplied original enrolled Role")
    };
    // Selector DATA only, matching the other private reservation controls. No
    // actual node credential/lease/local binding or physical execution claim.
    let binding = Binding {
        tenant,
        role: *role,
        node: NodeId::new(),
    };
    let audit:String=sqlx::query_scalar("SELECT record_id FROM authorization_records WHERE tenant_id=$1 AND actor=$2 AND action='message_send' AND decision='allowed' LIMIT 1")
        .bind(tenant.to_string()).bind(actor_handle_for_subject(principal).to_string()).fetch_one(pool).await.unwrap();
    configure(pool, tenant, &role.to_string(), 8, &audit, false).await;
    let first = source(transport, peer, &role.to_string(), "breaker-first-mailbox").await;
    let second = source(transport, peer, &role.to_string(), "breaker-second-mailbox").await;
    let fault = source(
        transport,
        peer,
        &role.to_string(),
        "breaker-storage-mailbox",
    )
    .await;
    let expiring = source(
        transport,
        peer,
        &role.to_string(),
        "breaker-expiring-mailbox",
    )
    .await;
    let base = ledger::tenant_total_in_tx(pool, &tenant.to_string())
        .await
        .unwrap();
    assert_eq!(base.calls, 2);
    arm(pool, tenant, base.calls + 1).await;
    let target = ceiling(pool, tenant).await;
    let mut holder = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut holder, tenant, GuardMode::Shared)
        .await
        .unwrap();
    let holder_pid = pid(&mut holder).await;
    let PendingOutcome::New(private) =
        pending::reserve_in_tx(&mut holder, &binding.request(&first))
            .await
            .unwrap()
    else {
        panic!("first eligible mailbox hold fits declared shared headroom")
    };
    let ExposureOutcome::Exposed(offered) = private.expose().await.unwrap() else {
        panic!("actual conservative exposure window")
    };
    let (sender, receiver) = oneshot::channel();
    let waiting = tokio::spawn(thread_waiter(pool.clone(), tenant, target, sender));
    let waiter = blocked(pool, holder_pid, receiver).await;
    holder.commit().await.unwrap();
    assert!(
        matches!(waiting.await.unwrap(),Err(BudgetError::Unavailable {ref detail}) if detail.contains("circuit breaker")),
        "thread waiter sees committed mailbox hold and trips"
    );
    let mail = ledger::tenant_total_in_tx(pool, &tenant.to_string())
        .await
        .unwrap();
    assert_eq!(mail.calls, base.calls + 1);
    assert_eq!(offered.original.recipient_role, role.to_string());
    println!("mailbox→thread breaker wait witness: holder={holder_pid} waiter={waiter}; actual first mailbox hold commits before thread denial");

    arm(pool, tenant, mail.calls + 1).await;
    let target = ceiling(pool, tenant).await;
    let mut holder = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut holder, tenant, GuardMode::Shared)
        .await
        .unwrap();
    let holder_pid = pid(&mut holder).await;
    let at = crate::authority::transaction::database_now_in_tx(&mut holder)
        .await
        .unwrap();
    budget::create_reservation_in_tx(
        &mut *holder,
        &target.0,
        &tenant.to_string(),
        &target.1,
        &BudgetDimensions {
            calls: Some(1),
            ..Default::default()
        },
        time::Duration::minutes(5),
        at.into(),
    )
    .await
    .unwrap();
    let (sender, receiver) = oneshot::channel();
    let waiting = tokio::spawn(mailbox_waiter(
        pool.clone(),
        binding,
        second.clone(),
        sender,
    ));
    let waiter = blocked(pool, holder_pid, receiver).await;
    holder.commit().await.unwrap();
    let result = waiting.await.unwrap();
    assert!(
        matches!(result,Outcome::Refused(Refusal::SpendBreaker {ref reason}) if reason.contains("circuit breaker")),
        "mailbox waiter sees committed thread hold: {result:?}"
    );
    empty_admission(pool, binding, &second).await;
    let tripped: bool =
        sqlx::query_scalar("SELECT tripped_at IS NOT NULL FROM spend_breakers WHERE tenant_id=$1")
            .bind(tenant.to_string())
            .fetch_one(pool)
            .await
            .unwrap();
    assert!(tripped, "logical mailbox refusal commits actual latch");
    println!("thread→mailbox breaker wait witness: holder={holder_pid} waiter={waiter}; actual thread hold commits before mailbox denial/no admission rows");
    storage_failure(pool, binding, &fault, mail.calls + 1).await;
    expiry(pool, binding, &expiring).await;
    assert_eq!(
        ledger::tenant_total_in_tx(pool, &tenant.to_string())
            .await
            .unwrap(),
        mail,
        "refused/storage/expired attempts add no mailbox hold or refund"
    );
    println!("shared mailbox admission witness: actual common latch both orderings, post-wait current Handle, logical trip/no new root/lineage/H/C, actual storage whole rollback, existing conservative holds unchanged; no node/lease/host qualification");
}

async fn storage_failure(pool: &PgPool, binding: Binding, input: &MailboxMessageRef, limit: u64) {
    arm(pool, binding.tenant, limit).await;
    sqlx::query("CREATE FUNCTION test_mailbox_breaker_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned mailbox breaker storage fault'; RETURN NULL; END; $$").execute(pool).await.unwrap();
    sqlx::query("CREATE TRIGGER test_mailbox_breaker_fault BEFORE UPDATE ON spend_breakers FOR EACH ROW EXECUTE FUNCTION test_mailbox_breaker_fault()").execute(pool).await.unwrap();
    let ceiling = format!("ceil_{}", uuid::Uuid::now_v7().simple());
    let (input, ceiling_copy) = (input.clone(), ceiling.clone());
    let input_read = input.clone();
    let result:Result<(),GuardError>=transact_with_error(pool,&[(binding.tenant,GuardMode::Shared)],Limits::default(),move|context|Box::pin(async move{
        budget::create_ceiling_in_tx(context.connection(binding.tenant,GuardMode::Shared)?,&ceiling_copy,&binding.tenant.to_string(),&ThreadId::new().to_string(),&BudgetDimensions {calls:Some(10),..Default::default()}).await?;
        let result=admit_and_reserve_in_tx(context.transaction(binding.tenant,GuardMode::Shared)?,&binding.request(&input)).await?;
        panic!("actual mailbox trip storage must error, not commit logical refusal: {result:?}");
    })).await;
    assert!(
        matches!(result,Err(GuardError::Storage(ref error)) if error.to_string().contains("owned mailbox breaker storage fault")),
        "mailbox propagates actual storage for whole rollback: {result:?}"
    );
    sqlx::query("DROP TRIGGER test_mailbox_breaker_fault ON spend_breakers")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION test_mailbox_breaker_fault()")
        .execute(pool)
        .await
        .unwrap();
    let result:(bool,bool)=sqlx::query_as("SELECT tripped_at IS NOT NULL,EXISTS(SELECT 1 FROM budget_ceilings WHERE ceiling_id=$2) FROM spend_breakers WHERE tenant_id=$1")
        .bind(binding.tenant.to_string()).bind(ceiling).fetch_one(pool).await.unwrap();
    assert_eq!(result, (false, false));
    empty_admission(pool, binding, &input_read).await;
}
async fn expiry(pool: &PgPool, binding: Binding, input: &MailboxMessageRef) {
    arm(pool, binding.tenant, 100).await;
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, binding.tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let changed=sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '2 seconds' WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2 AND actions @> '[\"message_handle\"]'::jsonb")
        .bind(binding.tenant.to_string()).bind(binding.role.to_string()).execute(&mut *fixture).await.unwrap();
    assert!(changed.rows_affected() > 0);
    fixture.commit().await.unwrap();
    let mut holder = crate::db::begin(pool).await.unwrap();
    let holder_pid = pid(&mut holder).await;
    budget::prelock_spend_breaker_in_tx(&mut holder, &binding.tenant.to_string())
        .await
        .unwrap();
    let (sender, receiver) = oneshot::channel();
    let waiting = tokio::spawn(mailbox_waiter(pool.clone(), binding, input.clone(), sender));
    let waiter = blocked(pool, holder_pid, receiver).await;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let expired:bool=sqlx::query_scalar("SELECT bool_and(clock_timestamp()>=expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2 AND actions @> '[\"message_handle\"]'::jsonb")
            .bind(binding.tenant.to_string()).bind(binding.role.to_string()).fetch_one(pool).await.unwrap();
        if expired {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "owned Handle grants expire across actual latch wait"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let result = waiting.await.unwrap();
    let Outcome::Refused(Refusal::Authorization { record_id, .. }) = result else {
        panic!("post-latch current Handle must deny before new command: {result:?}")
    };
    let fresh:bool=sqlx::query_scalar("SELECT a.action='message_handle' AND a.decision='denied' AND a.decided_at>=(SELECT max(expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$3 AND actions @> '[\"message_handle\"]'::jsonb) FROM authorization_records a WHERE a.tenant_id=$1 AND a.record_id=$2")
        .bind(binding.tenant.to_string()).bind(record_id).bind(binding.role.to_string()).fetch_one(pool).await.unwrap();
    assert!(fresh);
    empty_admission(pool, binding, input).await;
    println!("mailbox Handle breaker wait witness: holder={holder_pid} waiter={waiter}; actual grant expired across latch wait, fresh denial/no new command");
}
