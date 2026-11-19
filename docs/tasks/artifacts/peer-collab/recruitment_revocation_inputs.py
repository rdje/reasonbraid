"""Unique authored R0722 observer inputs, recovered from its original test diff.

These are original hand-written Rust fixture statements, not measured results
or a stored patch. Shared setup/assertions/tests come from authored R0724 source;
these three original seams were replaced there. Keep them readable as source
inputs so the original experiment survives retiring its generated diff.
"""

INSERT_WAIT = r'''    let observed = lock_wait::observe(&pool, blocker, &request).await;
    let query: String = sqlx::query_scalar("SELECT query FROM pg_stat_activity WHERE pid = $1")
        .bind(observed.backend_pid)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        query.starts_with("INSERT INTO recruitment_responses"),
        "observed post-read INSERT: {query}"
    );

'''

ORDER_AND_FINISH = r'''    // Observe either an actual guard wait on the request backend, or actual
    // writer completion. No sleep duration is used as the ordering verdict.
    let mut writer_waited = false;
    if let Some(writer) = writer.as_ref() {
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            assert!(!request.is_finished(), "request INSERT remains held");
            if writer.is_finished() {
                break;
            }
            let waiter: Option<(i32, String)> = sqlx::query_as(
                "SELECT pid, query FROM pg_stat_activity WHERE datname = current_database() \
                 AND $1 = ANY(pg_blocking_pids(pid))",
            )
            .bind(observed.backend_pid)
            .fetch_optional(&pool)
            .await
            .unwrap();
            if let Some((pid, query)) = waiter {
                assert!(
                    query.contains("tenant_authority_guards"),
                    "writer backend {pid}: {query}"
                );
                writer_waited = true;
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "no observed revocation outcome"
            );
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }
    let status_before: Vec<(String, String)> = sqlx::query_as(
        "SELECT tenant_id, status FROM federation_agreements \
         WHERE (tenant_id = $1 AND remote_tenant_id = $2) \
            OR (tenant_id = $2 AND remote_tenant_id = $1) ORDER BY tenant_id",
    )
    .bind(&local.tenant)
    .bind(&remote.tenant)
    .fetch_all(&pool)
    .await
    .unwrap();
    holder.commit().await.unwrap();
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), request)
        .await
        .expect("join completes after INSERT release")
        .expect("join task consumed");
    let writer_result = if let Some(writer) = writer {
        Some(
            tokio::time::timeout(std::time::Duration::from_secs(10), writer)
                .await
                .expect("revocation completes after join")
                .expect("writer task consumed"),
        )
    } else {
        None
    };
'''

WRITER_ASSERT = r'''        assert!(writer_waited,
            "{order:?}: revocation completed while request backend {} waited at post-read INSERT; committed directions={status_before:?}; actual join rows={rows:?}",
            observed.backend_pid);
'''
