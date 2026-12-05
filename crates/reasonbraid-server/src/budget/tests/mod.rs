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
        .bind(serde_json::to_value(threshold).unwrap())
        .execute(&mut *fixture)
        .await
        .unwrap();
    fixture.commit().await.unwrap();
    let at: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let at = crate::db::decode_utc_timestamp(at, "clock_timestamp").unwrap();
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
        time::Duration::minutes(5),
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

pub(crate) async fn typed_breaker_failure(pool: &PgPool, tenant: TenantId) {
    use crate::authority::transaction::{transact_with_error, GuardError, Limits};
    let tenant_string = tenant.to_string();
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    // Controlled reset of the preceding exact threshold fixture, no live issuer claim.
    sqlx::query("UPDATE spend_breakers SET tripped_at=NULL,tripped_reason=NULL WHERE tenant_id=$1")
        .bind(&tenant_string)
        .execute(&mut *fixture)
        .await
        .unwrap();
    sqlx::query("CREATE FUNCTION test_owned_breaker_trip_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned breaker trip storage fault'; RETURN NULL; END; $$")
        .execute(&mut *fixture).await.unwrap();
    sqlx::query("CREATE TRIGGER test_owned_breaker_trip_fault BEFORE UPDATE ON spend_breakers FOR EACH ROW EXECUTE FUNCTION test_owned_breaker_trip_fault()")
        .execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let ceiling = format!("ceil_{}", uuid::Uuid::now_v7().simple());
    let (ceiling_copy, tenant_copy) = (ceiling.clone(), tenant_string.clone());
    let result:Result<(),GuardError>=transact_with_error(pool,&[(tenant,GuardMode::Shared)],Limits::default(),move|context|Box::pin(async move{
        let declared=BudgetDimensions {calls:Some(10),..Default::default()};
        create_ceiling_in_tx(context.connection(tenant,GuardMode::Shared)?,&ceiling_copy,&tenant_copy,&ThreadId::new().to_string(),&declared).await?;
        prelock_spend_breaker_in_tx(context.transaction(tenant,GuardMode::Shared)?,&tenant_copy).await?;
        let at=crate::authority::transaction::database_now_in_tx(context.connection(tenant,GuardMode::Shared)?).await?;
        let requested=BudgetDimensions {calls:Some(1),..Default::default()};
        let checked=check_spend_breaker_detailed_in_tx(context.connection(tenant,GuardMode::Shared)?,&tenant_copy,&requested,at.into()).await;
        match checked {
            Err(SpendError::Storage(error))=>Err(GuardError::Storage(error)),
            other=>panic!("actual trip SQL fault must remain Storage for whole caller rollback: {other:?}"),
        }
    })).await;
    assert!(
        matches!(result,Err(GuardError::Storage(ref e)) if e.to_string().contains("owned breaker trip storage fault")),
        "actual guarded caller receives original storage failure: {result:?}"
    );
    sqlx::query("DROP TRIGGER test_owned_breaker_trip_fault ON spend_breakers")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION test_owned_breaker_trip_fault()")
        .execute(pool)
        .await
        .unwrap();
    let state:(bool,bool)=sqlx::query_as("SELECT tripped_at IS NOT NULL,EXISTS(SELECT 1 FROM budget_ceilings WHERE ceiling_id=$2) FROM spend_breakers WHERE tenant_id=$1")
        .bind(&tenant_string).bind(ceiling).fetch_one(pool).await.unwrap();
    assert_eq!(state,(false,false),"trip SQL fault rolls back the entire caller's earlier ceiling too; no fictional committed latch");
    println!("typed spend failure witness: actual original transaction prelock returns no permit; trip SQL fault preserved Storage, guarded whole caller rollback removes prior ceiling/no false trip; ordinary logical trip remains separate");

    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE spend_breakers SET tripped_at = TIMESTAMPTZ '270000-01-01 00:00:00+00' \
         WHERE tenant_id = $1",
    )
    .bind(&tenant_string)
    .execute(&mut *fixture)
    .await
    .unwrap();
    let checked = check_spend_breaker_detailed_in_tx(
        &mut *fixture,
        &tenant_string,
        &BudgetDimensions::default(),
        UtcTimestamp::now(),
    )
    .await;
    fixture.rollback().await.unwrap();
    assert!(
        matches!(
            checked,
            Err(SpendError::Storage(sqlx::Error::ColumnDecode { ref index, .. }))
                if index == "tripped_at"
        ),
        "a stored trip outside the shared calendar must be a storage failure: {checked:?}"
    );
}
