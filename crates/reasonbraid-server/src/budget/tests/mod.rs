//! Actual thread breaker projection over the owned mixed mailbox history.
//! Threshold/ceiling setup is controlled DATA, not live administrative issuance.

use super::*;
use crate::authority::{transaction::acquire_in_tx, GuardMode};
use crate::mailbox::ledger;
use reasonbraid_core::{MailboxResources, TenantId, ThreadId};
use serde_json::json;

pub(crate) async fn thread_breaker_counts_mailbox(pool: &PgPool, tenant: TenantId) {
    let tenant = tenant.to_string();
    let mailbox = ledger::tenant_total_in_tx(pool, &tenant).await.unwrap();
    assert_eq!(mailbox,serde_json::from_value::<MailboxResources>(json!({"calls":2,"input_tokens":5,"output_tokens":5,"wall_clock_seconds":5})).unwrap(),"three completed known-zero-call originals and two full unknown holds, including corrected saved answer, use one conservative amount rule");
    let before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1")
            .bind(&tenant)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(before, 5);
    let ceiling = format!("ceil_{}", uuid::Uuid::now_v7().simple());
    let thread = ThreadId::new().to_string();
    // Actual existing thread reservation component with an owned ceiling fixture;
    // no thread/ceiling/reservation is ever fabricated for mailbox commands.
    let declared = BudgetDimensions {
        calls: Some(10),
        ..Default::default()
    };
    create_ceiling(pool, &ceiling, &tenant, &thread, &declared)
        .await
        .unwrap();
    let threshold = BudgetDimensions {
        calls: Some(mailbox.calls),
        ..Default::default()
    };
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant.parse().unwrap(), GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query("INSERT INTO spend_breakers (tenant_id,threshold) VALUES($1,$2)")
        .bind(&tenant)
        .bind(serde_json::to_value(&threshold).unwrap())
        .execute(&mut *fixture)
        .await
        .unwrap();
    fixture.commit().await.unwrap();
    let at = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let requested = BudgetDimensions {
        calls: Some(1),
        ..Default::default()
    };
    let result = create_reservation(
        pool,
        &ceiling,
        &tenant,
        &thread,
        &requested,
        Duration::minutes(5),
        at,
    )
    .await;
    assert!(
        matches!(result,Err(BudgetError::Unavailable {ref detail}) if detail.contains("circuit breaker tripped")),
        "next thread call must see existing mailbox spend at the tenant breaker: {result:?}"
    );
    let state:(bool,i64)=sqlx::query_as("SELECT tripped_at IS NOT NULL,(SELECT count(*) FROM budget_reservations WHERE ceiling_id=$2) FROM spend_breakers WHERE tenant_id=$1")
        .bind(&tenant).bind(&ceiling).fetch_one(pool).await.unwrap();
    assert_eq!(
        state,
        (true, 0),
        "actual breaker trip commits without issuing a thread reservation"
    );
    assert_eq!(
        ledger::tenant_total_in_tx(pool, &tenant).await.unwrap(),
        mailbox,
        "breaker inspection/refusal never refunds or rewrites mailbox accounting"
    );
    println!("thread mailbox spend witness: common tenant amount calls2/tokens5/wall5 from known zeros and two unknown full holds, corrected unknown unchanged; actual next thread reservation trips same tenant breaker with partial threshold, no issued hold; mailbox admission/usage integration still separate");
}
