use super::*;

/// Deployment-controlled access; tenant subjects and tenant grants are never
/// consulted. SQL object names are qualified to prevent search-path substitution.
async fn operator_identity(tx: &mut Tx<'_>) -> Result<(String, bool, bool), Error> {
    // Use a freshly parsed simple-protocol statement. PostgreSQL 16 can retain
    // pg_has_role's membership cache across repeated prepared executions inside
    // a transaction, even after a concurrent REVOKE and a guard-lock wait.
    // This static SQL has no caller interpolation. The queued-revocation test
    // must continue to exercise a reused physical connection.
    // The audit table is identified by OID from the catalogue, never by a
    // qualified NAME. Resolving `'public.site_audit'` requires USAGE on the
    // schema, so a caller without it raised SQLSTATE 42501 and the service
    // reported a dependency failure when the truth was simply that the caller
    // is not an operator. The catalogue is readable by every role, so this form
    // keeps the refusal honest. A missing table yields false, not NULL.
    let row = sqlx::Executor::fetch_one(
        &mut **tx,
        "SELECT SESSION_USER::TEXT, r.rolsuper OR EXISTS ( \
             SELECT 1 FROM pg_catalog.pg_roles operator_role \
             WHERE operator_role.rolname = 'reasonbraid_site_operator' \
               AND pg_catalog.pg_has_role(r.oid, operator_role.oid, 'MEMBER')), \
             COALESCE(( \
                 SELECT pg_catalog.has_table_privilege(CURRENT_USER, audit_table.oid, 'INSERT') \
                 FROM pg_catalog.pg_class audit_table \
                 JOIN pg_catalog.pg_namespace audit_schema \
                   ON audit_schema.oid = audit_table.relnamespace \
                 WHERE audit_schema.nspname = 'public' \
                   AND audit_table.relname = 'site_audit'), false) \
         FROM pg_catalog.pg_roles r WHERE r.rolname = SESSION_USER",
    )
    .await?;
    Ok(sqlx::FromRow::from_row(&row)?)
}

async fn begin_operator<'a>(
    pool: &'a PgPool,
    intent: &mut Intent,
) -> Result<(Tx<'a>, UtcTimestamp), Error> {
    let mut tx = begin(pool).await?;
    let (mut actor, mut allowed, mut can_audit) = operator_identity(&mut tx).await?;
    let at = if allowed {
        let at = lock(&mut tx).await?;
        // Recheck after the wait; preliminary access is not a cached permission.
        (actor, allowed, can_audit) = operator_identity(&mut tx).await?;
        at
    } else {
        database_clock(&mut tx).await?
    };
    intent.actor = actor;
    if !allowed {
        if can_audit {
            let audit_id = audit(
                &mut tx,
                intent,
                Outcome {
                    grant_id: None,
                    boundary_id: None,
                    outcome: "denied",
                    reason: "operator_required",
                    evaluation: json!({"database_operator": false}),
                    at,
                },
            )
            .await?;
            tx.commit().await?;
            // ⛔ DENIED, not refused (`SIGNOFF-REPAIR.16`): the caller is not the
            // database operator, so this is the CALLER lacking authority. Every
            // other refusal in this module is a domain one — the operator holds
            // the authority and named a boundary or a scope the site cannot
            // honour — and there are exactly TWO reasons in the whole site layer
            // that mean *you do not hold this authority*: this and
            // `site_authority_required`.
            return Err(Error::Denied {
                reason: "operator_required",
                audit_id,
            });
        }
        tx.rollback().await?;
        return Err(Error::OperatorRequired);
    }
    Ok((tx, at))
}

fn intent(action: &'static str, target: Value, reason: &Reason) -> Intent {
    Intent {
        actor_kind: "database",
        actor: String::new(),
        action,
        target,
        requested_reason: reason.as_str().to_owned(),
    }
}

async fn refused(
    mut tx: Tx<'_>,
    intent: &Intent,
    at: UtcTimestamp,
    reason: &'static str,
) -> Result<Receipt, Error> {
    let audit_id = audit(
        &mut tx,
        intent,
        Outcome {
            grant_id: None,
            boundary_id: None,
            outcome: "denied",
            reason,
            evaluation: json!({"database_operator": true}),
            at,
        },
    )
    .await?;
    tx.commit().await?;
    Err(Error::Refused { reason, audit_id })
}

/// Issue an immutable site boundary through deployment database authority.
pub async fn issue_boundary(
    pool: &PgPool,
    scope: &Scope,
    reason: &Reason,
) -> Result<Receipt, Error> {
    let scope = scope.checked()?;
    let id = identifier("sbd");
    let mut intent = intent(
        "boundary_issue",
        json!({"boundary_id": id, "scope": scope}),
        reason,
    );
    let (mut tx, at) = begin_operator(pool, &mut intent).await?;
    if scope.expires_at <= at {
        return refused(tx, &intent, at, "expired_scope").await;
    }
    sqlx::query(
        "INSERT INTO public.site_boundaries \
         (boundary_id, issued_by, actions, valid_from, expires_at, status, reason) \
         VALUES ($1,$2,$3,$4,$5,'active',$6)",
    )
    .bind(&id)
    .bind(&intent.actor)
    .bind(&scope.actions)
    .bind(scope.database_valid_from()?)
    .bind(scope.database_expires_at()?)
    .bind(reason.as_str())
    .execute(&mut *tx)
    .await?;
    let audit_id = audit(
        &mut tx,
        &intent,
        Outcome {
            grant_id: None,
            boundary_id: Some(id.clone()),
            outcome: "applied",
            reason: "issued",
            evaluation: json!({"database_operator": true}),
            at,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Receipt {
        audit_id,
        result: json!({"boundary_id": id, "issued_by": intent.actor, "scope": scope, "status": "active"}),
    })
}

/// Export one tenant as a sealed bundle (`PHASE-8.5.4.3.2`, `REASONBRAID-DOC-0214`).
///
/// An operator act like issuing a boundary: the database principal's authority,
/// audited as `tenant_export` with the bundle's digest, so the site records what
/// left it. The rows come from `tenant_export::collect`, one consistent read; the
/// bytes are returned only after the audit commits, so a bundle never exists
/// that the site did not record. An unknown tenant is refused and audited, and
/// so is a tenant whose rows hold a JSON `null` the bundle cannot carry exactly
/// (`ambiguous_json_null`, each table and column in the audit's target;
/// `PHASE-8.5.4.4.6`), and one holding a `confidential` thread, for which no
/// export control exists (`confidential_unexportable`, the threads in the
/// audit's target; `SIGNOFF-REPAIR.11.74.1`).
pub async fn export_tenant(
    pool: &PgPool,
    tenant_id: &str,
    identity: &crate::tenant_export::ExportIdentity,
    reason: &Reason,
) -> Result<(Receipt, Vec<u8>), Error> {
    let mut intent = intent("tenant_export", json!({"tenant_id": tenant_id}), reason);
    let (mut tx, at) = begin_operator(pool, &mut intent).await?;
    let known: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM public.tenants WHERE tenant_id = $1)")
            .bind(tenant_id)
            .fetch_one(&mut *tx)
            .await?;
    if !known {
        return refused(tx, &intent, at, "unknown_tenant")
            .await
            .map(|receipt| (receipt, Vec::new()));
    }
    let schema_version = crate::tenant_export::schema_version(&mut tx).await?;
    let rows = match crate::tenant_export::collect(pool, tenant_id).await {
        Ok(rows) => rows,
        Err(crate::tenant_export::CollectError::Confidential(threads)) => {
            intent.target = json!({"tenant_id": tenant_id, "confidential_threads": threads});
            return refused(tx, &intent, at, "confidential_unexportable")
                .await
                .map(|receipt| (receipt, Vec::new()));
        }
        Err(crate::tenant_export::CollectError::AmbiguousNull(found)) => {
            let named: Vec<Value> = found
                .iter()
                .map(
                    |(table, column, rows)| json!({"table": table, "column": column, "rows": rows}),
                )
                .collect();
            intent.target = json!({"tenant_id": tenant_id, "ambiguous_null": named});
            return refused(tx, &intent, at, "ambiguous_json_null")
                .await
                .map(|receipt| (receipt, Vec::new()));
        }
        Err(crate::tenant_export::CollectError::Sql(error)) => return Err(error.into()),
    };
    let total: usize = rows.values().map(Vec::len).sum();
    let sealed = crate::tenant_export::seal(
        crate::tenant_export::body(
            tenant_id,
            schema_version,
            &at.to_rfc3339(),
            &identity.public_key(),
            &rows,
        ),
        identity,
    );
    let bytes = serde_json::to_vec(&sealed)
        .map_err(|_| Error::InvalidInput("the bundle could not be serialized"))?;
    let result = json!({
        "tenant_id": tenant_id,
        "digest": sealed["digest"],
        "exporter_key": identity.public_key(),
        "schema_version": schema_version,
        "tables": rows.len(),
        "rows": total,
    });
    intent.target = result.clone();
    let audit_id = audit(
        &mut tx,
        &intent,
        Outcome {
            grant_id: None,
            boundary_id: None,
            outcome: "applied",
            reason: "exported",
            evaluation: json!({"database_operator": true}),
            at,
        },
    )
    .await?;
    tx.commit().await?;
    Ok((Receipt { audit_id, result }, bytes))
}

/// How long any one statement of an import may run. It bounds the work, not
/// the tenant: the largest statement writes one table's rows in one `INSERT`.
pub const IMPORT_STATEMENT_TIMEOUT: &str = "60s";

/// Import one tenant from a sealed bundle (`PHASE-8.5.4.4.5.1`, `REASONBRAID-DOC-0214`).
///
/// An operator act like the export, audited as `tenant_import` with the
/// bundle's tenant and digest. The ladder runs in order and stops at the first
/// rung that refuses: the bytes parse (`bundle_malformed`); rungs 1 and 2, the
/// digest and the signature (`tenant_export::verify`, under the codes `rb-site
/// tenant verify` prints); rung 3, the exporter's key `trusted` on this site
/// (`exporter_untrusted`); then the library (`tenant_import::import`) on this
/// act's own transaction, rungs 4 to 6 and the write, each refusal under its
/// code. A refusal is audited, with what differed in the audit's target, and
/// committed: the site records what it turned away as well as what it took.
/// On success the audit carries the rows written per table.
pub async fn import_tenant(pool: &PgPool, bytes: &[u8], reason: &Reason) -> Result<Receipt, Error> {
    let mut intent = intent("tenant_import", json!({}), reason);
    let (mut tx, at) = begin_operator(pool, &mut intent).await?;
    let Ok(bundle) = serde_json::from_slice::<Value>(bytes) else {
        intent.target = json!({"refusal": "the bundle is not JSON"});
        return refused(tx, &intent, at, "bundle_malformed").await;
    };
    let tenant_id = bundle["manifest"]["tenant_id"].clone();
    intent.target = json!({"tenant_id": tenant_id, "digest": bundle["digest"]});
    if let Err(error) = crate::tenant_export::verify(&bundle) {
        intent.target["refusal"] = json!(error.to_string());
        return refused(tx, &intent, at, error.code()).await;
    }
    let exporter = bundle["manifest"]["exporter_key"]
        .as_str()
        .unwrap_or_default();
    let trusted: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM public.tenant_exporters \
         WHERE exporter_key = $1 AND status = 'trusted')",
    )
    .bind(exporter)
    .fetch_one(&mut *tx)
    .await?;
    if !trusted {
        intent.target["exporter_key"] = json!(exporter);
        return refused(tx, &intent, at, "exporter_untrusted").await;
    }
    sqlx::query(&format!(
        "SET LOCAL statement_timeout = '{IMPORT_STATEMENT_TIMEOUT}'"
    ))
    .execute(&mut *tx)
    .await?;
    let written = match crate::tenant_import::import(&mut tx, &bundle).await {
        Ok(written) => written,
        Err(crate::tenant_import::ImportError::Refused(refusal)) => {
            intent.target["refusal"] = json!(refusal.to_string());
            return refused(tx, &intent, at, refusal.code()).await;
        }
        Err(crate::tenant_import::ImportError::Sql(error)) => return Err(error.into()),
    };
    let total: u64 = written.inserted.values().sum();
    let result = json!({
        "tenant_id": tenant_id,
        "digest": bundle["digest"],
        "exporter_key": exporter,
        "inserted": written.inserted,
        "rows": total,
    });
    intent.target = result.clone();
    let audit_id = audit(
        &mut tx,
        &intent,
        Outcome {
            grant_id: None,
            boundary_id: None,
            outcome: "applied",
            reason: "imported",
            evaluation: json!({"database_operator": true}),
            at,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Receipt { audit_id, result })
}

fn exporter_key(key: &str) -> Result<(), Error> {
    if crate::tenant_export::is_exporter_key(key) {
        Ok(())
    } else {
        Err(Error::InvalidInput(
            "an exporter key is `ed25519:` and 64 lowercase hex digits",
        ))
    }
}

/// Trust an exporter key, rung 3 of the tenant import ladder
/// (`PHASE-8.5.4.4.1`): a bundle sealed by this key may be imported here. An
/// operator act audited as `exporter_trust`. Trusting a trusted key changes
/// nothing and is audited as a no-op; trusting a revoked key trusts it again.
pub async fn trust_exporter(pool: &PgPool, key: &str, reason: &Reason) -> Result<Receipt, Error> {
    exporter_key(key)?;
    let mut intent = intent("exporter_trust", json!({"exporter_key": key}), reason);
    let (mut tx, at) = begin_operator(pool, &mut intent).await?;
    let previous: Option<String> = sqlx::query_scalar(
        "SELECT status FROM public.tenant_exporters WHERE exporter_key = $1 FOR UPDATE",
    )
    .bind(key)
    .fetch_optional(&mut *tx)
    .await?;
    let changed = previous.as_deref() != Some("trusted");
    if changed {
        sqlx::query(
            "INSERT INTO public.tenant_exporters \
             (exporter_key, status, decided_by, decided_at, reason) \
             VALUES ($1, 'trusted', $2, $3, $4) \
             ON CONFLICT (exporter_key) DO UPDATE SET status = 'trusted', \
             decided_by = EXCLUDED.decided_by, decided_at = EXCLUDED.decided_at, \
             reason = EXCLUDED.reason",
        )
        .bind(key)
        .bind(&intent.actor)
        .bind(crate::db::encode_utc_timestamp(at)?)
        .bind(reason.as_str())
        .execute(&mut *tx)
        .await?;
    }
    exporter_receipt(tx, &intent, at, key, "trusted", previous, changed).await
}

/// Revoke an exporter key (`PHASE-8.5.4.4.1`): no bundle it sealed is imported
/// here from now on. Audited as `exporter_revoke`; the row stays, so the site
/// can say when it stopped trusting the key. An unknown key is refused and
/// audited; revoking a revoked key is a no-op.
pub async fn revoke_exporter(pool: &PgPool, key: &str, reason: &Reason) -> Result<Receipt, Error> {
    exporter_key(key)?;
    let mut intent = intent("exporter_revoke", json!({"exporter_key": key}), reason);
    let (mut tx, at) = begin_operator(pool, &mut intent).await?;
    let previous: Option<String> = sqlx::query_scalar(
        "SELECT status FROM public.tenant_exporters WHERE exporter_key = $1 FOR UPDATE",
    )
    .bind(key)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(status) = previous else {
        return refused(tx, &intent, at, "exporter_not_found").await;
    };
    let changed = status != "revoked";
    if changed {
        sqlx::query(
            "UPDATE public.tenant_exporters SET status = 'revoked', decided_by = $2, \
             decided_at = $3, reason = $4 WHERE exporter_key = $1",
        )
        .bind(key)
        .bind(&intent.actor)
        .bind(crate::db::encode_utc_timestamp(at)?)
        .bind(reason.as_str())
        .execute(&mut *tx)
        .await?;
    }
    exporter_receipt(tx, &intent, at, key, "revoked", Some(status), changed).await
}

/// Audit an exporter act and commit it: `applied` when the status moved to
/// `status`, `noop` (`already_<status>`) when it already held it.
async fn exporter_receipt(
    mut tx: Tx<'_>,
    intent: &Intent,
    at: UtcTimestamp,
    key: &str,
    status: &'static str,
    previous: Option<String>,
    changed: bool,
) -> Result<Receipt, Error> {
    let (outcome, reason) = match (changed, status) {
        (true, "trusted") => ("applied", "trusted"),
        (true, _) => ("applied", "revoked"),
        (false, "trusted") => ("noop", "already_trusted"),
        (false, _) => ("noop", "already_revoked"),
    };
    let audit_id = audit(
        &mut tx,
        intent,
        Outcome {
            grant_id: None,
            boundary_id: None,
            outcome,
            reason,
            evaluation: json!({"database_operator": true, "previous_status": previous}),
            at,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Receipt {
        audit_id,
        result: json!({
            "exporter_key": key,
            "status": status,
            "previous_status": previous,
            "changed": changed,
        }),
    })
}

#[derive(sqlx::FromRow)]
struct Ceiling {
    actions: Vec<String>,
    valid_from: OffsetDateTime,
    expires_at: OffsetDateTime,
    status: String,
}

/// Issue a site grant bound to this exact parent. A subject may be independent
/// of tenant enrollment; only explicit operator issuance conveys site authority.
pub async fn issue_grant(
    pool: &PgPool,
    boundary_id: &str,
    subject: &GrantSubject,
    scope: &Scope,
    reason: &Reason,
) -> Result<Receipt, Error> {
    check_id(boundary_id, "sbd")?;
    let scope = scope.checked()?;
    let id = identifier("sgr");
    let (kind, subject_id) = subject_parts(subject);
    let subject_json = json!({"kind": kind, "id": subject_id});
    let mut intent = intent(
        "grant_issue",
        json!({"grant_id": id, "boundary_id": boundary_id, "subject": subject_json, "scope": scope}),
        reason,
    );
    let (mut tx, at) = begin_operator(pool, &mut intent).await?;
    let ceiling: Option<Ceiling> = sqlx::query_as(
        "SELECT actions, valid_from, expires_at, status FROM public.site_boundaries WHERE boundary_id = $1",
    ).bind(boundary_id).fetch_optional(&mut *tx).await?;
    let Some(ceiling) = ceiling else {
        return refused(tx, &intent, at, "boundary_not_found").await;
    };
    let ceiling_valid_from = crate::db::decode_utc_timestamp(ceiling.valid_from, "valid_from")?;
    let ceiling_expires_at = crate::db::decode_utc_timestamp(ceiling.expires_at, "expires_at")?;
    if ceiling.status != "active" || ceiling_expires_at <= at {
        return refused(tx, &intent, at, "boundary_unavailable").await;
    }
    if scope.expires_at <= at
        || scope.valid_from < ceiling_valid_from
        || scope.expires_at > ceiling_expires_at
        || !scope
            .actions
            .iter()
            .all(|action| ceiling.actions.contains(action))
    {
        return refused(tx, &intent, at, "grant_exceeds_boundary").await;
    }
    sqlx::query(
        "INSERT INTO public.site_grants \
         (grant_id, boundary_id, issued_by, subject_kind, subject_id, actions, valid_from, expires_at, status, reason) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'active',$9)",
    )
    .bind(&id)
    .bind(boundary_id)
    .bind(&intent.actor)
    .bind(kind)
    .bind(subject_id)
    .bind(&scope.actions)
    .bind(scope.database_valid_from()?)
    .bind(scope.database_expires_at()?)
    .bind(reason.as_str())
    .execute(&mut *tx)
    .await?;
    let audit_id = audit(
        &mut tx,
        &intent,
        Outcome {
            grant_id: Some(id.clone()),
            boundary_id: Some(boundary_id.to_owned()),
            outcome: "applied",
            reason: "issued",
            evaluation: json!({"database_operator": true}),
            at,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Receipt {
        audit_id,
        result: json!({"grant_id": id, "boundary_id": boundary_id, "issued_by": intent.actor, "subject": subject_json, "scope": scope, "status": "active"}),
    })
}

#[derive(Clone, Copy)]
enum Kind {
    Grant,
    Boundary,
}

/// A protected operator inventory. Registry inspection is a separate site grant
/// capability; it does not expose these deployment authority or audit records.
#[derive(Debug, Clone, Copy)]
pub enum Collection {
    Boundaries,
    Grants,
    Audit,
    /// The exporters this site trusts or has revoked (`PHASE-8.5.4.4.1`),
    /// paged by key rather than by a time-ordered identifier.
    Exporters,
}

impl Collection {
    fn description(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Boundaries => ("boundaries", "boundary_inspect", "boundary_id"),
            Self::Grants => ("grants", "grant_inspect", "grant_id"),
            Self::Audit => ("audit", "audit_inspect", "audit_id"),
            Self::Exporters => ("exporters", "exporter_inspect", "exporter_key"),
        }
    }

    fn check_cursor(self, before: &str) -> Result<(), Error> {
        match self {
            Self::Boundaries => check_id(before, "sbd"),
            Self::Grants => check_id(before, "sgr"),
            Self::Audit => check_id(before, "sau"),
            Self::Exporters => exporter_key(before),
        }
    }
}

/// Read one bounded page, descending by identifier (newest first for the
/// time-ordered ones, by key for exporters), and commit its attributable
/// inspection. Pages are current views; concurrent changes do not form a
/// repeatable snapshot. New inspection audit records do not extend a
/// descending history walk.
pub async fn inspect(
    pool: &PgPool,
    collection: Collection,
    limit: u16,
    before: Option<&str>,
    reason: &Reason,
) -> Result<Receipt, Error> {
    if !(1..=100).contains(&limit) {
        return Err(Error::InvalidInput("page limit must be between 1 and 100"));
    }
    let (name, action, id_field) = collection.description();
    if let Some(id) = before {
        collection.check_cursor(id)?;
    }
    let mut intent = intent(
        action,
        json!({"collection": name, "limit": limit, "before": before}),
        reason,
    );
    let (mut tx, at) = begin_operator(pool, &mut intent).await?;
    let query = match collection {
        Collection::Boundaries => "SELECT to_jsonb(b) FROM public.site_boundaries b WHERE $1::TEXT IS NULL OR boundary_id < $1 ORDER BY boundary_id DESC LIMIT $2",
        Collection::Grants => "SELECT to_jsonb(g) FROM public.site_grants g WHERE $1::TEXT IS NULL OR grant_id < $1 ORDER BY grant_id DESC LIMIT $2",
        Collection::Audit => "SELECT to_jsonb(a) FROM public.site_audit a WHERE $1::TEXT IS NULL OR audit_id < $1 ORDER BY audit_id DESC LIMIT $2",
        Collection::Exporters => "SELECT to_jsonb(e) FROM public.tenant_exporters e WHERE $1::TEXT IS NULL OR exporter_key < $1 ORDER BY exporter_key DESC LIMIT $2",
    };
    let mut items: Vec<Value> = sqlx::query_scalar(query)
        .bind(before)
        .bind(i64::from(limit) + 1)
        .fetch_all(&mut *tx)
        .await?;
    let next_before = if items.len() > usize::from(limit) {
        items.truncate(usize::from(limit));
        items.last().map(|item| item[id_field].clone())
    } else {
        None
    };
    let audit_id = audit(
        &mut tx,
        &intent,
        Outcome {
            grant_id: None,
            boundary_id: None,
            outcome: "inspected",
            reason: "inspected",
            evaluation: json!({"database_operator": true}),
            at,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Receipt {
        audit_id,
        result: json!({"collection": name, "items": items, "next_before": next_before}),
    })
}

/// Suspension/revocation takes the same serialization guard as registry access.
pub async fn disable_grant(
    pool: &PgPool,
    id: &str,
    operation: Disable,
    reason: &Reason,
) -> Result<Receipt, Error> {
    disable(pool, Kind::Grant, id, operation, reason).await
}

pub async fn disable_boundary(
    pool: &PgPool,
    id: &str,
    operation: Disable,
    reason: &Reason,
) -> Result<Receipt, Error> {
    disable(pool, Kind::Boundary, id, operation, reason).await
}

async fn disable(
    pool: &PgPool,
    kind: Kind,
    id: &str,
    operation: Disable,
    reason: &Reason,
) -> Result<Receipt, Error> {
    check_id(
        id,
        match kind {
            Kind::Grant => "sgr",
            Kind::Boundary => "sbd",
        },
    )?;
    let action = match (kind, operation) {
        (Kind::Grant, Disable::Suspend) => "grant_suspend",
        (Kind::Grant, Disable::Revoke) => "grant_revoke",
        (Kind::Boundary, Disable::Suspend) => "boundary_suspend",
        (Kind::Boundary, Disable::Revoke) => "boundary_revoke",
    };
    let target = match kind {
        Kind::Grant => json!({"grant_id": id}),
        Kind::Boundary => json!({"boundary_id": id}),
    };
    let mut intent = intent(action, target, reason);
    let (mut tx, at) = begin_operator(pool, &mut intent).await?;
    let query = match kind {
        Kind::Grant => "SELECT status, boundary_id FROM public.site_grants WHERE grant_id = $1",
        Kind::Boundary => {
            "SELECT status, boundary_id FROM public.site_boundaries WHERE boundary_id = $1"
        }
    };
    let state: Option<(String, String)> = sqlx::query_as(query)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some((previous, boundary_id)) = state else {
        return refused(tx, &intent, at, "authority_not_found").await;
    };
    let changed = previous != "revoked" && previous != operation.status();
    let status = if changed {
        operation.status()
    } else {
        &previous
    };
    if changed {
        let query = match kind {
            Kind::Grant => "UPDATE public.site_grants SET status = $2 WHERE grant_id = $1",
            Kind::Boundary => {
                "UPDATE public.site_boundaries SET status = $2 WHERE boundary_id = $1"
            }
        };
        sqlx::query(query)
            .bind(id)
            .bind(status)
            .execute(&mut *tx)
            .await?;
    }
    let audit_id = audit(&mut tx, &intent, Outcome {
        grant_id: matches!(kind, Kind::Grant).then(|| id.to_owned()), boundary_id: Some(boundary_id),
        outcome: if changed { "applied" } else { "noop" }, reason: if changed { "disabled" } else { "already_disabled" },
        evaluation: json!({"database_operator": true, "previous_status": previous, "status": status}), at,
    }).await?;
    tx.commit().await?;
    Ok(Receipt {
        audit_id,
        result: json!({"authority_id": id, "status": status, "changed": changed}),
    })
}
