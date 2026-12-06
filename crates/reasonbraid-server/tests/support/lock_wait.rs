//! Actual PostgreSQL wait/clock observations for recruitment-expiry controls.
//! Build HTTP clients and servers before holding the fixture lock.

use sqlx::PgPool;
use time::OffsetDateTime;

#[derive(Clone, Copy, Debug)]
pub enum ExpireDirection {
    Local,
    Remote,
}

#[derive(Debug, sqlx::FromRow)]
pub struct BlockedTransaction {
    pub backend_pid: i32,
    pub began_at: OffsetDateTime,
}

/// Confirm the public positive proposals stored finite expiries: otherwise a
/// passing request would exercise only the helper's NULL-expiry alternative.
pub async fn assert_finite_pair(pool: &PgPool, local: &str, remote: &str) {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM federation_agreements \
         WHERE ((tenant_id = $1 AND remote_tenant_id = $2) \
             OR (tenant_id = $2 AND remote_tenant_id = $1)) \
           AND expires_at IS NOT NULL",
    )
    .bind(local)
    .bind(remote)
    .fetch_one(pool)
    .await
    .expect("observe finite positive fixture expiries");
    assert_eq!(count, 2, "both positive directions have finite expiry");
}

/// Witness the request waiting on this fixture's actual backend, rather than
/// inferring a database wait from an unfinished HTTP task or elapsed sleep.
pub async fn observe<T>(
    pool: &PgPool,
    blocker: i32,
    request: &tokio::task::JoinHandle<T>,
) -> BlockedTransaction {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        assert!(
            !request.is_finished(),
            "the request completed before its database wait was witnessed"
        );
        if let Some(waiter) = sqlx::query_as::<_, BlockedTransaction>(
            "SELECT a.pid AS backend_pid, a.xact_start AS began_at \
             FROM pg_stat_activity a WHERE a.datname = current_database() \
               AND a.xact_start IS NOT NULL AND $1 = ANY(pg_blocking_pids(a.pid))",
        )
        .bind(blocker)
        .fetch_optional(pool)
        .await
        .expect("observe the owned PostgreSQL blocker")
        {
            return waiter;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "no request backend waited on the owned fixture backend {blocker}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

/// Establish that the database's clock passed the expiry while the request
/// remained blocked. The bounded poll is an observer, not an expiry oracle.
pub async fn past_expiry(pool: &PgPool, expires_at: OffsetDateTime) -> OffsetDateTime {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        let now: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(pool)
            .await
            .expect("observe the database clock");
        if now > expires_at {
            return now;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the database did not pass fixture expiry {expires_at}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}
