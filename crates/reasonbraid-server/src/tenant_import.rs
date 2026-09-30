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
    /// Rung 5: dependencies this site does not hold, every one at once.
    MissingDependencies {
        resolvers: Vec<String>,
        routing_rules: Vec<String>,
        workflow_profiles: Vec<String>,
        tenants: Vec<String>,
    },
    /// Rung 5: a foreign key carried rows hold that neither the bundle nor
    /// this site satisfies.
    MissingReferences {
        constraint: String,
        table: String,
        keys: Vec<String>,
    },
    /// Rung 5: stored objects whose bytes do not hash to their digest.
    ObjectDigest { digests: Vec<String> },
    /// The tenant is already on this site: an import creates it or refuses,
    /// never merges two histories under one id.
    TenantPresent { tenant: String },
    /// This site's foreign keys among the carried tables form a cycle, so no
    /// table order can satisfy them.
    ForeignKeyCycle { tables: Vec<String> },
    /// The write broke a constraint of this site's: a row kept by a key this
    /// site already holds differently, or a value this site refuses.
    Constraint { table: String, constraint: String },
    /// A bundle value this site's column cannot hold (SQLSTATE class 22), in
    /// PostgreSQL's words, which name the value.
    Value { table: String, message: String },
    /// Bundle rows that did not read back exactly as exported: shared content
    /// this site already holds differently, or a value changed on the way in.
    ReadBack { table: String, missing: usize },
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
            Self::MissingDependencies { .. } => "missing_dependencies",
            Self::MissingReferences { .. } => "missing_references",
            Self::ObjectDigest { .. } => "object_digest",
            Self::TenantPresent { .. } => "tenant_present",
            Self::ForeignKeyCycle { .. } => "foreign_key_cycle",
            Self::Constraint { .. } => "import_constraint",
            Self::Value { .. } => "import_value",
            Self::ReadBack { .. } => "read_back",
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
            Self::MissingDependencies {
                resolvers,
                routing_rules,
                workflow_profiles,
                tenants,
            } => write!(
                f,
                "this site lacks what the rows depend on: resolvers {resolvers:?}, routing rules \
                 {routing_rules:?}, workflow profiles {workflow_profiles:?}, tenants {tenants:?}"
            ),
            Self::MissingReferences {
                constraint,
                table,
                keys,
            } => write!(
                f,
                "rows of `{table}` hold `{constraint}` keys that neither the bundle nor this site \
                 has: {keys:?}"
            ),
            Self::ObjectDigest { digests } => {
                write!(f, "stored objects whose bytes are not their digest's: {digests:?}")
            }
            Self::TenantPresent { tenant } => {
                write!(f, "the tenant `{tenant}` is already on this site; an import never merges")
            }
            Self::ForeignKeyCycle { tables } => {
                write!(f, "this site's foreign keys form a cycle among {tables:?}")
            }
            Self::Constraint { table, constraint } => write!(
                f,
                "writing `{table}` broke this site's `{constraint}`; nothing was imported"
            ),
            Self::Value { table, message } => write!(
                f,
                "a value of `{table}` does not fit this site's column: {message}; nothing was imported"
            ),
            Self::ReadBack { table, missing } => write!(
                f,
                "{missing} row(s) of `{table}` did not read back as exported; nothing was imported"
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

/// Rung 5, the dependencies (`PHASE-8.5.4.4.4.2`), recomputed from the ROWS
/// rather than read from the manifest, so a manifest that forgot one cannot let
/// it through. Run after [`check_schema`], which guarantees the rows' shape.
///
/// First every named dependency this site lacks, in ONE refusal, so an operator
/// learns them all at once: the resolvers carried snapshots were acquired by,
/// the routing rules carried resolutions applied, each workflow profile a
/// carried thread resolved WITH THE STEPS it resolved to (a thread's state
/// records the id and the steps, not a version), and the counterpart tenants.
/// Then every foreign key a carried row holds, read from this site's catalog,
/// satisfied by the bundle's own rows or by this site. Then every stored
/// object's bytes against its digest.
pub async fn check_dependencies(
    connection: &mut PgConnection,
    bundle: &Value,
) -> Result<(), ImportError> {
    let tenant_id = bundle["manifest"]["tenant_id"].as_str().unwrap_or_default();
    let rows = |table: &str| -> &[Value] {
        bundle["rows"][table]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
    };
    let texts = |table: &str, field: &str| -> Vec<String> {
        let found: BTreeSet<&str> = rows(table)
            .iter()
            .filter_map(|row| row[field].as_str())
            .collect();
        found.into_iter().map(str::to_owned).collect()
    };
    let resolvers = absent(
        connection,
        "SELECT resolver_id FROM public.resolver_capabilities WHERE resolver_id = ANY($1)",
        texts("evidence_snapshots", "resolver_id"),
    )
    .await?;
    let routing_rules = absent(
        connection,
        "SELECT rule_id FROM public.routing_rules WHERE rule_id = ANY($1)",
        texts("routing_resolutions", "rule_id"),
    )
    .await?;
    let counterparts: BTreeSet<String> = tenant_export::COUNTERPARTS
        .iter()
        .flat_map(|(table, column)| texts(table, column))
        .filter(|tenant| tenant != tenant_id)
        .collect();
    let tenants = absent(
        connection,
        "SELECT tenant_id FROM public.tenants WHERE tenant_id = ANY($1)",
        counterparts.into_iter().collect(),
    )
    .await?;
    let resolved: BTreeSet<(&str, String)> = rows("aggregate_state")
        .iter()
        .filter_map(|row| {
            let id = row["state"]["workflow_profile"]
                .as_str()
                .filter(|id| !id.is_empty())?;
            Some((id, row["state"]["workflow_steps"].to_string()))
        })
        .collect();
    let mut workflow_profiles = Vec::new();
    for (id, steps) in resolved {
        // A state that recorded no steps predates them; its id must be held.
        let held: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.workflow_profiles \
             WHERE profile_id = $1 AND ($2::JSONB = 'null'::JSONB OR steps = $2::JSONB))",
        )
        .bind(id)
        .bind(&steps)
        .fetch_one(&mut *connection)
        .await?;
        if !held {
            workflow_profiles.push(format!("{id} {steps}"));
        }
    }
    if !(resolvers.is_empty()
        && routing_rules.is_empty()
        && workflow_profiles.is_empty()
        && tenants.is_empty())
    {
        return Err(Refusal::MissingDependencies {
            resolvers,
            routing_rules,
            workflow_profiles,
            tenants,
        }
        .into());
    }

    for key in foreign_keys(connection).await? {
        // MATCH SIMPLE, PostgreSQL's default: a key with a NULL part is not checked.
        let tuple = |row: &Value, columns: &[String]| -> Option<Vec<Value>> {
            columns
                .iter()
                .map(|column| Some(row[column.as_str()].clone()).filter(|v| !v.is_null()))
                .collect()
        };
        let in_bundle: BTreeSet<String> = rows(&key.target)
            .iter()
            .filter_map(|row| tuple(row, &key.target_columns))
            .map(|values| Value::Array(values).to_string())
            .collect();
        let wanted: BTreeMap<String, Value> = rows(&key.table)
            .iter()
            .filter_map(|row| tuple(row, &key.columns))
            .map(|values| {
                let named = key.target_columns.iter().cloned().zip(values.clone());
                (
                    Value::Array(values).to_string(),
                    Value::Object(named.collect()),
                )
            })
            .filter(|(text, _)| !in_bundle.contains(text))
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let target = quoted(&key.target);
        let matched = key
            .target_columns
            .iter()
            .map(|column| format!("t.{0} = k.{0}", quoted(column)))
            .collect::<Vec<_>>()
            .join(" AND ");
        let missing: Vec<Value> = sqlx::query_scalar(&format!(
            "SELECT r FROM jsonb_array_elements($1) r WHERE NOT EXISTS ( \
             SELECT 1 FROM public.{target} t, jsonb_populate_record(NULL::public.{target}, r) k \
             WHERE {matched})"
        ))
        .bind(Value::Array(wanted.into_values().collect()))
        .fetch_all(&mut *connection)
        .await?;
        if !missing.is_empty() {
            return Err(Refusal::MissingReferences {
                constraint: key.constraint,
                table: key.table,
                keys: missing.iter().map(Value::to_string).collect(),
            }
            .into());
        }
    }

    let digests: Vec<String> = rows("snapshot_objects")
        .iter()
        .filter(|row| {
            let bytes = row["bytes"]
                .as_str()
                .and_then(|text| text.strip_prefix("\\x"))
                .and_then(tenant_export::unhex);
            bytes
                .map(|bytes| crate::fetcher::digest_sha256_hex(&bytes))
                .as_deref()
                != row["digest"].as_str()
        })
        .map(|row| row["digest"].as_str().unwrap_or_default().to_owned())
        .collect();
    if !digests.is_empty() {
        return Err(Refusal::ObjectDigest { digests }.into());
    }
    Ok(())
}

/// What an import wrote: per carried table, the rows it inserted. A bundle row
/// not counted was already here, identical: content several tenants share.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub inserted: BTreeMap<String, u64>,
}

/// Import one tenant's bundle on the caller's transaction
/// (`PHASE-8.5.4.4.4.3`): rung 4, rung 5, then the write.
///
/// The tenant must not be here yet: an import creates it or refuses, never
/// merges. Every carried table is written in [`order`], under the tenant's
/// row-level-security claim (which the caller's transaction keeps), inside a
/// savepoint. A row whose key this site already holds is kept as it is here
/// (`ON CONFLICT DO NOTHING`): content several tenants share, which must then be
/// IDENTICAL, because the write ends by reading the tenant back with the
/// export's own selection and refuses unless every bundle row reads back
/// exactly as exported. Any refusal after the savepoint rolls back to it, so
/// the caller's transaction holds nothing of the import and stays usable, and
/// the operator act can record the refusal.
pub async fn import(connection: &mut PgConnection, bundle: &Value) -> Result<Written, ImportError> {
    check_schema(connection, bundle).await?;
    check_dependencies(connection, bundle).await?;
    let tenant_id = bundle["manifest"]["tenant_id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let present: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM public.tenants WHERE tenant_id = $1)")
            .bind(&tenant_id)
            .fetch_one(&mut *connection)
            .await?;
    if present {
        return Err(Refusal::TenantPresent { tenant: tenant_id }.into());
    }
    let tables = order(connection).await?;
    crate::rls::set_tenant_claim(&mut *connection, &tenant_id).await?;
    sqlx::query("SAVEPOINT tenant_import")
        .execute(&mut *connection)
        .await?;
    let written = write(connection, bundle, &tenant_id, &tables).await;
    if written.is_err() {
        sqlx::query("ROLLBACK TO SAVEPOINT tenant_import")
            .execute(&mut *connection)
            .await?;
    }
    sqlx::query("RELEASE SAVEPOINT tenant_import")
        .execute(&mut *connection)
        .await?;
    written
}

/// The rows, table by table, then the read-back.
async fn write(
    connection: &mut PgConnection,
    bundle: &Value,
    tenant_id: &str,
    tables: &[String],
) -> Result<Written, ImportError> {
    let columns = columns(connection).await?;
    let assigned = tenant_export::assigned(connection).await?;
    let json_not_null = json_not_null(connection).await?;
    let mut inserted = BTreeMap::new();
    for table in tables {
        let skip = assigned.get(table);
        let written: Vec<&String> = columns
            .get(table)
            .into_iter()
            .flatten()
            .filter(|column| !skip.is_some_and(|skip| skip.contains(column)))
            .collect();
        let list = written
            .iter()
            .map(|column| quoted(column))
            .collect::<Vec<_>>()
            .join(", ");
        // `jsonb_populate_recordset` reads a JSON `null` as SQL NULL. In a NOT
        // NULL `jsonb` column SQL NULL was impossible, so the value was the
        // JSON `null` and is restored as one.
        let values = written
            .iter()
            .map(|column| {
                let value = format!("r.{}", quoted(column));
                if json_not_null.contains(&(table.clone(), (*column).clone())) {
                    format!("COALESCE({value}, 'null'::JSONB)")
                } else {
                    value
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let target = quoted(table);
        let result = sqlx::query(&format!(
            "INSERT INTO public.{target} ({list}) SELECT {values} \
             FROM jsonb_populate_recordset(NULL::public.{target}, $1) r ON CONFLICT DO NOTHING"
        ))
        .bind(&bundle["rows"][table.as_str()])
        .execute(&mut *connection)
        .await;
        match result {
            Ok(done) => {
                inserted.insert(table.clone(), done.rows_affected());
            }
            // SQLSTATE class 23 is an integrity-constraint violation and class
            // 22 a value this site's column cannot hold: both are the bundle's,
            // refused by name. Any other class is this site's own failure.
            Err(sqlx::Error::Database(error)) => {
                let class: Option<String> = error.code().map(|code| code.chars().take(2).collect());
                return Err(match class.as_deref() {
                    Some("23") => Refusal::Constraint {
                        table: table.clone(),
                        constraint: error.constraint().unwrap_or_default().to_owned(),
                    }
                    .into(),
                    Some("22") => Refusal::Value {
                        table: table.clone(),
                        message: error.message().to_owned(),
                    }
                    .into(),
                    _ => sqlx::Error::Database(error).into(),
                });
            }
            Err(error) => return Err(error.into()),
        }
    }
    let back = tenant_export::read_carried(connection, tenant_id).await?;
    for table in tables {
        let mut held: BTreeMap<String, usize> = BTreeMap::new();
        for row in back.get(table).into_iter().flatten() {
            *held.entry(row.to_string()).or_default() += 1;
        }
        let mut missing = 0;
        for row in bundle["rows"][table.as_str()]
            .as_array()
            .into_iter()
            .flatten()
        {
            match held.get_mut(&row.to_string()) {
                Some(count) if *count > 0 => *count -= 1,
                _ => missing += 1,
            }
        }
        if missing > 0 {
            return Err(Refusal::ReadBack {
                table: table.clone(),
                missing,
            }
            .into());
        }
    }
    Ok(Written { inserted })
}

/// The `(table, column)` pairs of carried tables that are NOT NULL `json` or
/// `jsonb`, from this site's catalog.
async fn json_not_null(
    connection: &mut PgConnection,
) -> Result<BTreeSet<(String, String)>, sqlx::Error> {
    let tables: Vec<&str> = tenant_export::CARRIED.iter().map(|(t, _)| *t).collect();
    let pairs: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.relname::TEXT, a.attname::TEXT \
         FROM pg_catalog.pg_attribute a \
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid \
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
         WHERE n.nspname = 'public' AND c.relname = ANY($1) \
           AND a.attnum > 0 AND NOT a.attisdropped AND a.attnotnull \
           AND a.atttypid IN ('pg_catalog.json'::regtype, 'pg_catalog.jsonb'::regtype)",
    )
    .bind(&tables)
    .fetch_all(connection)
    .await?;
    Ok(pairs.into_iter().collect())
}

/// The carried tables in an order this site's foreign keys allow: every table
/// after the carried tables it references (Kahn's algorithm, ties broken by
/// name so the order is the same every time). Read from THIS site's catalog.
pub async fn order(connection: &mut PgConnection) -> Result<Vec<String>, ImportError> {
    let carried: BTreeSet<&str> = tenant_export::CARRIED.iter().map(|(t, _)| *t).collect();
    let mut waiting: BTreeMap<String, BTreeSet<String>> = carried
        .iter()
        .map(|table| ((*table).to_owned(), BTreeSet::new()))
        .collect();
    for key in foreign_keys(connection).await? {
        if carried.contains(key.target.as_str()) {
            if let Some(needs) = waiting.get_mut(&key.table) {
                needs.insert(key.target);
            }
        }
    }
    Ok(ordered(waiting)?)
}

/// Kahn's algorithm over `table → the tables it needs first`, taking the
/// first ready table by name each time. A table that needs itself, or any
/// cycle, leaves tables that never become ready: refused, naming them.
fn ordered(mut waiting: BTreeMap<String, BTreeSet<String>>) -> Result<Vec<String>, Refusal> {
    let mut ordered = Vec::with_capacity(waiting.len());
    while !waiting.is_empty() {
        let ready: Vec<String> = waiting
            .iter()
            .filter(|(_, needs)| needs.is_empty())
            .map(|(table, _)| table.clone())
            .collect();
        if ready.is_empty() {
            return Err(Refusal::ForeignKeyCycle {
                tables: waiting.into_keys().collect(),
            });
        }
        let table = ready[0].clone();
        waiting.remove(&table);
        for needs in waiting.values_mut() {
            needs.remove(&table);
        }
        ordered.push(table);
    }
    Ok(ordered)
}

/// Which of `names` the query, given them all as `$1`, does not return.
async fn absent(
    connection: &mut PgConnection,
    query: &'static str,
    names: Vec<String>,
) -> Result<Vec<String>, sqlx::Error> {
    if names.is_empty() {
        return Ok(names);
    }
    let held: BTreeSet<String> = sqlx::query_scalar(query)
        .bind(&names)
        .fetch_all(connection)
        .await?
        .into_iter()
        .collect();
    Ok(names
        .into_iter()
        .filter(|name| !held.contains(name))
        .collect())
}

/// A foreign key a carried table holds, from this site's catalog.
#[derive(sqlx::FromRow)]
struct ForeignKey {
    constraint: String,
    table: String,
    columns: Vec<String>,
    target: String,
    target_columns: Vec<String>,
}

/// Every foreign key a carried table holds, its columns in key order, ordered
/// by table and constraint so a refusal names the same key every time.
async fn foreign_keys(connection: &mut PgConnection) -> Result<Vec<ForeignKey>, sqlx::Error> {
    let tables: Vec<&str> = tenant_export::CARRIED.iter().map(|(t, _)| *t).collect();
    sqlx::query_as(
        "SELECT k.conname::TEXT AS \"constraint\", c.relname::TEXT AS \"table\", \
                array_agg(a.attname::TEXT ORDER BY u.ord) AS columns, f.relname::TEXT AS target, \
                array_agg(fa.attname::TEXT ORDER BY u.ord) AS target_columns \
         FROM pg_catalog.pg_constraint k \
         JOIN pg_catalog.pg_class c ON c.oid = k.conrelid \
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
         JOIN pg_catalog.pg_class f ON f.oid = k.confrelid \
         CROSS JOIN LATERAL unnest(k.conkey, k.confkey) WITH ORDINALITY AS u(src, dst, ord) \
         JOIN pg_catalog.pg_attribute a ON a.attrelid = k.conrelid AND a.attnum = u.src \
         JOIN pg_catalog.pg_attribute fa ON fa.attrelid = k.confrelid AND fa.attnum = u.dst \
         WHERE k.contype = 'f' AND n.nspname = 'public' AND c.relname = ANY($1) \
         GROUP BY k.conname, c.relname, f.relname \
         ORDER BY c.relname, k.conname",
    )
    .bind(&tables)
    .fetch_all(connection)
    .await
}

/// An identifier from the catalog, quoted for SQL.
fn quoted(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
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
            Refusal::MissingDependencies {
                resolvers: vec![],
                routing_rules: vec![],
                workflow_profiles: vec![],
                tenants: vec!["ten_elsewhere".to_owned()],
            },
            Refusal::MissingReferences {
                constraint: "evidence_citations_snapshot_id_fkey".to_owned(),
                table: "evidence_citations".to_owned(),
                keys: vec![r#"{"snapshot_id":"snp_nowhere"}"#.to_owned()],
            },
            Refusal::ObjectDigest {
                digests: vec!["sha256:ab".to_owned()],
            },
            Refusal::TenantPresent {
                tenant: "ten_here".to_owned(),
            },
            Refusal::ForeignKeyCycle {
                tables: vec!["loops".to_owned()],
            },
            Refusal::Constraint {
                table: "evidence_snapshots".to_owned(),
                constraint: "evidence_snapshots_reference_id_fkey".to_owned(),
            },
            Refusal::Value {
                table: "tenants".to_owned(),
                message: "invalid input syntax for type timestamp with time zone: \"soon\""
                    .to_owned(),
            },
            Refusal::ReadBack {
                table: "snapshot_objects".to_owned(),
                missing: 3,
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
            "ten_elsewhere",
            "snp_nowhere",
            "sha256:ab",
            "ten_here",
            "loops",
            "evidence_snapshots_reference_id_fkey",
            "\"soon\"",
            "3 row(s) of `snapshot_objects`",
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

    /// The write order puts every table after the tables it needs, the first
    /// ready one by name each time; a table needing itself, or a cycle, is
    /// refused naming the tables that could never be ordered.
    #[test]
    fn tables_are_ordered_after_what_they_need_and_a_cycle_is_refused() {
        let needs = |pairs: &[(&str, &[&str])]| -> BTreeMap<String, BTreeSet<String>> {
            pairs
                .iter()
                .map(|(table, needs)| {
                    let needs = needs.iter().map(|n| (*n).to_owned()).collect();
                    ((*table).to_owned(), needs)
                })
                .collect()
        };
        assert_eq!(
            ordered(needs(&[
                ("citations", &["snapshots", "tenants"]),
                ("snapshots", &["objects"]),
                ("objects", &[]),
                ("tenants", &[]),
            ])),
            Ok(vec![
                "objects".to_owned(),
                "snapshots".to_owned(),
                "tenants".to_owned(),
                "citations".to_owned(),
            ])
        );
        assert_eq!(
            ordered(needs(&[("tenants", &[]), ("loops", &["loops"])])),
            Err(Refusal::ForeignKeyCycle {
                tables: vec!["loops".to_owned()]
            })
        );
        assert_eq!(
            ordered(needs(&[
                ("a", &["b"]),
                ("b", &["a"]),
                ("c", &["a"]),
                ("d", &[])
            ])),
            Err(Refusal::ForeignKeyCycle {
                tables: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()]
            })
        );
    }
}
