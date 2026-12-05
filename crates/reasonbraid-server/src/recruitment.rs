//! The open-call artifact + the typed recruitment responses (`PHASE-3.4.2`,
//! backlog 29/30): the §10.5 call spec rides the SAME thread invitation
//! machinery (ADR-015's baseline) — the panel snapshot feeds the thread's
//! participant flow, never a parallel system. The response vocabulary is the
//! §10.5 set, typed at the boundary.

use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;

/// The §10.5 response vocabulary (typed, tagged on the wire).
///
/// 🔴 `SIGNOFF-REPAIR.3.4.4`: this type is deserialized straight from an
/// UNTRUSTED HTTP body (`Json<RecruitmentResponse>` on `respond_to_call`, and
/// `serde_json::from_value` on the MCP `join_call` seam), it DECLARED
/// `deny_unknown_fields`, and it did not honour it. `Join` and `Observe` are
/// internally tagged unit variants, and the pinned Serde decoder both discards
/// a unit variant's extra members and accepts the sequence form. Measured on the
/// superseded derive: `{"kind":"join","reason":"I decline"}` was **accepted as a
/// join** — a respondent whose payload says decline is recorded as having joined
/// the panel — and `["join"]` was accepted too. The data-carrying variants were
/// already strict, which is what localises the defect to the unit shape.
///
/// The public variants and the emitted JSON are unchanged; only decoding is.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RecruitmentResponse {
    Join,
    Observe,
    Decline {
        #[serde(default)]
        reason: Option<String>,
    },
    Defer {
        until: UtcTimestamp,
    },
    ConditionalJoin {
        requirements: Value,
    },
    Recommend {
        capability_or_visible_role: String,
    },
    RequestContext {
        fields: Vec<String>,
    },
    Recuse {
        reason_class: String,
    },
}

/// The strict wire shape: empty-struct markers for the two unit variants, decoded
/// object-only. Both halves are required — the markers refuse a discarded extra
/// member, `object_only` refuses the sequence form.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RecruitmentResponseWire {
    Join {},
    Observe {},
    Decline {
        #[serde(default)]
        reason: Option<String>,
    },
    Defer {
        until: UtcTimestamp,
    },
    ConditionalJoin {
        requirements: Value,
    },
    Recommend {
        capability_or_visible_role: String,
    },
    RequestContext {
        fields: Vec<String>,
    },
    Recuse {
        reason_class: String,
    },
}

impl<'de> Deserialize<'de> for RecruitmentResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(
            match reasonbraid_core::object_only::<D, RecruitmentResponseWire>(deserializer)? {
                RecruitmentResponseWire::Join {} => Self::Join,
                RecruitmentResponseWire::Observe {} => Self::Observe,
                RecruitmentResponseWire::Decline { reason } => Self::Decline { reason },
                RecruitmentResponseWire::Defer { until } => Self::Defer { until },
                RecruitmentResponseWire::ConditionalJoin { requirements } => {
                    Self::ConditionalJoin { requirements }
                }
                RecruitmentResponseWire::Recommend {
                    capability_or_visible_role,
                } => Self::Recommend {
                    capability_or_visible_role,
                },
                RecruitmentResponseWire::RequestContext { fields } => {
                    Self::RequestContext { fields }
                }
                RecruitmentResponseWire::Recuse { reason_class } => Self::Recuse { reason_class },
            },
        )
    }
}

impl RecruitmentResponse {
    pub fn kind(&self) -> &'static str {
        match self {
            RecruitmentResponse::Join => "join",
            RecruitmentResponse::Observe => "observe",
            RecruitmentResponse::Decline { .. } => "decline",
            RecruitmentResponse::Defer { .. } => "defer",
            RecruitmentResponse::ConditionalJoin { .. } => "conditional_join",
            RecruitmentResponse::Recommend { .. } => "recommend",
            RecruitmentResponse::RequestContext { .. } => "request_context",
            RecruitmentResponse::Recuse { .. } => "recuse",
        }
    }
}

/// The dev-scale storm controls (`.4.3`): the per-tenant + per-initiator
/// open-call fan-out caps — the §10.7 "per-tenant, initiator … fan-out
/// limits" at the dev profile's scale. The storm-grade circuit breakers
/// are not built; `docs/decisions/2026-09-30_phase3-subtraction-record.md`
/// names their trigger. The autonomous depth and cycle bounds
/// (`threads::MAX_AUTONOMOUS_DEPTH`), the operating hours (`wake`) and the
/// offline backlog (`node_channel::MAX_OFFLINE_BACKLOG`), deferred beside
/// them at `.4.3`, were built since.
pub const MAX_OPEN_CALLS_PER_TENANT: i64 = 8;
pub const MAX_OPEN_CALLS_PER_INITIATOR: i64 = 4;

/// The lock class of the per-tenant open serialization (the first key of the
/// two-key advisory lock; the second is `hashtext(tenant_id)`).
pub const OPEN_CALL_LOCK_CLASS: i32 = 0x5EC5;

/// A separate advisory class for global actor serialization. Its second key
/// hashes the canonical actor handle, independently of the target tenant.
const OPEN_CALL_ACTOR_LOCK_CLASS: i32 = 0x5EC6;

/// Serialize both counted sets for the rest of this transaction: global actor
/// first, then target tenant. One enrollment tenant does not limit the tenants
/// that can issue grants or host this actor's calls (PEER-COLLAB .14.4.2).
/// Every open uses this order and takes one lock of each class; unrelated actors
/// in different tenants need neither key. Hash collisions only over-serialize.
/// HTTP open acquires its complete Shared authority guards before either lock.
/// Commit or rollback releases both; canonical transaction limits bound waits.
pub async fn serialize_opens(
    conn: &mut sqlx::PgConnection,
    tenant_id: &str,
    initiator: &str,
) -> Result<(), sqlx::Error> {
    for (class, key) in [
        (OPEN_CALL_ACTOR_LOCK_CLASS, initiator),
        (OPEN_CALL_LOCK_CLASS, tenant_id),
    ] {
        sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
            .bind(class)
            .bind(key)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// The initiator's current open calls (the fan-out cap's count). On the
/// open's own connection, after `serialize_opens`, or the count is a guess.
pub async fn open_calls_by(
    conn: &mut sqlx::PgConnection,
    tenant_id: Option<&str>,
    initiator: Option<&str>,
) -> Result<i64, sqlx::Error> {
    let mut query = String::from("SELECT count(*) FROM recruitment_calls WHERE status = 'open'");
    if tenant_id.is_some() {
        query.push_str(" AND tenant_id = $1");
    }
    if initiator.is_some() {
        query.push_str(if tenant_id.is_some() {
            " AND initiator = $2"
        } else {
            " AND initiator = $1"
        });
    }
    let mut q = sqlx::query_scalar(&query);
    if let Some(t) = tenant_id {
        q = q.bind(t);
    }
    if let Some(i) = initiator {
        q = q.bind(i);
    }
    q.fetch_one(conn).await
}

/// The call spec as stored (the expression rides as the `.3` typed shape).
#[derive(Debug, Clone, Serialize)]
pub struct CallRow {
    pub call_id: String,
    pub tenant_id: String,
    pub thread_id: String,
    pub initiator: String,
    pub expression: Value,
    pub min_participants: i32,
    pub max_participants: i32,
    pub recommendations_allowed: bool,
    pub advertises_at: UtcTimestamp,
    pub join_deadline: UtcTimestamp,
    pub expires_at: UtcTimestamp,
    pub status: String,
}

/// The `open_call` inputs: the call's identity, its spec expression, and its
/// participation/deadline policy — one typed argument instead of ten.
pub struct OpenCallParams<'a> {
    pub tenant_id: &'a str,
    pub thread_id: &'a str,
    pub initiator: &'a str,
    pub expression: &'a Value,
    pub min_participants: i32,
    pub max_participants: i32,
    pub recommendations_allowed: bool,
    pub join_deadline: UtcTimestamp,
    pub expires_at: UtcTimestamp,
}

/// Open a call: the spec's expression is stored verbatim (the server resolves
/// it at every response). On the open's transaction, beside its offers.
pub async fn open_call(
    conn: &mut sqlx::PgConnection,
    params: OpenCallParams<'_>,
) -> Result<String, sqlx::Error> {
    let advertises_at = UtcTimestamp::now();
    sqlx::query(
        "INSERT INTO recruitment_calls \
         (call_id, tenant_id, thread_id, initiator, expression, min_participants, \
          max_participants, recommendations_allowed, advertises_at, join_deadline, expires_at, status) \
         VALUES ('cal_' || gen_random_uuid()::text, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'open') \
         RETURNING call_id",
    )
    .bind(params.tenant_id)
    .bind(params.thread_id)
    .bind(params.initiator)
    .bind(params.expression)
    .bind(params.min_participants)
    .bind(params.max_participants)
    .bind(params.recommendations_allowed)
    .bind(crate::db::encode_utc_timestamp(advertises_at)?)
    .bind(crate::db::encode_utc_timestamp(params.join_deadline)?)
    .bind(crate::db::encode_utc_timestamp(params.expires_at)?)
    .fetch_one(conn)
    .await
    .map(|row: sqlx::postgres::PgRow| row.get::<String, _>(0))
}

/// Own accepted/live direction IDs only. No counterpart or profile policy is
/// evaluated here; even an empty potential partner needs a retained guard.
pub(crate) async fn potential_directory_partners(
    conn: &mut sqlx::PgConnection,
    tenant_id: &str,
    federated: bool,
    at: UtcTimestamp,
) -> Result<Vec<String>, sqlx::Error> {
    if !federated {
        return Ok(Vec::new());
    }
    sqlx::query_scalar(
        "SELECT remote_tenant_id FROM federation_agreements \
         WHERE tenant_id = $1 AND status = 'accepted' AND directory_visibility \
           AND (expires_at IS NULL OR expires_at > $2) ORDER BY remote_tenant_id",
    )
    .bind(tenant_id)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .fetch_all(conn)
    .await
}

/// The caller has validated these namespaces against its complete guard set.
/// Materialization separates namespace restriction from profile/directory policy:
/// SQL Boolean predicate order would not establish that evaluation boundary.
/// One producer writes offers with the call. The private HTTP core owns the
/// checked acquisition; this helper has no standalone admission/pool wrapper.
/// Bilateral directory visibility remains independent of recruitment consent,
/// and an advertisement supplies no automatic seat.
pub(crate) async fn offer_to_scoped_subscribers(
    conn: &mut sqlx::PgConnection,
    call_id: &str,
    tenant_id: &str,
    interests: &[String],
    scopes: &[String],
    at: UtcTimestamp,
) -> Result<usize, sqlx::Error> {
    let offered: Vec<String> = sqlx::query_scalar(
        "WITH subscribers AS MATERIALIZED ( \
           SELECT r.role_id, r.tenant_id, v.profile \
           FROM agent_roles r JOIN agent_profiles p ON p.role_id = r.role_id \
           JOIN profile_versions v ON v.role_id = p.role_id AND v.version = p.current_version \
           WHERE r.tenant_id = ANY($4)), \
         directions AS MATERIALIZED ( \
           SELECT tenant_id, remote_tenant_id, status, directory_visibility, expires_at \
           FROM federation_agreements \
           WHERE (tenant_id = $2 AND remote_tenant_id = ANY($4)) \
              OR (tenant_id = ANY($4) AND remote_tenant_id = $2)), \
         retirements AS MATERIALIZED ( \
           SELECT role_id, tenant_id FROM role_retirements WHERE tenant_id = ANY($4)) \
         INSERT INTO recruitment_offers (offer_id, call_id, role_id) \
         SELECT 'ofr_' || gen_random_uuid()::text, $1, s.role_id \
         FROM subscribers s \
         WHERE s.profile->'interests' ?| $3 \
           AND NOT EXISTS (SELECT 1 FROM retirements x \
                           WHERE x.role_id = s.role_id AND x.tenant_id = s.tenant_id) \
           AND (s.tenant_id = $2 OR EXISTS ( \
             SELECT 1 FROM directions ours JOIN directions theirs \
               ON theirs.tenant_id = ours.remote_tenant_id \
              AND theirs.remote_tenant_id = ours.tenant_id \
             WHERE ours.tenant_id = $2 AND ours.remote_tenant_id = s.tenant_id \
               AND ours.status = 'accepted' AND theirs.status = 'accepted' \
               AND ours.directory_visibility AND theirs.directory_visibility \
               AND (ours.expires_at IS NULL OR ours.expires_at > $5) \
               AND (theirs.expires_at IS NULL OR theirs.expires_at > $5))) \
         RETURNING role_id",
    )
    .bind(call_id)
    .bind(tenant_id)
    .bind(interests)
    .bind(scopes)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .fetch_all(conn)
    .await?;
    Ok(offered.len())
}

/// Record one typed response. One row per respondent: a second response
/// REPLACES the first (a respondent's current answer is what the close reads),
/// and the row's time moves with it, so the inspection never pairs the new
/// answer with the old time (`SIGNOFF-REPAIR.11.42`; this comment used to call
/// the replacement a conflict, which the SQL never raised). On the respond's
/// transaction, which holds the call row shared (`SIGNOFF-REPAIR.5.2.4`).
pub async fn record_response(
    conn: &mut sqlx::PgConnection,
    call_id: &str,
    respondent: &str,
    response: &RecruitmentResponse,
) -> Result<(), sqlx::Error> {
    let payload = match response {
        RecruitmentResponse::Decline { reason } => {
            serde_json::json!({ "reason": reason })
        }
        RecruitmentResponse::Defer { until } => {
            serde_json::json!({ "until": until.to_rfc3339() })
        }
        RecruitmentResponse::ConditionalJoin { requirements } => {
            serde_json::json!({ "requirements": requirements })
        }
        RecruitmentResponse::Recommend {
            capability_or_visible_role,
        } => {
            serde_json::json!({ "target": capability_or_visible_role })
        }
        RecruitmentResponse::RequestContext { fields } => {
            serde_json::json!({ "fields": fields })
        }
        RecruitmentResponse::Recuse { reason_class } => {
            serde_json::json!({ "reason_class": reason_class })
        }
        _ => serde_json::json!({}),
    };
    sqlx::query(
        "INSERT INTO recruitment_responses (response_id, call_id, respondent, response_kind, payload) \
         VALUES ('rsp_' || gen_random_uuid()::text, $1, $2, $3, $4) \
         ON CONFLICT (call_id, respondent) \
         DO UPDATE SET response_kind = $3, payload = $4, created_at = now()",
    )
    .bind(call_id)
    .bind(respondent)
    .bind(response.kind())
    .bind(payload)
    .execute(conn)
    .await?;
    Ok(())
}

/// A federated subscriber's JOIN REQUEST (`SIGNOFF-REPAIR.5.3.5.2`): stored in
/// the same table as the responses, under a kind the wire never carries —
/// `join_request` — so the close, which counts `join`, never seats it, and the
/// inspection, which lists every response, shows it to the initiator and the
/// administrator with the card the role exported for them. One per respondent,
/// the second overwriting the first, as every response does.
pub async fn record_join_request(
    conn: &mut sqlx::PgConnection,
    call_id: &str,
    respondent: &str,
    payload: &Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO recruitment_responses (response_id, call_id, respondent, response_kind, payload) \
         VALUES ('rsp_' || gen_random_uuid()::text, $1, $2, 'join_request', $3) \
         ON CONFLICT (call_id, respondent) \
         DO UPDATE SET response_kind = 'join_request', payload = $3, created_at = now()",
    )
    .bind(call_id)
    .bind(respondent)
    .bind(payload)
    .execute(conn)
    .await?;
    Ok(())
}

/// The current responses in creation order, with respondent ID as a tie break.
/// Call inspection reads them on the retained transaction after locking the call.
pub async fn responses<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    call_id: &str,
) -> Result<Vec<(String, String, Value, UtcTimestamp)>, sqlx::Error> {
    let rows = sqlx::query_as(
        "SELECT respondent, response_kind, payload, created_at \
         FROM recruitment_responses WHERE call_id = $1 ORDER BY created_at, respondent",
    )
    .bind(call_id)
    .fetch_all(executor)
    .await?;
    rows.into_iter()
        .map(|(respondent, kind, payload, at)| {
            Ok((
                respondent,
                kind,
                payload,
                crate::db::decode_utc_timestamp(at, "created_at")?,
            ))
        })
        .collect()
}

/// The durable `recruitment_calls` row shape (the query's tuple type).
type CallTuple = (
    String,
    String,
    String,
    String,
    Value,
    i32,
    i32,
    bool,
    time::OffsetDateTime,
    time::OffsetDateTime,
    time::OffsetDateTime,
    String,
);

const CALL_COLUMNS: &str = "call_id, tenant_id, thread_id, initiator, expression, \
    min_participants, max_participants, recommendations_allowed, advertises_at, \
    join_deadline, expires_at, status";

/// The lock a call TRANSITION takes on the call row (`SIGNOFF-REPAIR.5.2.4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallLock {
    /// A response or inspection: shared, so readers and responses can run
    /// together, while a close makes them wait and then read the row the
    /// close committed — a join never lands on a call whose close has begun.
    Shared,
    /// A close: exclusive, so a second close waits, reads `closed`, and
    /// refuses; and no response lands between the close's reads and its
    /// writes.
    Exclusive,
}

/// Lock only the call in the predeclared tenant. A changed route must not let a
/// guarded transition lock or decode another tenant's expression before its
/// binding has been checked.
pub(crate) async fn call_locked_in_tenant(
    conn: &mut sqlx::PgConnection,
    call_id: &str,
    tenant: &str,
    lock: CallLock,
) -> Result<Option<CallRow>, sqlx::Error> {
    let clause = match lock {
        CallLock::Shared => "FOR SHARE",
        CallLock::Exclusive => "FOR UPDATE",
    };
    let row: Option<CallTuple> = sqlx::query_as(&format!(
        "SELECT {CALL_COLUMNS} FROM recruitment_calls \
         WHERE call_id = $1 AND tenant_id = $2 {clause}"
    ))
    .bind(call_id)
    .bind(tenant)
    .fetch_optional(conn)
    .await?;
    row.map(call_from_tuple).transpose()
}

fn call_from_tuple(row: CallTuple) -> Result<CallRow, sqlx::Error> {
    let (
        call_id,
        tenant_id,
        thread_id,
        initiator,
        expression,
        min_participants,
        max_participants,
        recommendations_allowed,
        advertises_at,
        join_deadline,
        expires_at,
        status,
    ) = row;
    Ok(CallRow {
        call_id,
        tenant_id,
        thread_id,
        initiator,
        expression,
        min_participants,
        max_participants,
        recommendations_allowed,
        advertises_at: crate::db::decode_utc_timestamp(advertises_at, "advertises_at")?,
        join_deadline: crate::db::decode_utc_timestamp(join_deadline, "join_deadline")?,
        expires_at: crate::db::decode_utc_timestamp(expires_at, "expires_at")?,
        status,
    })
}

#[cfg(test)]
#[test]
fn stored_call_window_preserves_postgresql_microseconds() {
    use time::macros::datetime;

    let call = call_from_tuple((
        "call".into(),
        "tenant".into(),
        "thread".into(),
        "initiator".into(),
        Value::Null,
        1,
        2,
        false,
        datetime!(2026-01-03 02:03:04.123456 UTC),
        datetime!(2026-01-03 03:04:05.234567 UTC),
        datetime!(2026-01-03 04:05:06.345678 UTC),
        "open".into(),
    ))
    .unwrap();
    let wire = serde_json::to_value(call).unwrap();
    assert_eq!(wire["advertises_at"], "2026-01-03T02:03:04.123456Z");
    assert_eq!(wire["join_deadline"], "2026-01-03T03:04:05.234567Z");
    assert_eq!(wire["expires_at"], "2026-01-03T04:05:06.345678Z");
}

/// Snapshot the panel at the close: the JOINERS (ranked by the default
/// preferences, capped at the max) + the per-panelist selection explanation
/// (the stage-1 reasons + the stage-2 features — the visibility-safe strings).
/// The panel INSERT and the status UPDATE are on the close's transaction,
/// which holds the call row exclusively (`SIGNOFF-REPAIR.5.2.4`): the panel
/// and the status commit together, or neither does.
pub async fn snapshot_panel(
    conn: &mut sqlx::PgConnection,
    call_id: &str,
    ranked: &[crate::matching::RankedCandidate],
    dependence_indicators: &[crate::dependence::DependenceIndicator],
) -> Result<(), sqlx::Error> {
    let panel: Vec<Value> = ranked
        .iter()
        .map(|r| serde_json::json!(r.role_id))
        .collect();
    // The selection explanation: the per-panelist reasons + features AND the
    // panel's dependence indicators (`.6.2`) — the diversity facts beside the
    // ranking facts.
    let explanation = serde_json::json!({
        "per_panelist": ranked
            .iter()
            .map(|r| {
                serde_json::json!({
                    "role_id": r.role_id,
                    "stage1_reasons": r.stage1_reasons,
                    "features": r.features,
                    "total": r.total,
                })
            })
            .collect::<Vec<_>>(),
        "dependence_indicators": dependence_indicators,
    });
    sqlx::query("INSERT INTO recruitment_panels (call_id, panel, explanation) VALUES ($1, $2, $3)")
        .bind(call_id)
        .bind(serde_json::json!(panel))
        .bind(explanation)
        .execute(&mut *conn)
        .await?;
    sqlx::query("UPDATE recruitment_calls SET status = 'closed' WHERE call_id = $1")
        .bind(call_id)
        .execute(conn)
        .await?;
    Ok(())
}

#[cfg(test)]
mod response_codec {
    use super::RecruitmentResponse;
    use serde_json::json;

    /// `SIGNOFF-REPAIR.3.4.4` — this type is decoded from an UNTRUSTED HTTP body,
    /// so the two Serde leniencies are reachable by any client. Measured on the
    /// superseded derive, all four of the invalid forms below were ACCEPTED;
    /// `{"kind":"join","reason":"I decline"}` in particular was recorded as a
    /// join, which is the wrong answer to a recruitment call rather than a
    /// formatting nit.
    #[test]
    fn the_unit_responses_refuse_discarded_members_and_sequence_alternatives() {
        let mut failures = Vec::new();
        for invalid in [
            json!({"kind":"join","reason":"I decline"}),
            json!({"kind":"join","extra":true}),
            json!(["join"]),
            json!({"kind":"observe","until":"2026-01-01T00:00:00Z"}),
            json!({"kind":"observe","extra":true}),
            json!(["observe"]),
        ] {
            if let Ok(decoded) = serde_json::from_value::<RecruitmentResponse>(invalid.clone()) {
                failures.push(format!("accepted {invalid} as {}", decoded.kind()));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// The repair must not narrow the vocabulary: every §10.5 response still
    /// decodes from its canonical object, and still serializes back to it.
    #[test]
    fn every_canonical_response_still_round_trips() {
        for wire in [
            json!({"kind":"join"}),
            json!({"kind":"observe"}),
            json!({"kind":"decline","reason":"out of scope"}),
            json!({"kind":"defer","until":"2026-01-01T00:00:00Z"}),
            json!({"kind":"conditional_join","requirements":{"budget":"confirmed"}}),
            json!({"kind":"recommend","capability_or_visible_role":"rol_reviewer"}),
            json!({"kind":"request_context","fields":["objective"]}),
            json!({"kind":"recuse","reason_class":"conflict_of_interest"}),
        ] {
            let decoded: RecruitmentResponse = serde_json::from_value(wire.clone())
                .unwrap_or_else(|e| panic!("canonical {wire} must decode: {e}"));
            assert_eq!(serde_json::to_value(decoded).unwrap(), wire);
        }
        // `reason` is optional on decline, and its absence is still accepted.
        let decoded: RecruitmentResponse =
            serde_json::from_value(json!({"kind":"decline"})).expect("decline without a reason");
        assert_eq!(decoded, RecruitmentResponse::Decline { reason: None });

        let defer: RecruitmentResponse = serde_json::from_value(json!({
            "kind": "defer",
            "until": "2026-01-03T02:03:04.123456789-05:30",
        }))
        .expect("defer with an offset and nanoseconds");
        assert_eq!(
            serde_json::to_value(defer).unwrap(),
            json!({"kind": "defer", "until": "2026-01-03T07:33:04.123456789Z"})
        );
    }
}
