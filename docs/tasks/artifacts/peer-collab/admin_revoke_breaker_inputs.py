"""Original authored R0744 queue observer, replaced by explicit-backend holders.

This is unique hand-written Rust test source, not a result or encoded patch.
Shared setup, requests and assertions derive from authored R0745/R0746 fixtures.
"""

QUEUED_HOLDER = r'''            let holder = hold(&pool, a.tenant.parse().unwrap(), GuardMode::Shared).await;
            // The existing holder does not expose its backend. Its transaction
            // is the only Shared holder in this freshly purged fixture.
            let holder_pid: i32 = sqlx::query_scalar("SELECT a.pid FROM pg_stat_activity a JOIN pg_locks l ON l.pid=a.pid JOIN pg_class c ON c.oid=l.relation WHERE a.datname=current_database() AND a.state='idle in transaction' AND c.relname='tenant_authority_guards' AND l.mode='RowShareLock'")
                .fetch_one(&pool).await.unwrap();
'''
