//! Tenant/reader-bound timeline DATA; callers retain inspection authorization.
//! Legacy suffix and bounded whole-history acquisition share one blind view.
use reasonbraid_core::{TenantId, ThreadId};
use serde_json::{json, Value};
use sqlx::PgPool;

use super::{thread_exists, ControlApiError, ServedEvent, ThreadEventsPage};

/// Read the existing timeline view for the actual already-authorized reader.
/// The tenant-bound existence check, cursor and blind commitment rules match the
/// HTTP surface. This suffix is unbounded; context callers must instead use
/// `read_bounded_events`, which applies acquisition limits in SQL.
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
    type Row = (String, String, i64, time::OffsetDateTime, Value);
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
            |(event_id, event_type, aggregate_version, committed_at, body)| {
                Ok(ServedEvent {
                    event_id,
                    event_type,
                    aggregate_version,
                    committed_at: crate::db::decode_utc_timestamp(committed_at, "committed_at")?,
                    body,
                })
            },
        )
        .collect::<Result<_, sqlx::Error>>()?;
    apply_blind_view(&mut events, reader);
    Ok(page(tenant_id, thread_id, events))
}

fn page(tenant_id: TenantId, thread_id: ThreadId, events: Vec<ServedEvent>) -> ThreadEventsPage {
    let next_cursor = events.last().map(|event| event.aggregate_version);
    ThreadEventsPage {
        thread_id: thread_id.to_string(),
        tenant_id: tenant_id.to_string(),
        events,
        next_cursor,
    }
}

fn apply_blind_view(events: &mut [ServedEvent], reader: &str) {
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
}

pub(crate) enum BoundedEvents {
    Hidden,
    TooLarge,
    Page(ThreadEventsPage),
}

/// Caller owns the retained authority transaction and actual inspection grant.
/// Acquire a COMPLETE history or refuse it. SQL suppresses all event data before
/// transfer if the first 65 rows exceed either limit. No fetch-all-then-truncate.
pub(crate) async fn read_bounded_events(
    connection: &mut sqlx::PgConnection,
    tenant_id: TenantId,
    thread_id: ThreadId,
    reader: &str,
) -> Result<BoundedEvents, sqlx::Error> {
    let tenant = tenant_id.to_string();
    crate::rls::set_tenant_claim(&mut *connection, &tenant).await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM aggregate_state
         WHERE tenant_id=$1 AND aggregate_id=$2 AND aggregate_type='thread')",
    )
    .bind(&tenant)
    .bind(thread_id.to_string())
    .fetch_one(&mut *connection)
    .await?;
    if !exists {
        return Ok(BoundedEvents::Hidden);
    }
    let rows: Vec<(i64, i64, Option<Value>)> = sqlx::query_as(
        "WITH candidates AS MATERIALIZED (
           SELECT event_id,event_type,aggregate_version,committed_at,body,
             octet_length(event_id)::bigint + octet_length(event_type)
               + octet_length(body::text) + 64 AS bytes
           FROM event_log WHERE tenant_id=$1 AND aggregate_id=$2
           ORDER BY aggregate_version LIMIT 65
         ), measured AS (
           SELECT *,count(*) OVER() AS n,sum(bytes) OVER()::bigint AS total
           FROM candidates
         )
         SELECT n,total,CASE WHEN n<=64 AND total<=16384 THEN
           jsonb_build_object('event_id',event_id,'event_type',event_type,
             'aggregate_version',aggregate_version,'committed_at',committed_at,'body',body)
           ELSE NULL END FROM measured ORDER BY aggregate_version",
    )
    .bind(&tenant)
    .bind(thread_id.to_string())
    .fetch_all(&mut *connection)
    .await?;
    let mut events = Vec::with_capacity(rows.len());
    for (count, bytes, event) in rows {
        if count > 64 || bytes > 16384 {
            return Ok(BoundedEvents::TooLarge);
        }
        events.push(
            serde_json::from_value(
                event
                    .ok_or_else(|| sqlx::Error::Protocol("missing bounded context event".into()))?,
            )
            .map_err(|_| sqlx::Error::Protocol("invalid bounded context event".into()))?,
        );
    }
    apply_blind_view(&mut events, reader);
    Ok(BoundedEvents::Page(page(tenant_id, thread_id, events)))
}
