//! Known failure is an accounting receipt, not a thread contribution or a
//! zero-charge adjudication. Only the fenced node's own physical inbox command
//! selects the hold, under its tenant's retained guard.

use super::*;

pub(super) async fn apply_in_tx(
    tx: &mut sqlx::PgConnection,
    node_id: &str,
    failure: &reasonbraid_core::WorkFailure,
    tenant_id: TenantId,
) -> Result<(), ControlApiError> {
    let Some(command) = node_channel::load_command_for_tenant_in_tx(
        &mut *tx,
        node_id,
        &failure.command_id,
        &tenant_id.to_string(),
    )
    .await?
    else {
        return Ok(()); // unknown/foreign command: channel receipt only
    };
    if !matches!(
        command.payload.get("kind").and_then(Value::as_str),
        Some(threads::WORK_CONTRIBUTE | threads::WORK_REVISE)
    ) {
        return Ok(());
    }
    let role = command
        .payload
        .get("agent_role")
        .and_then(Value::as_str)
        .unwrap_or(node_id);
    let Ok(role) = role.parse::<AgentRoleId>() else {
        return Ok(());
    };
    let body = serde_json::to_value(failure).map_err(|_| ControlApiError::internal())?;
    let hash = request_hash("work.failed", &GrantSubject::Role(role), &body, None, None);
    let key = node_result_fold_key(node_id, &failure.command_id);
    if !command.work_binding_immutable {
        // Old in-place retries could replace the hold while a node was offline.
        // A finalized receipt may replay its original hash/result, but a new
        // failure must not settle whichever reservation the latest JSON names.
        crate::rls::set_tenant_claim(&mut *tx, &tenant_id.to_string()).await?;
        let finalized: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM idempotency \
             WHERE tenant_id = $1 AND idempotency_key = $2 \
               AND response_result <> 'null'::jsonb)",
        )
        .bind(tenant_id.to_string())
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
        if !finalized {
            return Err(ControlApiError::invalid_transition(
                "the historical work reservation binding is unproved; \
                 retain its allowance pending historical reconciliation",
            ));
        }
    }
    match tx::claim_idempotency_in_tx(&mut *tx, &tenant_id.to_string(), &key, &hash).await? {
        ClaimOutcome::Replay { .. } => return Ok(()),
        ClaimOutcome::Fresh => {}
    }

    let usage: Option<reasonbraid_core::WorkUsage> = failure.usage.clone().map(Into::into);
    settle_work_item_reservation(&mut *tx, &command.payload, usage.as_ref()).await?;
    sqlx::query(
        "UPDATE node_inbox SET \
           quarantine_reason = CASE WHEN quarantined_at IS NULL THEN $4 ELSE quarantine_reason END, \
           quarantined_at = COALESCE(quarantined_at, clock_timestamp()) \
         WHERE node_id = $1 AND command_id = $2 AND tenant_id = $3",
    )
    .bind(node_id)
    .bind(&failure.command_id)
    .bind(tenant_id.to_string())
    .bind(format!("dead-lettered: failed_known: {}", failure.reason))
    .execute(&mut *tx)
    .await?;
    // A failed physical attempt must not take the family's logical-answer
    // slot: another already-authorized attempt may still produce its answer.
    crate::agg::store_result_in_tx(
        &mut *tx,
        &tenant_id.to_string(),
        &key,
        &json!({"ok":true, "kind":"work_failed", "attempt_id":failure.attempt_id}),
    )
    .await
    .map_err(|error| {
        eprintln!("control api: storing the known failure receipt failed: {error}");
        ControlApiError::internal()
    })?;
    crate::telemetry::metrics().incr("failed_attempts_recorded");
    Ok(())
}
