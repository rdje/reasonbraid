//! The universal resource reference (`PHASE-4.1.2`, backlog 31): the §12.1
//! contract, typed at the boundary. The original locator is IMMUTABLE — no
//! verb updates it — and the ADR-011 `sha256:<hex>` scheme validates
//! `expected_digest`. Accepting a reference is NOT a promise the core can
//! resolve it (the explicit-failure doctrine: the resolution is the `.1.3`
//! registry's).
//!
//! **The identity of a reference is the `(original_locator, expected_digest)`
//! PAIR** (`SIGNOFF-REPAIR.11.14.3.2`,
//! `docs/decisions/2026-09-16_a-citation-registers-the-reference-it-names.md`)
//! — the key `migrations/0023_resource_references.sql:21` already declares, and
//! the key a contribution's `EvidenceRef { uri, digest }` already names. The
//! same pair is the REPLAY; a second digest for the same locator is a second
//! reference, because §12.6's live page changes and §12.1 forbids erasing that
//! security-relevant distinction. ⛔ The older `locator_digest_conflict`
//! refusal is retired: it was a §9.8 cross-tenant existence leak (it revealed a
//! pin the caller was never shown) and a cross-tenant denial (the first
//! principal to pin a locator made it uncitable by everyone else, in any form).
//!
//! **What a tenant DECLARES about the reference is that tenant's own**
//! (`SIGNOFF-REPAIR.7.1.4`, `migrations/0111`). The shared row holds the
//! content identity and its provenance; the eight declared attributes live on
//! the tenant's own `reference_registrations` row, beside its credential
//! binding, and the tenant-bound read overlays nothing: it reads that row.

use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

/// One tenant's statement of a shared reference, as [`get_for_tenant`] reads
/// it: the content from `resource_references`, everything the tenant declared
/// and the tenant's own registrant and time from `reference_registrations`.
// The declared half moved off the shared row at `SIGNOFF-REPAIR.7.1.4`
// (`migrations/0111`), as the credential binding did at `.11.14.3.10` (`0069`).
type TenantReferenceRow = (
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
    time::OffsetDateTime,
);

/// The typed §12.1 reference (deny-unknown-fields; the digest is the ADR-011
/// scheme).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ResourceReference {
    pub original_locator: String,
    /// The RESOLVER-SELECTION key §12.2 ranks on — **not** the locator's URI
    /// scheme, and `SIGNOFF-REPAIR.11.14.3.5` measured the difference rather
    /// than inferring it from the name.
    ///
    /// `resolvers::resolve` selects on `resolver_capabilities.schemes @>
    /// [$scheme]`, and two SHIPPED packs pair a non-URI scheme with an
    /// `https://*` locator pattern: `r1-git-fetcher` advertises `["git"]`
    /// (`migrations/0026`) and the R3 browser pack advertises `["web+render"]`.
    /// A Git repository and a rendered page are both reached over HTTPS — the
    /// field is how a caller asks for a CAPABILITY.
    ///
    /// ⛔ So it is NOT validated against the locator, and a leaf that tried
    /// found both packs' own controls refusing. ⚠️ It is validated against
    /// nothing else either: §3.7 says accepting a reference is not a promise the
    /// core can resolve it, so an unknown scheme yields `resource_unresolvable_now`
    /// rather than a registration refusal, deliberately.
    ///
    /// [`scheme_of`] exists for the CITATION path, where a contributor supplies
    /// a bare URI and the reference needs some scheme; that writer derives one
    /// and this one is told.
    pub scheme: String,
    #[serde(default)]
    pub media_type_hint: Option<String>,
    /// `sha256:<64-hex>` — anything else is a typed refusal.
    #[serde(default)]
    pub expected_digest: Option<String>,
    #[serde(default)]
    pub fragment_or_selector: Option<String>,
    /// Opaque; never a secret. Stored on the TENANT's registration, never on the
    /// shared reference row (`SIGNOFF-REPAIR.11.14.3.10`), and the first field
    /// to move there: every declared field followed it at `.7.1.4`.
    ///
    /// ⛔ It SELECTS a credential: the R5 arm hands it to `broker.resolve` and
    /// the result attaches to the acquisition. That is an ACCESS decision, and
    /// this row's identity is `UNIQUE (original_locator, expected_digest)` —
    /// pure CONTENT. While the two lived together, a second tenant replaying the
    /// pair inherited the first tenant's binding and drove an authenticated
    /// acquisition with a credential it never named, which is the confused
    /// deputy ROADMAP §16.3 invariant 5 forbids.
    ///
    /// ⭐ So it is carried on the wire, written to the TENANT's own
    /// `reference_registrations` row, and read back from there by
    /// [`get_for_tenant`]. The shared row has no column to hold one, which is
    /// the structural form of the guarantee (`migrations/0069`).
    #[serde(default)]
    pub credential_binding_ref: Option<String>,
    #[serde(default)]
    pub owning_node_or_capability: Option<String>,
    /// Defaults to `network` — the value `migrations/0023` declares as this
    /// column's `NOT NULL DEFAULT` (`SIGNOFF-REPAIR.11.14.3.5`).
    ///
    /// ⛔ A bare `#[serde(default)]` here was `String::default()`, the EMPTY
    /// STRING, and `submit` binds the field explicitly — so the schema's own
    /// default never applied and every reference submitted without the field
    /// held `''`. The citation path already wrote the declared value, so the two
    /// writers produced different rows for the same omission.
    #[serde(default = "network_scope")]
    pub visibility_scope: String,
    #[serde(default)]
    pub purpose: Option<String>,
    #[serde(default)]
    pub retention_class: Option<String>,
    /// Defaults to `low` — `migrations/0023`'s declared default, for the reason
    /// above. ⚠️ That is the PERMISSIVE direction, and it is adopted because the
    /// migration already recorded it and the citation path already writes it,
    /// not because it was chosen here. §12.2's risk filter does not exist yet;
    /// when it is built it owns whether `low` may be a default at all.
    #[serde(default = "low_risk")]
    pub risk_class: String,
}

fn network_scope() -> String {
    "network".to_owned()
}

fn low_risk() -> String {
    "low".to_owned()
}

impl ResourceReference {
    /// The ADR-011 digest validation: `sha256:<64 lowercase hex>` or absent.
    pub fn digest_error(&self) -> Option<&'static str> {
        match &self.expected_digest {
            None => None,
            Some(digest) => match digest.strip_prefix("sha256:") {
                None => Some("the expected digest must be `sha256:<64 hex>` (ADR-011)"),
                Some(rest) if rest.len() == 64 && rest.chars().all(|c| c.is_ascii_hexdigit()) => {
                    None
                }
                Some(_) => Some("the expected digest must be `sha256:<64 hex>` (ADR-011)"),
            },
        }
    }
}

/// The URI's scheme, per RFC 3986 §3.1: `ALPHA *( ALPHA / DIGIT / "+" / "-" /
/// "." )` terminated by `:`. Returned VERBATIM — §12.1 keeps canonicalization
/// separate and scheme-specific, so nothing is lower-cased here.
///
/// A contribution cites evidence as a bare URI (`SIGNOFF-REPAIR.11.14.3.2`),
/// and the §12.1 reference it registers needs a scheme. Deriving it from the
/// locator is what gives that writer one at all.
///
/// ⛔ This is NOT a validator for `POST /v1/resources`'s declared `scheme`, and
/// `SIGNOFF-REPAIR.11.14.3.5` established that by measurement: that field is the
/// resolver-selection key, whose vocabulary includes `git` and `web+render` for
/// `https://` locators. A citation has no way to ask for a capability, so
/// deriving the URI scheme is the only thing it CAN do — which is a property of
/// that writer, not a rule about the field.
pub fn scheme_of(uri: &str) -> Option<&str> {
    let (scheme, _) = uri.split_once(':')?;
    let mut characters = scheme.chars();
    if !characters.next()?.is_ascii_alphabetic() {
        return None;
    }
    if !characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return None;
    }
    Some(scheme)
}

/// The submission outcome: the pair's `resource_id` (one row per `(locator,
/// digest)`, whoever cited it), and whether THIS tenant had already registered
/// it.
///
/// ⛔ `replayed` is the TENANT's history with the pair, never the shared row's
/// (`SIGNOFF-REPAIR.7.1.4.1`). It used to report whether the row existed, so a
/// tenant's first citation of a URL told it that another tenant had cited the
/// same URL: the cross-tenant existence confirmation §9.8 forbids.
/// `migrations/0067` recorded that as a limit that could not be closed, because
/// the same pair must return the same id. The id still is the same; what it
/// cannot be is a report on anyone else. The migration's comment is left as
/// written, because an applied migration is immutable.
#[derive(Debug, Clone, Serialize)]
pub struct SubmitOutcome {
    pub resource_id: String,
    pub replayed: bool,
}

/// Who registered a reference — the tenant the DETAIL READ is bound to, plus
/// the actor handle recorded for the audit trail (`SIGNOFF-REPAIR.11.14.3.4`).
///
/// ⭐ A registration is a SET rather than a column, for the reason
/// `migrations/0067` records: `UNIQUE (original_locator, expected_digest)` makes
/// one row serve every tenant that names the pair, so the tenant belongs to the
/// disclosure DECISION rather than to the row. This is [`crate::snapshots::Citer`]'s
/// shape, applied to the other content-addressed table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registrant {
    /// The registering tenant — the detail read compares against this.
    pub tenant_id: String,
    /// The actor handle that registered it. An audit breadcrumb; the
    /// disclosure decision is the TENANT's.
    pub principal: String,
    /// The credential binding THIS tenant declares for the reference
    /// (`SIGNOFF-REPAIR.11.14.3.10`). It rides the registrant rather than the
    /// reference because it is a per-tenant ACCESS decision about a shared row,
    /// and every construction site must therefore state it — a credential
    /// selector is not a field to inherit by forgetting.
    pub credential_binding_ref: Option<String>,
}

/// The reference store's refusals — every one names its reason.
// Only `Debug` derives: the storage variant carries the original SQLx error so
// it survives to `std::error::Error::source`, and that error is neither `Clone`
// nor `Eq`. This matches the `AssessmentError` contract from `.11.14.3.1`.
#[derive(Debug)]
#[non_exhaustive]
pub enum ReferenceError {
    /// The digest is outside the ADR-011 scheme.
    InvalidDigest(&'static str),
    /// The store itself failed. A database fault does not prove anything about
    /// the caller's input and must never be reported as though it did
    /// (`SIGNOFF-REPAIR.7.4.2`).
    Storage(sqlx::Error),
}

impl std::fmt::Display for ReferenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(_) => write!(f, "the reference store is unavailable"),
            Self::InvalidDigest(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for ReferenceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(cause) => Some(cause),
            Self::InvalidDigest(_) => None,
        }
    }
}

/// Submit the reference (the caller is the enrolled principal; the handler
/// passes the actor handle).
///
/// The replay is keyed on the `(original_locator, expected_digest)` pair, which
/// is the table's own unique key — `NULLS NOT DISTINCT` since
/// `migrations/0065`, so an unpinned citation replays too rather than inserting
/// a second unpinned row. A concurrent insert of the same pair loses the
/// insert's `ON CONFLICT`, which IS the replay observed from the other side:
/// the row the winner wrote is re-read and returned rather than reported as a
/// fault.
///
/// Generic over the executor for the same reason [`crate::claims::submit`] is:
/// a contribution's citation registers its reference inside the thread's own
/// transaction, so the contribution event and the reference row commit together
/// or not at all (`SIGNOFF-REPAIR.11.14.3.2`).
pub async fn submit<'e, E>(
    mut executor: E,
    reference: &ResourceReference,
    submitted_by: &str,
    registrant: &Registrant,
) -> Result<SubmitOutcome, ReferenceError>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    if let Some(reason) = reference.digest_error() {
        return Err(ReferenceError::InvalidDigest(reason));
    }
    // `IS NOT DISTINCT FROM` rather than `=`, because the unpinned reference's
    // digest is NULL and `NULL = NULL` is unknown. The `::text` cast is not
    // decoration: a bare parameter under this operator gives the planner nothing
    // to infer the type from.
    const FIND_PAIR: &str = "SELECT resource_id FROM resource_references \
         WHERE original_locator = $1 AND expected_digest IS NOT DISTINCT FROM $2::text \
         LIMIT 1";
    let existing: Option<String> = sqlx::query_scalar(FIND_PAIR)
        .bind(&reference.original_locator)
        .bind(&reference.expected_digest)
        .fetch_optional(&mut *executor)
        .await
        .map_err(ReferenceError::Storage)?;
    if let Some(resource_id) = existing {
        let replayed =
            record_registration(&mut *executor, &resource_id, reference, registrant).await?;
        return Ok(SubmitOutcome {
            resource_id,
            replayed,
        });
    }

    // ⛔ `ON CONFLICT DO NOTHING` rather than a caught unique violation: this
    // runs inside the caller's transaction (a contribution registers its
    // citations there), and a raised violation would abort that transaction,
    // so the re-read after it could never run.
    //
    // ⭐ The shared row takes the CONTENT only (`SIGNOFF-REPAIR.7.1.4`): what
    // this caller declares about the URL is its tenant's statement, written by
    // `record_registration` on this path and on both replay paths alike.
    let inserted: Option<String> = sqlx::query_scalar(
        "INSERT INTO resource_references \
         (resource_id, original_locator, expected_digest, submitted_by) \
         VALUES ('res_' || gen_random_uuid()::text, $1, $2, $3) \
         ON CONFLICT (original_locator, expected_digest) DO NOTHING \
         RETURNING resource_id",
    )
    .bind(&reference.original_locator)
    .bind(&reference.expected_digest)
    .bind(submitted_by)
    .fetch_optional(&mut *executor)
    .await
    .map_err(ReferenceError::Storage)?;
    if let Some(resource_id) = inserted {
        let replayed =
            record_registration(&mut *executor, &resource_id, reference, registrant).await?;
        return Ok(SubmitOutcome {
            resource_id,
            replayed,
        });
    }
    // The pre-check and the insert are not atomic, so two callers can both pass
    // it. The index settles the race, and losing it means the other caller
    // wrote exactly the row this one wanted: the replay.
    let resource_id: String = sqlx::query_scalar(FIND_PAIR)
        .bind(&reference.original_locator)
        .bind(&reference.expected_digest)
        .fetch_one(&mut *executor)
        .await
        .map_err(ReferenceError::Storage)?;
    let replayed = record_registration(&mut *executor, &resource_id, reference, registrant).await?;
    Ok(SubmitOutcome {
        resource_id,
        replayed,
    })
}

/// Record one registration — idempotent, so a re-registration by the same
/// tenant keeps the original time and actor. Returns whether this tenant had
/// ALREADY registered the pair, which is what `SubmitOutcome::replayed` reports.
///
/// ⛔ Written on the REPLAY as well as on the insert. Without that, the first
/// tenant to name a pair would own the row's read for ever and every other
/// tenant citing the same URL would be refused its own reference — the
/// cross-tenant denial `SIGNOFF-REPAIR.11.14.3.2` retired `locator_digest_conflict`
/// to remove, reintroduced one layer down.
async fn record_registration<'e, E>(
    mut executor: E,
    resource_id: &str,
    reference: &ResourceReference,
    registrant: &Registrant,
) -> Result<bool, ReferenceError>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    // ⚠️ The audit columns are written once and the statement every time, and
    // the asymmetry is the point. `registered_at`/`registered_by` record WHEN and
    // BY WHOM this tenant first registered — a re-registration must not rewrite
    // history. The binding and the declared attributes are not history: they
    // are this tenant's CURRENT statement, and a submission is the complete
    // statement of a reference (the rule `SIGNOFF-REPAIR.11.14.3.5` settled), so
    // re-submitting without a field clears it. Any other rule makes a credential
    // selector impossible to withdraw.
    //
    // ⛔ Every declared attribute is written HERE, on the insert and on the
    // replay alike (`SIGNOFF-REPAIR.7.1.4`). While they lived on the shared row,
    // the first tenant to cite a URL chose the scheme every tenant's citation
    // of it resolved by, and a later tenant's own statement was discarded.
    //
    // ⭐ Two statements rather than one upsert, because the caller needs to know
    // WHICH happened: `replayed` is whether this tenant had already registered
    // the pair (`SIGNOFF-REPAIR.7.1.4.1`), and `ON CONFLICT DO UPDATE` reports
    // an insert and an update alike. `DO NOTHING` waits for a concurrent
    // registration by the same tenant to commit and then finds its row, so two
    // racing first registrations answer one `false` and one `true`, as the
    // sequential pair would.
    let inserted: Option<String> = sqlx::query_scalar(
        "INSERT INTO reference_registrations \
         (resource_id, tenant_id, registered_by, credential_binding_ref, \
          scheme, media_type_hint, fragment_or_selector, owning_node_or_capability, \
          visibility_scope, purpose, retention_class, risk_class) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
         ON CONFLICT (resource_id, tenant_id) DO NOTHING \
         RETURNING resource_id",
    )
    .bind(resource_id)
    .bind(&registrant.tenant_id)
    .bind(&registrant.principal)
    .bind(&registrant.credential_binding_ref)
    .bind(&reference.scheme)
    .bind(&reference.media_type_hint)
    .bind(&reference.fragment_or_selector)
    .bind(&reference.owning_node_or_capability)
    .bind(&reference.visibility_scope)
    .bind(&reference.purpose)
    .bind(&reference.retention_class)
    .bind(&reference.risk_class)
    .fetch_optional(&mut *executor)
    .await
    .map_err(ReferenceError::Storage)?;
    if inserted.is_some() {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE reference_registrations \
         SET credential_binding_ref = $3, scheme = $4, media_type_hint = $5, \
             fragment_or_selector = $6, owning_node_or_capability = $7, \
             visibility_scope = $8, purpose = $9, retention_class = $10, risk_class = $11 \
         WHERE resource_id = $1 AND tenant_id = $2",
    )
    .bind(resource_id)
    .bind(&registrant.tenant_id)
    .bind(&registrant.credential_binding_ref)
    .bind(&reference.scheme)
    .bind(&reference.media_type_hint)
    .bind(&reference.fragment_or_selector)
    .bind(&reference.owning_node_or_capability)
    .bind(&reference.visibility_scope)
    .bind(&reference.purpose)
    .bind(&reference.retention_class)
    .bind(&reference.risk_class)
    .execute(&mut *executor)
    .await
    .map_err(ReferenceError::Storage)?;
    Ok(true)
}

/// Read one reference for a tenant that REGISTERED it — the detail read's gate
/// (`SIGNOFF-REPAIR.11.14.3.4`).
///
/// ⛔ There is deliberately no unbound read in this module, and since
/// `SIGNOFF-REPAIR.7.1.4` there is nothing an unbound read could return but the
/// locator and the digest: every declared field is the registering tenant's. A
/// caller cannot ask for a reference without naming the tenant the answer is
/// for, which is the property `crate::snapshots` already holds for the row this
/// one points at.
pub async fn get_for_tenant(
    pool: &PgPool,
    resource_id: &str,
    tenant_id: &str,
) -> Result<Option<(String, ResourceReference, String, UtcTimestamp)>, sqlx::Error> {
    // ⭐ ONE statement, and the registration is both the gate and the answer.
    // Everything the tenant declared, its binding, its registrant and its time
    // come from ITS registration; only the content comes from the shared row.
    // There is no second read to disagree with the first, and no path through
    // which another tenant's statement could be read (`SIGNOFF-REPAIR.7.1.4`).
    //
    // ⚠️ `submitted_by` and `created_at` are therefore the READING tenant's
    // `registered_by` and `registered_at`. The shared row's own `submitted_by`
    // names the first citer, whoever that was, and a second tenant's read showed
    // it: the same first-writer defect, seen from the read.
    let row: Option<TenantReferenceRow> = sqlx::query_as(
        "SELECT r.resource_id, r.original_locator, r.expected_digest, \
                g.scheme, g.media_type_hint, g.fragment_or_selector, \
                g.credential_binding_ref, g.owning_node_or_capability, \
                g.visibility_scope, g.purpose, g.retention_class, g.risk_class, \
                g.registered_by, g.registered_at \
         FROM reference_registrations g \
         JOIN resource_references r ON r.resource_id = g.resource_id \
         WHERE g.resource_id = $1 AND g.tenant_id = $2",
    )
    .bind(resource_id)
    .bind(tenant_id)
    .fetch_optional(pool)
    .await?;
    row.map(
        |(
            resource_id,
            original_locator,
            expected_digest,
            scheme,
            media_type_hint,
            fragment_or_selector,
            credential_binding_ref,
            owning_node_or_capability,
            visibility_scope,
            purpose,
            retention_class,
            risk_class,
            registered_by,
            registered_at,
        )| {
            Ok((
                resource_id,
                ResourceReference {
                    original_locator,
                    scheme,
                    media_type_hint,
                    expected_digest,
                    fragment_or_selector,
                    credential_binding_ref,
                    owning_node_or_capability,
                    visibility_scope,
                    purpose,
                    retention_class,
                    risk_class,
                },
                registered_by,
                crate::db::decode_utc_timestamp(registered_at, "registered_at")?,
            ))
        },
    )
    .transpose()
}

/// The `submitted_by` handle for a principal id, in the SAME shape
/// `api::submit_resource` writes ([`reasonbraid_core::actor_handle_for_subject`])
/// — so the column stays ONE namespace whichever writer filled it
/// (`SIGNOFF-REPAIR.11.14.3.2`).
///
/// ⚠️ The handle is a one-way `Uuid::new_v5` that joins to no identity table,
/// and the locator replay leaves it naming the FIRST citer whatever happens
/// afterwards — both measured by
/// `docs/decisions/2026-09-16_evidence-is-shared-the-read-is-tenant-bound.md`.
/// It is an audit breadcrumb, never an authorization input. An id that parses
/// as neither principal shape is recorded verbatim rather than dropped; the
/// HTTP layer has already refused one before a command reaches the domain.
pub fn actor_handle(principal: &str) -> String {
    if let Ok(human) = principal.parse::<reasonbraid_core::HumanPrincipalId>() {
        return reasonbraid_core::actor_handle_for_subject(&reasonbraid_core::GrantSubject::Human(
            human,
        ))
        .to_string();
    }
    if let Ok(role) = principal.parse::<reasonbraid_core::AgentRoleId>() {
        return reasonbraid_core::actor_handle_for_subject(&reasonbraid_core::GrantSubject::Role(
            role,
        ))
        .to_string();
    }
    principal.to_owned()
}
