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

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use serde_json::{json, Value};
use sqlx::PgPool;

/// The bundle format this module writes and reads.
pub const FORMAT: &str = "reasonbraid.tenant-export/1";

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
    ("mailbox_allocations", "tenant_id = $1"),
    ("mailbox_answers", "tenant_id = $1"),
    ("mailbox_broadcast_receipts", "tenant_id = $1"),
    ("mailbox_claim_receipts", "tenant_id = $1"),
    ("mailbox_command_accounting", "tenant_id = $1"),
    ("mailbox_commands", "tenant_id = $1"),
    ("mailbox_corrections", "tenant_id = $1"),
    ("mailbox_handlings", "tenant_id = $1"),
    ("mailbox_message_lineage", "tenant_id = $1"),
    ("mailbox_policy_versions", "tenant_id = $1"),
    ("mailbox_report_receipts", "tenant_id = $1"),
    ("mailbox_roots", "tenant_id = $1"),
    ("mailbox_scan_positions", "tenant_id = $1"),
    ("message_refusals", "tenant_id = $1"),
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
    ("role_messages", "tenant_id = $1"),
    ("role_retirements", "tenant_id = $1"),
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
///
/// ⛔ The read holds the TENANT'S CLAIM (`rls::set_tenant_claim`), as every
/// product read of `event_log` and `aggregate_state` does: both FORCE row-level
/// security (migration 0046), which binds every role but a superuser. Without
/// the claim an operator's export read none of their rows and was sealed and
/// verified all the same (`PHASE-8.5.4.3.3`).
///
/// A column the database assigns is left out of every row ([`assigned`]).
///
/// ⛔ A row holding a JSON `null` in a NULLABLE `json`/`jsonb` column is
/// refused, by table and column ([`CollectError::AmbiguousNull`]): `to_jsonb`
/// writes that value and SQL NULL alike, and the import reads both back as SQL
/// NULL, so the row would arrive changed and nothing could tell
/// (`PHASE-8.5.4.4.6`). The check reads the same snapshot as the rows.
///
/// ⛔ So is a tenant holding a thread classified `confidential`
/// ([`CollectError::Confidential`]): the classification's export control binds
/// at any export-capable surface
/// (`docs/decisions/2026-09-08_declared-profiles-secrets-classification.md`), none
/// is built, and a classification without its control is never a silent
/// `general` (ADR-034; `SIGNOFF-REPAIR.11.74.1`).
pub async fn collect(
    pool: &PgPool,
    tenant_id: &str,
) -> Result<BTreeMap<String, Vec<Value>>, CollectError> {
    let mut tx = crate::db::begin(pool).await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    crate::rls::set_tenant_claim(&mut *tx, tenant_id).await?;
    let exported = read_carried(&mut tx, tenant_id).await?;
    let confidential = confidential_threads(&mut tx, tenant_id).await?;
    let ambiguous = ambiguous_nulls(&mut tx, tenant_id).await?;
    tx.rollback().await?;
    if !confidential.is_empty() {
        return Err(CollectError::Confidential(confidential));
    }
    if !ambiguous.is_empty() {
        return Err(CollectError::AmbiguousNull(ambiguous));
    }
    Ok(exported)
}

/// Why one tenant's rows could not be collected for export.
#[derive(Debug)]
pub enum CollectError {
    /// The tenant's threads classified `confidential`, by id: the export has no
    /// control for that classification.
    Confidential(Vec<String>),
    /// Carried rows hold a JSON `null` in a nullable `json`/`jsonb` column,
    /// which the bundle cannot tell from SQL NULL: each `(table, column,
    /// rows)`, in table then column order.
    AmbiguousNull(Vec<(String, String, i64)>),
    /// The database failed.
    Sql(sqlx::Error),
}

impl From<sqlx::Error> for CollectError {
    fn from(error: sqlx::Error) -> Self {
        Self::Sql(error)
    }
}

impl std::fmt::Display for CollectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Confidential(threads) => write!(
                f,
                "`confidential` threads have no export control: {}",
                threads.join(", ")
            ),
            Self::AmbiguousNull(found) => {
                let named: Vec<String> = found
                    .iter()
                    .map(|(table, column, rows)| format!("{table}.{column} ({rows} row(s))"))
                    .collect();
                write!(
                    f,
                    "a JSON null in a nullable column would arrive as SQL NULL: {}",
                    named.join(", ")
                )
            }
            Self::Sql(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for CollectError {}

/// The tenant's threads classified `confidential`, by id in order, read on the
/// caller's connection, which must hold the tenant's claim (`aggregate_state`
/// forces row-level security).
pub async fn confidential_threads(
    connection: &mut sqlx::PgConnection,
    tenant_id: &str,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT aggregate_id FROM aggregate_state \
         WHERE tenant_id = $1 AND aggregate_type = 'thread' \
           AND state->>'classification' = 'confidential' \
         ORDER BY aggregate_id",
    )
    .bind(tenant_id)
    .fetch_all(connection)
    .await
}

/// For one tenant, the carried rows whose nullable `json`/`jsonb` column holds a
/// JSON `null` rather than SQL NULL: `(table, column, rows)` for each such
/// column, read on the caller's connection, which must hold the tenant's claim.
/// The columns come from this site's catalog, so a new one is covered the day it
/// is migrated.
pub async fn ambiguous_nulls(
    connection: &mut sqlx::PgConnection,
    tenant_id: &str,
) -> Result<Vec<(String, String, i64)>, sqlx::Error> {
    let tables: Vec<&str> = CARRIED.iter().map(|(table, _)| *table).collect();
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.relname::TEXT, a.attname::TEXT \
         FROM pg_catalog.pg_attribute a \
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid \
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
         WHERE n.nspname = 'public' AND c.relname = ANY($1) \
           AND a.attnum > 0 AND NOT a.attisdropped AND NOT a.attnotnull \
           AND a.atttypid IN ('pg_catalog.json'::regtype, 'pg_catalog.jsonb'::regtype) \
         ORDER BY 1, 2",
    )
    .bind(&tables)
    .fetch_all(&mut *connection)
    .await?;
    let mut found = Vec::new();
    for (table, column) in columns {
        let Some((carried, predicate)) = CARRIED.iter().find(|(name, _)| *name == table) else {
            continue;
        };
        let quoted = format!("\"{}\"", column.replace('"', "\"\""));
        let rows: i64 = sqlx::query_scalar(&format!(
            "SELECT count(*) FROM {carried} t WHERE ({predicate}) \
             AND t.{quoted}::JSONB = 'null'::JSONB"
        ))
        .bind(tenant_id)
        .fetch_one(&mut *connection)
        .await?;
        if rows > 0 {
            found.push((table, column, rows));
        }
    }
    Ok(found)
}

/// One tenant's carried rows as the export writes them, read on the caller's
/// connection, which must already hold the tenant's claim: each table by its
/// `CARRIED` predicate, less the columns the database assigns, in canonical
/// order. The export reads through here, and so does the import's read-back,
/// so what is checked on arrival is selected exactly as what left.
pub async fn read_carried(
    connection: &mut sqlx::PgConnection,
    tenant_id: &str,
) -> Result<BTreeMap<String, Vec<Value>>, sqlx::Error> {
    let assigned = assigned(&mut *connection).await?;
    let mut exported = BTreeMap::new();
    for (table, predicate) in CARRIED {
        let sql = format!("SELECT to_jsonb(t) - $2::TEXT[] FROM {table} t WHERE {predicate}");
        let mut rows: Vec<Value> = sqlx::query_scalar(&sql)
            .bind(tenant_id)
            .bind(assigned.get(*table).cloned().unwrap_or_default())
            .fetch_all(&mut *connection)
            .await?;
        rows.sort_by_cached_key(Value::to_string);
        exported.insert((*table).to_owned(), rows);
    }
    Ok(exported)
}

/// The schema version of the database behind `connection`: its highest applied
/// migration. The export records it and the import requires the same.
pub async fn schema_version(connection: &mut sqlx::PgConnection) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM public._sqlx_migrations")
        .fetch_one(connection)
        .await
}

/// The columns of each carried table the DATABASE assigns: a sequence default,
/// an identity, or a generated column (`PHASE-8.5.4.4.2`). Such a value is the
/// exporting site's state, not the tenant's record: `quota_events.event_id` is
/// a BIGSERIAL that nothing references and no reader orders by, and carried as
/// is it would collide with the importing site's own events. The export leaves
/// these out and the importing site assigns its own.
///
/// Read from the catalog of the database being exported, so a table carried
/// later is covered without a list to keep; `TENANT-DATA` refuses a carried
/// table whose sequence-assigned key another table references, which the
/// importing site could not preserve.
pub async fn assigned(
    connection: &mut sqlx::PgConnection,
) -> Result<BTreeMap<String, Vec<String>>, sqlx::Error> {
    let tables: Vec<&str> = CARRIED.iter().map(|(table, _)| *table).collect();
    let rows: Vec<(String, Vec<String>)> = sqlx::query_as(
        "SELECT c.relname::TEXT, array_agg(a.attname::TEXT ORDER BY a.attname) \
         FROM pg_catalog.pg_attribute a \
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid \
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
         LEFT JOIN pg_catalog.pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum \
         WHERE n.nspname = 'public' AND c.relname = ANY($1) \
           AND a.attnum > 0 AND NOT a.attisdropped \
           AND (a.attidentity <> '' OR a.attgenerated <> '' \
                OR pg_catalog.pg_get_expr(d.adbin, d.adrelid) LIKE 'nextval(%') \
         GROUP BY c.relname",
    )
    .bind(&tables)
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().collect())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// The site's export identity (DOC-0214): an Ed25519 key of its own, never the
/// workload CA's, which signs what leaves the site.
pub struct ExportIdentity(Ed25519KeyPair);

impl ExportIdentity {
    /// Load the identity at `path`, or create it there: PKCS#8, owner-only.
    ///
    /// ⛔ No existence check before the create: the file is created
    /// exclusively and an `AlreadyExists` means another export made it first,
    /// whose key is then the one read. Checking first and creating second is a
    /// window in which two first exports make two keys.
    pub fn load_or_create(path: &Path) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let rng = ring::rand::SystemRandom::new();
        let document = Ed25519KeyPair::generate_pkcs8(&rng)
            .map_err(|_| io::Error::other("the export identity could not be generated"))?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        match options.open(path) {
            Ok(mut file) => {
                use std::io::Write;
                file.write_all(document.as_ref())?;
                file.sync_all()?;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        let document = std::fs::read(path)?;
        Ed25519KeyPair::from_pkcs8_maybe_unchecked(&document)
            .map(Self)
            .map_err(|_| io::Error::other("the export identity does not parse as Ed25519 PKCS#8"))
    }

    /// The public half, as the manifest names it.
    pub fn public_key(&self) -> String {
        format!("ed25519:{}", hex(self.0.public_key().as_ref()))
    }
}

/// Whether `text` is an exporter key as a manifest names one: `ed25519:` and the
/// 32-byte public key in lowercase hex, the only spelling
/// [`ExportIdentity::public_key`] writes. An importing site trusts keys in this
/// form (`PHASE-8.5.4.4.1`), so the comparison is exact text.
pub fn is_exporter_key(text: &str) -> bool {
    text.strip_prefix("ed25519:").is_some_and(|key| {
        key.len() == 64 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The columns through which a carried row names ANOTHER tenant: its foreign
/// keys into `tenants` other than the row's own tenant column
/// (`PHASE-8.5.4.4.3`). The bundle never carries that tenant's row, so the
/// manifest names it and a site can import the bundle only if it already holds
/// that tenant. A live control holds this list equal to the catalog's.
pub const COUNTERPARTS: &[(&str, &str)] = &[
    ("card_imports", "origin_tenant_id"),
    ("cross_domain_receipts", "remote_tenant_id"),
    ("federation_agreements", "remote_tenant_id"),
];

/// The `sha256:` digest of a value's canonical JSON (sorted keys, no
/// insignificant whitespace), ADR-011's scheme.
pub fn digest(value: &Value) -> String {
    crate::fetcher::digest_sha256_hex(value.to_string().as_bytes())
}

/// The bundle's body: the format, the manifest and the rows. The manifest names
/// the dependencies the importer must hold (the resolvers, routing rules and
/// workflow profiles carried rows name, and the other tenants they key into) and
/// each table's row count and digest, so a damaged table is named rather than
/// only detected: [`verify`] names it (`PHASE-8.5.4.4.7`).
pub fn body(
    tenant_id: &str,
    schema_version: i64,
    exported_at: &str,
    exporter_key: &str,
    rows: &BTreeMap<String, Vec<Value>>,
) -> Value {
    let strings = |table: &str, field: &str| -> Vec<Value> {
        let found: BTreeSet<&str> = rows
            .get(table)
            .into_iter()
            .flatten()
            .filter_map(|row| row.get(field).and_then(Value::as_str))
            .collect();
        found.into_iter().map(|s| json!(s)).collect()
    };
    let counterparts: BTreeSet<&str> = COUNTERPARTS
        .iter()
        .flat_map(|(table, column)| {
            rows.get(*table)
                .into_iter()
                .flatten()
                .filter_map(|row| row.get(*column).and_then(Value::as_str))
        })
        .filter(|tenant| *tenant != tenant_id)
        .collect();
    let workflows: BTreeSet<&str> = rows
        .get("aggregate_state")
        .into_iter()
        .flatten()
        .filter_map(|row| row["state"]["workflow_profile"].as_str())
        .collect();
    let tables: BTreeMap<&String, Value> = rows
        .iter()
        .map(|(table, rows)| {
            let rows = Value::Array(rows.clone());
            (
                table,
                json!({"rows": rows.as_array().map_or(0, Vec::len), "digest": digest(&rows)}),
            )
        })
        .collect();
    json!({
        "format": FORMAT,
        "manifest": {
            "tenant_id": tenant_id,
            "schema_version": schema_version,
            "exported_at": exported_at,
            "exporter_key": exporter_key,
            "named": {
                "resolver_capabilities": strings("evidence_snapshots", "resolver_id"),
                "routing_rules": strings("routing_resolutions", "rule_id"),
                "workflow_profiles": workflows.into_iter().collect::<Vec<_>>(),
                "tenants": counterparts.into_iter().collect::<Vec<_>>(),
            },
            "tables": tables,
        },
        "rows": rows,
    })
}

/// Seal a body: its digest, and the identity's signature over that digest.
pub fn seal(mut body: Value, identity: &ExportIdentity) -> Value {
    let sealed_digest = digest(&body);
    let signature = identity.0.sign(sealed_digest.as_bytes());
    body["digest"] = json!(sealed_digest);
    body["signature"] = json!(format!("ed25519:{}", hex(signature.as_ref())));
    body
}

/// Why a bundle failed rungs 1 and 2 of the import ladder.
#[derive(Debug, PartialEq, Eq)]
pub enum VerifyError {
    /// A field the format requires is missing or has the wrong shape.
    Malformed(&'static str),
    /// Rung 1: the content does not hash to the digest the bundle declares.
    /// `damaged` names the tables whose rows no longer match the count and
    /// digest the manifest records for them; empty when no table was changed,
    /// which means the manifest itself was.
    Digest {
        declared: String,
        computed: String,
        damaged: Vec<String>,
    },
    /// Rung 2: the signature does not verify under the manifest's key.
    Signature,
    /// A validly SIGNED bundle whose manifest disagrees with its own rows: the
    /// exporter sealed a record of the tables that is not theirs.
    Manifest { tables: Vec<String> },
}

impl VerifyError {
    /// The stable code an operator sees, the same from `rb-site tenant verify`
    /// and from the import's rungs 1 and 2 (`PHASE-8.5.4.4.5.1`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Malformed(_) => "bundle_malformed",
            Self::Digest { .. } => "bundle_digest",
            Self::Signature => "bundle_signature",
            Self::Manifest { .. } => "bundle_manifest",
        }
    }
}

impl std::fmt::Display for VerifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(what) => write!(f, "the bundle is malformed: {what}"),
            Self::Digest {
                declared,
                computed,
                damaged,
            } => {
                write!(
                    f,
                    "the bundle's content hashes to {computed}, not the {declared} it declares; "
                )?;
                if damaged.is_empty() {
                    f.write_str(
                        "every table matches the manifest, so the manifest itself was changed",
                    )
                } else {
                    write!(
                        f,
                        "the tables that no longer match the manifest: {}",
                        damaged.join(", ")
                    )
                }
            }
            Self::Manifest { tables } => write!(
                f,
                "the signed manifest's record of these tables disagrees with their rows: {}",
                tables.join(", ")
            ),
            Self::Signature => f.write_str(
                "the signature does not verify under the exporter key the manifest names",
            ),
        }
    }
}

/// Rungs 1 and 2 of the import ladder, offline: the content hashes to the
/// declared digest, and the signature over that digest verifies under the key
/// the manifest names. Whether that key is TRUSTED is rung 3, the importer's.
///
/// ⛔ A field outside the five the format defines is refused: the digest covers
/// the format, the manifest and the rows only, so anything beside them would
/// ride along unsigned.
pub fn verify(bundle: &Value) -> Result<&Value, VerifyError> {
    let fields = bundle
        .as_object()
        .ok_or(VerifyError::Malformed("not a JSON object"))?;
    if fields.keys().any(|key| {
        !matches!(
            key.as_str(),
            "format" | "manifest" | "rows" | "digest" | "signature"
        )
    }) {
        return Err(VerifyError::Malformed("a field the format does not define"));
    }
    let manifest = bundle
        .get("manifest")
        .filter(|value| value.is_object())
        .ok_or(VerifyError::Malformed("no manifest"))?;
    if !bundle.get("rows").is_some_and(Value::is_object) {
        return Err(VerifyError::Malformed("no rows"));
    }
    let declared = bundle["digest"]
        .as_str()
        .ok_or(VerifyError::Malformed("no digest"))?;
    let signed = json!({"format": bundle["format"], "manifest": manifest, "rows": bundle["rows"]});
    let computed = digest(&signed);
    if computed != declared {
        return Err(VerifyError::Digest {
            declared: declared.to_owned(),
            computed,
            damaged: disagreeing(manifest, &bundle["rows"]),
        });
    }
    let key = manifest["exporter_key"]
        .as_str()
        .and_then(|key| key.strip_prefix("ed25519:"))
        .and_then(unhex)
        .ok_or(VerifyError::Malformed("no exporter key"))?;
    let signature = bundle["signature"]
        .as_str()
        .and_then(|signature| signature.strip_prefix("ed25519:"))
        .and_then(unhex)
        .ok_or(VerifyError::Malformed("no signature"))?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(declared.as_bytes(), &signature)
        .map_err(|_| VerifyError::Signature)?;
    let tables = disagreeing(manifest, &bundle["rows"]);
    if !tables.is_empty() {
        return Err(VerifyError::Manifest { tables });
    }
    Ok(manifest)
}

/// The tables whose rows disagree with what the manifest records for them —
/// their count, or the digest of their canonical rows — and any table present
/// on one side only (`PHASE-8.5.4.4.7`). This is what the manifest's per-table
/// digests are FOR: a damaged bundle names its damage.
fn disagreeing(manifest: &Value, rows: &Value) -> Vec<String> {
    let recorded = manifest["tables"].as_object();
    let carried = rows.as_object();
    let names: BTreeSet<&String> = recorded
        .into_iter()
        .flat_map(|tables| tables.keys())
        .chain(carried.into_iter().flat_map(|tables| tables.keys()))
        .collect();
    names
        .into_iter()
        .filter(|name| {
            let entry = &manifest["tables"][name.as_str()];
            let table = &rows[name.as_str()];
            !(table.is_array()
                && entry["rows"].as_u64() == table.as_array().map(|r| r.len() as u64)
                && entry["digest"].as_str() == Some(digest(table).as_str()))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(dir: &std::path::Path, name: &str) -> ExportIdentity {
        ExportIdentity::load_or_create(&dir.join(name)).expect("an identity")
    }

    fn sealed(identity: &ExportIdentity) -> Value {
        let mut rows = BTreeMap::new();
        rows.insert("tenants".to_owned(), vec![json!({"tenant_id": "ten_a"})]);
        rows.insert(
            "evidence_snapshots".to_owned(),
            vec![json!({"snapshot_id": "snp_1", "resolver_id": "r1-git-fetcher"})],
        );
        seal(
            body(
                "ten_a",
                119,
                "2026-09-29T00:00:00Z",
                &identity.public_key(),
                &rows,
            ),
            identity,
        )
    }

    /// Rungs 1 and 2 (`PHASE-8.5.4.3.2`): an intact bundle verifies; changing
    /// one row breaks the digest; re-sealing the digest without the key breaks
    /// the signature; another identity's signature under this manifest's key is
    /// refused. The key is created owner-only and reloads as the same key.
    #[test]
    fn a_sealed_bundle_verifies_and_every_tampering_is_refused() {
        let fixture = reasonbraid_core::fixture::Fixture::create("tenant-export-seal", "keys")
            .expect("a fixture");
        let exporter = identity(fixture.path(), "export.pk8");
        let bundle = sealed(&exporter);
        let manifest = verify(&bundle).expect("an intact bundle verifies");
        assert_eq!(manifest["tenant_id"], json!("ten_a"));
        assert_eq!(
            manifest["named"]["resolver_capabilities"],
            json!(["r1-git-fetcher"])
        );

        let mut tampered = bundle.clone();
        tampered["rows"]["tenants"][0]["tenant_id"] = json!("ten_b");
        assert!(matches!(verify(&tampered), Err(VerifyError::Digest { .. })));

        let mut resealed = tampered.clone();
        let body = json!({"format": resealed["format"], "manifest": resealed["manifest"], "rows": resealed["rows"]});
        resealed["digest"] = json!(digest(&body));
        assert_eq!(verify(&resealed), Err(VerifyError::Signature));

        let impostor = identity(fixture.path(), "impostor.pk8");
        let forged = seal(
            json!({"format": bundle["format"], "manifest": bundle["manifest"], "rows": bundle["rows"]}),
            &impostor,
        );
        assert_eq!(verify(&forged), Err(VerifyError::Signature));

        // The refusals say what failed, for a person reading `tenant verify`.
        assert!(VerifyError::Signature.to_string().contains("signature"));
        let named = VerifyError::Digest {
            declared: "sha256:aa".to_owned(),
            computed: "sha256:bb".to_owned(),
            damaged: vec![],
        }
        .to_string();
        assert!(
            named.contains("sha256:aa") && named.contains("sha256:bb"),
            "{named}"
        );
        assert!(VerifyError::Malformed("no rows")
            .to_string()
            .contains("no rows"));

        let mut smuggled = bundle.clone();
        smuggled["note"] = json!("unsigned");
        assert!(matches!(verify(&smuggled), Err(VerifyError::Malformed(_))));

        let reloaded = identity(fixture.path(), "export.pk8");
        assert_eq!(reloaded.public_key(), exporter.public_key());
        assert!(is_exporter_key(&exporter.public_key()));
        for other in [
            exporter.public_key().to_uppercase(),
            exporter.public_key().replace("ed25519:", "ED25519:"),
            exporter.public_key()[..71].to_owned(),
            format!("{}0", exporter.public_key()),
            format!("rsa:{}", &exporter.public_key()[8..]),
        ] {
            assert!(!is_exporter_key(&other), "{other}");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(fixture.path().join("export.pk8"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "the key is owner-only");
        }
    }

    /// `PHASE-8.5.4.4.7`: a damaged bundle NAMES what was damaged. The manifest
    /// records each table's row count and digest for exactly this; a changed row
    /// names its table, a changed manifest names none (the manifest itself was
    /// changed), and a validly SIGNED bundle whose manifest disagrees with its own
    /// rows (an exporter's defect, not a forgery) is refused naming the table.
    /// Each way a bundle fails rungs 1 and 2 has its own code, the one the
    /// command prints and the import audits.
    #[test]
    fn each_verify_refusal_has_its_own_code() {
        let codes: Vec<&str> = [
            VerifyError::Malformed("format"),
            VerifyError::Digest {
                declared: String::new(),
                computed: String::new(),
                damaged: vec![],
            },
            VerifyError::Signature,
            VerifyError::Manifest { tables: vec![] },
        ]
        .iter()
        .map(VerifyError::code)
        .collect();
        assert_eq!(
            codes,
            [
                "bundle_malformed",
                "bundle_digest",
                "bundle_signature",
                "bundle_manifest"
            ]
        );
    }

    /// An ambiguous JSON `null` is refused naming each table, column and row
    /// count, so the operator knows which rows to look at (`PHASE-8.5.4.4.6`).
    #[test]
    fn a_confidential_refusal_names_each_thread() {
        let refused =
            CollectError::Confidential(vec!["thr_a".to_owned(), "thr_b".to_owned()]).to_string();
        assert!(
            refused.contains("`confidential` threads have no export control: thr_a, thr_b"),
            "{refused}"
        );
    }

    #[test]
    fn an_ambiguous_null_names_each_table_and_column() {
        let refused = CollectError::AmbiguousNull(vec![
            (
                "evidence_snapshots".to_owned(),
                "external_reference".to_owned(),
                2,
            ),
            ("incarnations".to_owned(), "config".to_owned(), 1),
        ])
        .to_string();
        assert!(
            refused.contains(
                "evidence_snapshots.external_reference (2 row(s)), incarnations.config (1 row(s))"
            ),
            "{refused}"
        );
    }

    #[test]
    fn a_damaged_bundle_names_what_was_damaged() {
        let fixture = reasonbraid_core::fixture::Fixture::create("tenant-export-damage", "keys")
            .expect("a fixture");
        let exporter = identity(fixture.path(), "export.pk8");
        let bundle = sealed(&exporter);

        let mut row_changed = bundle.clone();
        row_changed["rows"]["tenants"][0]["tenant_id"] = json!("ten_b");
        match verify(&row_changed) {
            Err(VerifyError::Digest { damaged, .. }) => assert_eq!(damaged, vec!["tenants"]),
            other => panic!("expected a digest refusal naming the table, got {other:?}"),
        }
        let mut manifest_changed = bundle.clone();
        manifest_changed["manifest"]["tenant_id"] = json!("ten_b");
        match verify(&manifest_changed) {
            Err(VerifyError::Digest { damaged, .. }) => {
                assert!(damaged.is_empty(), "no table was damaged: {damaged:?}")
            }
            other => panic!("expected a digest refusal, got {other:?}"),
        }
        let mut inconsistent = json!({"format": bundle["format"], "manifest": bundle["manifest"], "rows": bundle["rows"]});
        inconsistent["manifest"]["tables"]["tenants"]["rows"] = json!(7);
        let resealed = seal(inconsistent, &exporter);
        assert_eq!(
            verify(&resealed),
            Err(VerifyError::Manifest {
                tables: vec!["tenants".to_owned()]
            })
        );
        let named = VerifyError::Manifest {
            tables: vec!["tenants".to_owned()],
        }
        .to_string();
        assert!(named.contains("tenants"), "{named}");
    }

    /// `PHASE-8.5.4.4.3`: a carried row can hold a key into ANOTHER tenant's
    /// `tenants` row, which the bundle never carries, so the manifest names
    /// every such tenant once, sorted, and never the exported tenant itself.
    #[test]
    fn the_manifest_names_the_counterpart_tenants() {
        let mut rows = BTreeMap::new();
        rows.insert(
            "federation_agreements".to_owned(),
            vec![json!({"tenant_id": "ten_a", "remote_tenant_id": "ten_b"})],
        );
        rows.insert(
            "cross_domain_receipts".to_owned(),
            vec![
                json!({"tenant_id": "ten_a", "remote_tenant_id": "ten_c"}),
                json!({"tenant_id": "ten_a", "remote_tenant_id": "ten_b"}),
            ],
        );
        rows.insert(
            "card_imports".to_owned(),
            vec![
                json!({"tenant_id": "ten_a", "origin_tenant_id": "ten_a"}),
                json!({"tenant_id": "ten_a", "origin_tenant_id": "ten_d"}),
            ],
        );
        let body = body("ten_a", 120, "2026-09-29T00:00:00Z", "ed25519:00", &rows);
        assert_eq!(
            body["manifest"]["named"]["tenants"],
            json!(["ten_b", "ten_c", "ten_d"])
        );
    }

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

    /// The book tells a deployment what its operator group may read in order to
    /// export (`PHASE-8.5.4.3.3`): the schema version and every carried table,
    /// and nothing else. A table carried later without that grant would fail
    /// every export on a deployment provisioned from the page.
    #[test]
    fn the_documented_export_grant_is_the_carried_tables() {
        let book = include_str!("../../../docs/book/src/site-authority.md");
        let permissions = book
            .split_once("### Deployment permissions")
            .and_then(|(_, rest)| rest.split_once("```sql\n"))
            .and_then(|(_, rest)| rest.split_once("```"))
            .map(|(block, _)| block)
            .expect("the book's operator SQL block");
        let statement = permissions
            .split(';')
            .find(|statement| statement.contains("public._sqlx_migrations"))
            .expect("the export grant");
        let mut granted: Vec<&str> = statement
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter_map(|token| token.strip_prefix("public."))
            .collect();
        granted.sort_unstable();
        let mut expected: Vec<&str> = CARRIED
            .iter()
            .map(|(table, _)| *table)
            .chain(["_sqlx_migrations"])
            .collect();
        expected.sort_unstable();
        assert_eq!(granted, expected);
        assert!(
            statement.contains("GRANT SELECT ON") && !statement.contains("INSERT"),
            "{statement}"
        );
    }

    /// And what it may write in order to import (`PHASE-8.5.4.4.5.2`): every
    /// carried table and nothing else, the three tables rung 5 reads beyond
    /// them, and the one sequence a carried row draws a value from. A table
    /// carried later without its `INSERT` would fail every import on a
    /// deployment provisioned from the page.
    #[test]
    fn the_documented_import_grant_is_the_carried_tables() {
        let book = include_str!("../../../docs/book/src/site-authority.md");
        let permissions = book
            .split_once("### Deployment permissions")
            .and_then(|(_, rest)| rest.split_once("```sql\n"))
            .and_then(|(_, rest)| rest.split_once("```"))
            .map(|(block, _)| block)
            .expect("the book's operator SQL block");
        let statements: Vec<&str> = permissions.split(';').collect();
        let inserts: Vec<&&str> = statements
            .iter()
            .filter(|statement| statement.contains("GRANT INSERT ON"))
            .collect();
        assert_eq!(inserts.len(), 1, "one import grant: {inserts:?}");
        let mut granted: Vec<&str> = inserts[0]
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter_map(|token| token.strip_prefix("public."))
            .collect();
        granted.sort_unstable();
        let mut expected: Vec<&str> = CARRIED.iter().map(|(table, _)| *table).collect();
        expected.sort_unstable();
        assert_eq!(granted, expected);
        for wanted in [
            "GRANT SELECT ON public.resolver_capabilities, public.routing_rules,\n    public.workflow_profiles TO reasonbraid_site_operator",
            "GRANT USAGE ON SEQUENCE public.quota_events_event_id_seq TO reasonbraid_site_operator",
        ] {
            assert!(
                statements.iter().any(|statement| statement.trim_end().ends_with(wanted)),
                "{wanted}"
            );
        }
    }
}
