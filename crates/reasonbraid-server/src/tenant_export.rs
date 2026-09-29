//! The tenant export's row selection (`PHASE-8.5.4.3.1`,
//! `docs/decisions/2026-09-29_the-tenant-export-bundle-and-its-import-ladder.md`).
//!
//! ⭐ WHAT IS CARRIED IS DECIDED ELSEWHERE, table by table:
//! `.doctrine/tenant_data_verdicts.tsv`, which `TENANT-DATA` keeps complete for
//! every migrated table. This module holds the other half, HOW each carried
//! table's rows for one tenant are found, and a test holds the two lists equal,
//! so a table cannot be carried in the ledger and forgotten here, or the reverse.
//!
//! A table is selected by its tenant column; by the foreign-key chain the census
//! prints for a table with none (a role's profile through the role); or, for
//! content several tenants share, by what the tenant's rows reach (the snapshots
//! it cites or assesses, their derivations and raw bytes, the references they
//! point at, the policy versions its proposals name). Rows of another tenant that
//! mention this one (its side of a federation agreement) are that tenant's, and
//! stay.

use std::collections::BTreeMap;

use serde_json::Value;
use sqlx::PgPool;

/// Every carried table and the predicate selecting one tenant's rows (`$1`).
pub const CARRIED: &[(&str, &str)] = &[
    ("administrative_effects", "tenant_id = $1"),
    (
        "agent_profiles",
        "role_id IN (SELECT role_id FROM agent_roles WHERE tenant_id = $1)",
    ),
    ("agent_roles", "tenant_id = $1"),
    ("aggregate_state", "tenant_id = $1"),
    ("authority_grants", "tenant_id = $1"),
    ("authorization_records", "tenant_id = $1"),
    ("budget_ceilings", "tenant_id = $1"),
    ("budget_reservations", "tenant_id = $1"),
    ("card_imports", "tenant_id = $1"),
    ("claim_assessments", "authored_by_tenant = $1"),
    ("cross_domain_receipts", "tenant_id = $1"),
    ("derivations", shared::DERIVATIONS),
    ("enrollment_boundaries", "tenant_id = $1"),
    ("enrollments", "tenant_id = $1"),
    ("event_log", "tenant_id = $1"),
    ("evidence_citations", "tenant_id = $1"),
    ("evidence_snapshots", shared::SNAPSHOTS),
    ("federation_agreements", "tenant_id = $1"),
    ("governance_charters", "tenant_id = $1"),
    ("human_principals", "tenant_id = $1"),
    ("incarnations", "tenant_id = $1"),
    ("policy_approvals", "tenant_id = $1"),
    ("policy_corrections", "tenant_id = $1"),
    ("policy_decisions", "tenant_id = $1"),
    ("policy_drift", "tenant_id = $1"),
    ("policy_outcomes", "tenant_id = $1"),
    ("policy_projections", "tenant_id = $1"),
    ("policy_proposals", "tenant_id = $1"),
    ("policy_publications", "tenant_id = $1"),
    ("policy_reviews", "tenant_id = $1"),
    (
        "policy_versions",
        "(policy_id, version) IN (SELECT policy_id, policy_version FROM policy_proposals \
         WHERE tenant_id = $1)",
    ),
    (
        "profile_versions",
        "role_id IN (SELECT role_id FROM agent_roles WHERE tenant_id = $1)",
    ),
    (
        "quota_events",
        "quota_id IN (SELECT quota_id FROM usage_quotas WHERE tenant_id = $1)",
    ),
    ("recruitment_calls", "tenant_id = $1"),
    (
        "recruitment_offers",
        "call_id IN (SELECT call_id FROM recruitment_calls WHERE tenant_id = $1)",
    ),
    (
        "recruitment_panels",
        "call_id IN (SELECT call_id FROM recruitment_calls WHERE tenant_id = $1)",
    ),
    (
        "recruitment_responses",
        "call_id IN (SELECT call_id FROM recruitment_calls WHERE tenant_id = $1)",
    ),
    ("reference_registrations", "tenant_id = $1"),
    ("resolution_refusals", "tenant_id = $1"),
    ("resource_references", shared::REFERENCES),
    ("routing_recommendations", "tenant_id = $1"),
    ("routing_resolutions", "tenant_id = $1"),
    ("runs", "tenant_id = $1"),
    ("snapshot_objects", shared::OBJECTS),
    ("spend_breakers", "tenant_id = $1"),
    ("storm_refusals", "tenant_id = $1"),
    ("tenants", "tenant_id = $1"),
    ("usage_quotas", "tenant_id = $1"),
];

/// The shared content one tenant's rows reach, starting from the snapshots it
/// cites or assesses: its evidence, stored once on this site.
mod shared {
    pub const SNAPSHOTS: &str = "snapshot_id IN (SELECT snapshot_id FROM evidence_citations \
         WHERE tenant_id = $1 UNION SELECT snapshot_id FROM claim_assessments \
         WHERE authored_by_tenant = $1)";
    pub const DERIVATIONS: &str = "parent_snapshot_id IN (SELECT snapshot_id FROM \
         evidence_citations WHERE tenant_id = $1 UNION SELECT snapshot_id FROM \
         claim_assessments WHERE authored_by_tenant = $1)";
    pub const OBJECTS: &str = "digest IN (SELECT raw_digest FROM evidence_snapshots WHERE \
         snapshot_id IN (SELECT snapshot_id FROM evidence_citations WHERE tenant_id = $1 \
         UNION SELECT snapshot_id FROM claim_assessments WHERE authored_by_tenant = $1))";
    pub const REFERENCES: &str = "resource_id IN (SELECT reference_id FROM evidence_snapshots \
         WHERE snapshot_id IN (SELECT snapshot_id FROM evidence_citations WHERE tenant_id = $1 \
         UNION SELECT snapshot_id FROM claim_assessments WHERE authored_by_tenant = $1) \
         UNION SELECT resource_id FROM reference_registrations WHERE tenant_id = $1 \
         UNION SELECT resource_id FROM resolution_refusals WHERE tenant_id = $1)";
}

/// One tenant's carried rows, per table, each table's rows in canonical order.
///
/// Every table is read in ONE read-only, repeatable-read transaction, so the
/// export is one instant of the database: a citation cannot be carried without
/// the snapshot it cites because a write landed between the two reads. A row is
/// its `to_jsonb` form, whose keys serialize sorted; the rows of a table are
/// ordered by that canonical text, so the same data always exports the same.
/// The SQL is built only from this module's constants.
pub async fn collect(
    pool: &PgPool,
    tenant_id: &str,
) -> Result<BTreeMap<String, Vec<Value>>, sqlx::Error> {
    let mut tx = crate::db::begin(pool).await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let mut exported = BTreeMap::new();
    for (table, predicate) in CARRIED {
        let sql = format!("SELECT to_jsonb(t) FROM {table} t WHERE {predicate}");
        let mut rows: Vec<Value> = sqlx::query_scalar(&sql)
            .bind(tenant_id)
            .fetch_all(&mut *tx)
            .await?;
        rows.sort_by_cached_key(Value::to_string);
        exported.insert((*table).to_owned(), rows);
    }
    tx.rollback().await?;
    Ok(exported)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two halves of one decision stay one list: every table the ledger
    /// carries is selected here, and nothing else is.
    #[test]
    fn the_carried_tables_are_exactly_the_ledgers() {
        let ledger = include_str!("../../../.doctrine/tenant_data_verdicts.tsv");
        let mut carried: Vec<&str> = ledger
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let table = fields.next()?;
                (fields.next()? == "carry").then_some(table)
            })
            .collect();
        carried.sort_unstable();
        let mut selected: Vec<&str> = CARRIED.iter().map(|(table, _)| *table).collect();
        selected.sort_unstable();
        assert_eq!(selected, carried);
    }
}
