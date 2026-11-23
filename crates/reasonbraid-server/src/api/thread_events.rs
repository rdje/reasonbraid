//! Tenant/reader-bound timeline DATA; callers retain inspection authorization.
//! Legacy suffix semantics are preserved. This is not a bounded agent-context
//! acquisition or permission to disclose participant text to a provider.
use chrono::{DateTime, Utc};
use reasonbraid_core::{TenantId, ThreadId};
use serde_json::{json, Value};
use sqlx::PgPool;

use super::{thread_exists, ControlApiError, ServedEvent, ThreadEventsPage};

/// Read the existing timeline view for the actual already-authorized reader.
/// The tenant-bound existence check, cursor and blind commitment rules match the
/// HTTP surface. A later context consumer must add its acquisition bounds here
/// rather than fetch this complete suffix and clip it after disclosure.
pub(super) async fn read_visible_events(
    pool: &PgPool,
    tenant_id: TenantId,
    thread_id: ThreadId,
    reader: &str,
    after: i64,
) -> Result<ThreadEventsPage, ControlApiError> {
    // `SIGNOFF-REPAIR.17`: the item read's answer for a thread the
    // caller cannot see, before a row-less select could say `[]`.
    if !thread_exists(pool, tenant_id, thread_id).await? {
        return Err(ControlApiError::scope_hidden());
    }
    let tenant = tenant_id.to_string();
    let thread = thread_id.to_string();
    let claim = tenant.clone();
    type Row = (String, String, i64, DateTime<Utc>, Value);
    let rows: Vec<Row> = crate::rls::with_tenant_claim(pool, &claim, |tx| {
        Box::pin(async move {
            sqlx::query_as(
                "SELECT event_id, event_type, aggregate_version, committed_at, body \
         FROM event_log \
         WHERE tenant_id = $1 AND aggregate_id = $2 AND aggregate_version > $3 \
         ORDER BY aggregate_version",
            )
            .bind(tenant)
            .bind(thread)
            .bind(after)
            .fetch_all(&mut *tx)
            .await
        })
    })
    .await?;
    let mut events: Vec<ServedEvent> = rows
        .into_iter()
        .map(
            |(event_id, event_type, aggregate_version, committed_at, body)| ServedEvent {
                event_id,
                event_type,
                aggregate_version,
                committed_at,
                body,
            },
        )
        .collect();
    // `.2.3` (ADR-029): the blind read-surface rule — a blind
    // contribution reads as digest + marker for any reader who is NOT
    // its author, until the commitment point (a LATER round advance
    // carrying `blind_committed`, or the close/cancel). A read rule,
    // never a store rewrite: the ledger keeps the full body.
    for i in 0..events.len() {
        let event = &events[i];
        let is_blind = event.event_type == "thread.contribution_submitted"
            && event.body["blind"].as_bool() == Some(true);
        if !is_blind {
            continue;
        }
        let author = event.body["author"].as_str();
        if author == Some(reader) {
            continue;
        }
        let committed = events[i + 1..].iter().any(|later| {
            later.event_type == "thread.closed"
                || later.event_type == "thread.cancelled"
                || (later.event_type == "thread.round_advanced"
                    && later.body["blind_committed"].as_bool() == Some(true))
        });
        if committed {
            continue;
        }
        let content = event.body["content"].as_str().unwrap_or_default();
        let redacted = json!({
            "blind": true,
            "blind_until": "round_advance",
            "content_digest": crate::fetcher::digest_sha256_hex(content.as_bytes()),
            "author": author,
            "round": event.body["round"].clone(),
        });
        events[i].body = redacted;
    }
    let next_cursor = events.last().map(|event| event.aggregate_version);
    let page = ThreadEventsPage {
        thread_id: thread_id.to_string(),
        tenant_id: tenant_id.to_string(),
        events,
        next_cursor,
    };
    Ok(page)
}
