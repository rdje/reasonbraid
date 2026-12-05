use super::*;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

pub(super) async fn administrator_across_site_wait(pool: &PgPool, original: &Request) {
    let tenant = original.tenant;
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let saved:Vec<(String,OffsetDateTime)>=sqlx::query_as("SELECT grant_id,expires_at FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
        .bind(tenant.to_string()).bind(original.principal.to_string()).fetch_all(&mut *fixture).await.unwrap();
    assert!(!saved.is_empty());
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '2 seconds' WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
        .bind(tenant.to_string()).bind(original.principal.to_string()).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let mut holder = crate::db::begin(pool).await.unwrap();
    sqlx::query("SELECT guard_id FROM site_authority_guard WHERE guard_id=1 FOR UPDATE")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let mut request = original.clone();
    request.request = EventId::new();
    request.requested_expires_at = request
        .requested_expires_at
        .checked_add_millis(3_600_000)
        .unwrap();
    let (db, probe) = (pool.clone(), request.clone());
    let waiting = tokio::spawn(async move { run(&db, probe).await });
    let deadline = Instant::now() + Duration::from_secs(5);
    let waiter = loop {
        let blocked:Vec<(i32,OffsetDateTime)>=sqlx::query_as("SELECT pid,xact_start FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%site_authority_guard%'")
            .bind(holder_pid).fetch_all(pool).await.unwrap();
        if !blocked.is_empty() {
            assert_eq!(blocked.len(), 1);
            let expires:OffsetDateTime=sqlx::query_scalar("SELECT min(expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
                .bind(tenant.to_string()).bind(original.principal.to_string()).fetch_one(pool).await.unwrap();
            assert!(
                blocked[0].1 < expires,
                "actual worker reaches the site wait while admin is still live"
            );
            break blocked[0].0;
        }
        assert!(
            Instant::now() < deadline,
            "actual tenant owner must wait on the real site guard"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    loop {
        let expired:bool=sqlx::query_scalar("SELECT bool_and(clock_timestamp()>=expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
            .bind(tenant.to_string()).bind(original.principal.to_string()).fetch_one(pool).await.unwrap();
        if expired {
            break;
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let result = waiting.await.unwrap().unwrap();
    assert!(
        matches!(result.change, Change::Denied { .. }),
        "current administration expires after BEGIN/before actual site admission: {result:?}"
    );
    let fresh:bool=sqlx::query_scalar("SELECT a.decision='denied' AND a.decided_at=s.decided_at AND a.decided_at>=(SELECT max(expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$4 AND actions @> '[\"tenant_admin\"]'::jsonb) FROM authorization_records a JOIN site_audit s ON s.audit_id=$3 WHERE a.tenant_id=$1 AND a.record_id=$2")
        .bind(tenant.to_string()).bind(result.authorization_record_id.unwrap()).bind(result.site_audit_id.unwrap()).bind(original.principal.to_string()).fetch_one(pool).await.unwrap();
    assert!(fresh);
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM authority_grants WHERE tenant_id=$1 AND grant_id=$2)",
    )
    .bind(tenant.to_string())
    .bind(grant_id(&request))
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(!exists);
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    for (id, expires) in saved {
        sqlx::query("UPDATE authority_grants SET expires_at=$3 WHERE tenant_id=$1 AND grant_id=$2")
            .bind(tenant.to_string())
            .bind(id)
            .bind(expires)
            .execute(&mut *fixture)
            .await
            .unwrap();
    }
    fixture.commit().await.unwrap();
    println!("Handle grant admin/site wait witness: holder={holder_pid} waiter={waiter}; current specific root and own Send remain live, actual administration expires after BEGIN; same post-site-wait audit instant, no new grant");
}
