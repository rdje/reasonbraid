//! The tenant import (`PHASE-8.5.4.4.4`,
//! `docs/decisions/2026-09-29_the-tenant-export-bundle-and-its-import-ladder.md`):
//! rungs 4 and 5 of the ladder and the write, on the CALLER'S transaction.
//!
//! Rungs 1–3 (digest, signature, a trusted exporter) and 6 (the operator's
//! authority, a tenant not already present) belong to the operator act that
//! owns the transaction and its audit. This module refuses by name and leaves
//! that transaction usable, so the act can record the refusal.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sqlx::PgConnection;

use crate::tenant_export;

/// Why a bundle cannot be imported here.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Rung 4: a format this site does not read.
    Format(String),
    /// Rung 4: the bundle was made at another schema version. Only an EQUAL one
    /// is read: a migration between the two can transform rows (0047's backfill
    /// gives every existing tenant its quota), and imported rows would skip it.
    SchemaVersion { bundle: Option<i64>, site: i64 },
    /// Rung 4: the bundle's tables are not exactly the ones this site carries.
    Tables {
        missing: Vec<String>,
        unexpected: Vec<String>,
    },
    /// Rung 4: a table's rows are not a list of objects.
    Rows { table: String },
    /// Rung 4: a row's columns are not its table's, less the ones the
    /// database assigns (`tenant_export::assigned`).
    Columns {
        table: String,
        missing: Vec<String>,
        unexpected: Vec<String>,
    },
}

impl Refusal {
    /// The stable code an operator sees.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Format(_) => "bundle_format",
            Self::SchemaVersion { .. } => "schema_version",
            Self::Tables { .. } => "bundle_tables",
            Self::Rows { .. } => "bundle_rows",
            Self::Columns { .. } => "bundle_columns",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Format(format) => write!(f, "this site does not read the format `{format}`"),
            Self::SchemaVersion { bundle, site } => write!(
                f,
                "the bundle was made at schema version {}, and this site is at {site}",
                bundle.map_or_else(|| "(none)".to_owned(), |v| v.to_string())
            ),
            Self::Tables {
                missing,
                unexpected,
            } => write!(
                f,
                "the bundle's tables differ from this site's: missing {missing:?}, unexpected {unexpected:?}"
            ),
            Self::Rows { table } => write!(f, "the rows of `{table}` are not a list of objects"),
            Self::Columns {
                table,
                missing,
                unexpected,
            } => write!(
                f,
                "a row of `{table}` differs from its columns here: missing {missing:?}, unexpected {unexpected:?}"
            ),
        }
    }
}

/// A refusal, or the database failing underneath the import.
#[derive(Debug)]
pub enum ImportError {
    Refused(Refusal),
    Sql(sqlx::Error),
}

impl From<sqlx::Error> for ImportError {
    fn from(error: sqlx::Error) -> Self {
        Self::Sql(error)
    }
}

impl From<Refusal> for ImportError {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// Rung 4, the schema (`PHASE-8.5.4.4.4.1`): the format this module reads, this
/// site's EXACT schema version, exactly the tables it carries, and rows whose
/// columns are exactly each table's here less the ones the database assigns.
/// The columns come from this site's catalog, the database the rows would land
/// in, so a column the bundle carries and this site lacks is refused rather than
/// dropped, and one this site has and the bundle lacks is refused rather than
/// defaulted.
pub async fn check_schema(
    connection: &mut PgConnection,
    bundle: &Value,
) -> Result<(), ImportError> {
    let format = bundle["format"].as_str().unwrap_or_default();
    if format != tenant_export::FORMAT {
        return Err(Refusal::Format(format.to_owned()).into());
    }
    let site = tenant_export::schema_version(connection).await?;
    let declared = bundle["manifest"]["schema_version"].as_i64();
    if declared != Some(site) {
        return Err(Refusal::SchemaVersion {
            bundle: declared,
            site,
        }
        .into());
    }
    let empty = serde_json::Map::new();
    let tables = bundle["rows"].as_object().unwrap_or(&empty);
    let carried: BTreeSet<&str> = tenant_export::CARRIED.iter().map(|(t, _)| *t).collect();
    let present: BTreeSet<&str> = tables.keys().map(String::as_str).collect();
    if present != carried {
        return Err(Refusal::Tables {
            missing: owned(carried.difference(&present)),
            unexpected: owned(present.difference(&carried)),
        }
        .into());
    }
    let columns = columns(connection).await?;
    let assigned = tenant_export::assigned(connection).await?;
    for (table, rows) in tables {
        let refused_rows = || Refusal::Rows {
            table: table.clone(),
        };
        let rows = rows.as_array().ok_or_else(refused_rows)?;
        let mut expected: BTreeSet<&str> = columns
            .get(table)
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        for column in assigned.get(table).into_iter().flatten() {
            expected.remove(column.as_str());
        }
        for row in rows {
            let keys: BTreeSet<&str> = row
                .as_object()
                .ok_or_else(refused_rows)?
                .keys()
                .map(String::as_str)
                .collect();
            if keys != expected {
                return Err(Refusal::Columns {
                    table: table.clone(),
                    missing: owned(expected.difference(&keys)),
                    unexpected: owned(keys.difference(&expected)),
                }
                .into());
            }
        }
    }
    Ok(())
}

fn owned<'a, 'b: 'a>(names: impl Iterator<Item = &'a &'b str>) -> Vec<String> {
    names.map(|name| (*name).to_owned()).collect()
}

/// Every column of each carried table on this site, from its catalog.
async fn columns(
    connection: &mut PgConnection,
) -> Result<BTreeMap<String, Vec<String>>, sqlx::Error> {
    let tables: Vec<&str> = tenant_export::CARRIED.iter().map(|(t, _)| *t).collect();
    let rows: Vec<(String, Vec<String>)> = sqlx::query_as(
        "SELECT c.relname::TEXT, array_agg(a.attname::TEXT ORDER BY a.attname) \
         FROM pg_catalog.pg_attribute a \
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid \
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
         WHERE n.nspname = 'public' AND c.relname = ANY($1) \
           AND a.attnum > 0 AND NOT a.attisdropped \
         GROUP BY c.relname",
    )
    .bind(&tables)
    .fetch_all(connection)
    .await?;
    Ok(rows.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes are what an operator's tooling branches on: one per refusal,
    /// stable, and each message names what differed.
    #[test]
    fn every_refusal_has_its_own_code_and_says_what_differed() {
        let refusals = [
            Refusal::Format("reasonbraid.tenant-export/2".to_owned()),
            Refusal::SchemaVersion {
                bundle: Some(119),
                site: 120,
            },
            Refusal::Tables {
                missing: vec!["tenants".to_owned()],
                unexpected: vec!["hosts".to_owned()],
            },
            Refusal::Rows {
                table: "usage_quotas".to_owned(),
            },
            Refusal::Columns {
                table: "quota_events".to_owned(),
                missing: vec![],
                unexpected: vec!["event_id".to_owned()],
            },
        ];
        let codes: BTreeSet<&str> = refusals.iter().map(Refusal::code).collect();
        assert_eq!(codes.len(), refusals.len(), "one code per refusal");
        for (refusal, named) in refusals.iter().zip([
            "reasonbraid.tenant-export/2",
            "119",
            "hosts",
            "usage_quotas",
            "event_id",
        ]) {
            assert!(refusal.to_string().contains(named), "{refusal}");
        }
        assert!(Refusal::SchemaVersion {
            bundle: None,
            site: 120
        }
        .to_string()
        .contains("(none)"));
    }
}
