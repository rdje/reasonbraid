//! The evidence snapshot store (PHASE-4.6.1, ROADMAP §12.6 + §12.9): the
//! typed submission surface the `.2`–`.5` receipts land in, the
//! content-addressed object store (the raw bytes persist UNDER their
//! ADR-011 digest — identical bytes = one object), and the tombstone rule
//! (the deletion records the reason and the time — never a silent
//! disappearance).
//!
//! A snapshot names the SAME `original_locator` as the reference it is filed
//! against (`SIGNOFF-REPAIR.11.14.3.13`) — it is an acquisition OF that
//! reference, so the two cannot disagree. `final_locator` stays free, because a
//! redirect legitimately ends somewhere else.
//!
//! A snapshot is filed against a reference THIS TENANT REGISTERED
//! (`SIGNOFF-REPAIR.11.14.3.11`). A reference it did not register answers the
//! same `ReferenceMissing` an absent id gets, so the write surface stops being
//! an existence oracle over `res_…` ids — the binding the READ surfaces already
//! carry.
//!
//! A reference's `expected_digest` is ENFORCED here since
//! `SIGNOFF-REPAIR.11.14.3.6`: a pinned reference accepts only the bytes it
//! names, while an unpinned one still holds every version §12.6's changing page
//! produces. The two compose because `.11.14.3.2` made `(locator, digest)` the
//! reference's identity, so a changed page is a SECOND reference.
//!
//! The row is SHARED and the read is TENANT-BOUND (`SIGNOFF-REPAIR.11.14.1`,
//! `docs/decisions/2026-09-16_evidence-is-shared-the-read-is-tenant-bound.md`).
//! Content-addressing makes one row serve every tenant that cites the same
//! bytes, so ROADMAP §16.8's tenant is carried by the disclosure DECISION
//! rather than by a column: `evidence_citations` records which tenants cited
//! a snapshot, `submit` writes that citation on the fresh insert AND on the
//! replay, and every read surface here is bound to it. There is deliberately
//! no unbound read in this module — a caller cannot ask for a snapshot
//! without naming the tenant the answer is for.

use reasonbraid_core::{InvalidUtcTimestamp, UtcTimestamp};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use std::time::Duration;
use time::OffsetDateTime;

/// The typed snapshot submission (the receipts' common facts + the bytes).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SnapshotSubmission {
    pub reference_id: String,
    pub original_locator: String,
    pub final_locator: String,
    pub resolver_id: String,
    pub resolver_version: String,
    #[serde(default)]
    pub network_class: String,
    #[serde(default)]
    pub auth_class: String,
    #[serde(default)]
    pub provider_receipt: serde_json::Value,
    #[serde(default)]
    pub immutable_source_version: Option<String>,
    pub raw_digest: String,
    pub byte_length: i64,
    pub media_type: String,
    #[serde(default = "default_storage")]
    pub storage_class: String,
    #[serde(default = "default_storage")]
    pub retention_class: String,
    #[serde(default)]
    pub extraction_version: Option<String>,
    #[serde(default = "default_storage")]
    pub quarantine_status: String,
    #[serde(default)]
    pub redactions: serde_json::Value,
    #[serde(default)]
    pub disclosure_policy: serde_json::Value,
    /// The license metadata (the §12.6 record).
    #[serde(default)]
    pub license: Option<String>,
    /// The freshness horizon (the §12.9 staleness surface): THIS tenant's
    /// decision about when to re-acquire, recorded on its citation rather than
    /// on the shared row (`SIGNOFF-REPAIR.7.4.9`). A re-acquisition replaces it.
    #[serde(default)]
    pub fresh_until: Option<UtcTimestamp>,
}

fn default_storage() -> String {
    "standard".to_owned()
}

/// The storage class whose snapshot holds NO bytes here and carries a
/// verifiable external archival reference instead (§12.9's second
/// alternative; `SIGNOFF-REPAIR.11.24.1.3.2`).
///
/// ⛔ Spelled once. `migrations/0080`'s CHECK and its partial unique index
/// both key on this literal, and a second spelling in the writer would pass
/// the compiler and fail the constraint at runtime.
pub const EXTERNAL_REFERENCE: &str = "external-reference";

/// The submission for evidence this store does not hold the bytes of
/// (`SIGNOFF-REPAIR.11.24.1.3.2`).
///
/// ⭐ **The class is NOT a field.** `SnapshotSubmission` lets a caller choose
/// `storage_class`, and letting this one do the same would make it possible to
/// declare a shape the row's CHECK then refuses — a 500 for what is really a
/// caller error. Here the surface IS the class, so the two cannot disagree.
///
/// ⛔ **`immutable_source_version` is REQUIRED and is not an `Option`.** It is
/// this class's identity — `(reference_id, immutable_source_version)` is what
/// `migrations/0080`'s partial unique index replays on, because `raw_digest`,
/// the inline class's replay key, is `NULL` here and `= NULL` never matches. A
/// submission that could omit it would be a submission with no identity.
///
/// ⚠️ **There is deliberately no `byte_length`.** The row's is `0` for this
/// class, pinned by the CHECK, and it says *this store holds no bytes* rather
/// than *the artefact is empty*. The artefact's own measured size belongs in
/// `provider_receipt`, where §12.6 puts the provider receipts.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExternalSnapshotSubmission {
    pub reference_id: String,
    pub original_locator: String,
    pub final_locator: String,
    pub resolver_id: String,
    pub resolver_version: String,
    pub network_class: String,
    pub auth_class: String,
    /// §12.6's *HTTP/Git/provider receipts* — the record of THIS acquisition,
    /// including whatever it measured that the identity deliberately excludes.
    pub provider_receipt: serde_json::Value,
    /// §12.6's *immutable source version*, and this class's identity.
    pub immutable_source_version: String,
    /// §12.9's *verifiable external archival reference*: enough to re-acquire
    /// the artefact and check that what comes back is the same thing.
    pub external_reference: serde_json::Value,
    pub media_type: String,
    pub retention_class: String,
}

/// Who cited a snapshot: the tenant whose evidence reads will show the row,
/// and the actor handle that asked for the acquisition.
///
/// This is the §16.8 authorization input the evidence chain was missing. It
/// is a citation and not an owner: the same row is legitimately cited by
/// several tenants, because `resource_references` is UNIQUE on
/// `(original_locator, expected_digest)` and `snapshot_objects` is keyed by
/// digest alone — two tenants acquiring the same bytes share one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citer {
    /// The citing tenant — the read surfaces compare against this.
    pub tenant_id: String,
    /// The actor handle that asked (recorded for the audit trail; the
    /// disclosure decision is the TENANT's).
    pub principal: String,
}

impl SnapshotSubmission {
    /// The ADR-011 digest validation (the same scheme the receipts use).
    pub fn digest_error(&self) -> Option<&'static str> {
        crate::resources::ResourceReference {
            original_locator: String::new(),
            scheme: "https".to_owned(),
            media_type_hint: None,
            expected_digest: Some(self.raw_digest.clone()),
            fragment_or_selector: None,
            credential_binding_ref: None,
            owning_node_or_capability: None,
            visibility_scope: "tenant".to_owned(),
            purpose: None,
            retention_class: None,
            risk_class: "standard".to_owned(),
        }
        .digest_error()
    }
}

/// The submission outcome: the snapshot id, or the typed replay.
#[derive(Debug, Clone, Serialize)]
pub struct SnapshotOutcome {
    pub snapshot_id: String,
    pub replay: bool,
}

/// The stored snapshot (the read surface — the tombstone state rides the
/// same row: `deleted_at`/`deletion_reason`).
#[derive(Debug, Clone, Serialize)]
pub struct StoredSnapshot {
    pub snapshot_id: String,
    pub reference_id: String,
    pub original_locator: String,
    pub final_locator: String,
    pub retrieved_at: UtcTimestamp,
    pub resolver_id: String,
    pub resolver_version: String,
    pub network_class: String,
    pub auth_class: String,
    pub provider_receipt: serde_json::Value,
    pub immutable_source_version: Option<String>,
    /// `None` for an `external-reference` snapshot, which holds no bytes here
    /// (`migrations/0080`). A reader that wants the artefact's bytes must
    /// branch on this rather than assume them — that is the whole point of
    /// making the column nullable instead of storing a stand-in under it.
    pub raw_digest: Option<String>,
    /// The verifiable external archival reference (§12.9's second
    /// alternative), and `None` for an inline snapshot. The CHECK in
    /// `migrations/0080` keeps the two mutually exclusive.
    pub external_reference: Option<serde_json::Value>,
    pub byte_length: i64,
    pub media_type: String,
    pub storage_class: String,
    pub retention_class: String,
    pub extraction_version: Option<String>,
    pub quarantine_status: String,
    pub redactions: serde_json::Value,
    pub disclosure_policy: serde_json::Value,
    pub deleted_at: Option<UtcTimestamp>,
    pub deletion_reason: Option<String>,
    pub license: Option<String>,
    pub fresh_until: Option<UtcTimestamp>,
    pub refreshed_at: Option<UtcTimestamp>,
}

/// The snapshot's error — every refusal names its reason.
// Only `Debug` derives: the storage variant carries the original SQLx error
// so it survives to `std::error::Error::source`, and that error is neither
// `Clone` nor `Eq`. This matches the `GrantCreateError` contract from `.3.3.4.3.1`.
#[derive(Debug)]
#[non_exhaustive]
pub enum SnapshotError {
    InvalidDigest(&'static str),
    ReferenceMissing,
    DigestMismatch {
        declared: String,
        actual: String,
    },
    /// The declared `byte_length` is not the bytes' length
    /// (`SIGNOFF-REPAIR.11.41`). It used to be stored as declared beside a
    /// digest that WAS verified, and a later true declaration replayed onto
    /// the wrong row rather than correcting it.
    LengthMismatch {
        declared: i64,
        actual: usize,
    },
    /// The `retention_class` is none of the three the sweep knows
    /// (`SIGNOFF-REPAIR.11.53`). Any string used to be stored, and one the
    /// sweep did not match was kept for ever, while `evidence.md` says a
    /// snapshot expires by its class.
    UnknownRetentionClass(String),
    /// The submission names a different `original_locator` from the reference
    /// it is filed against (`SIGNOFF-REPAIR.11.14.3.13`).
    ///
    /// Both values are carried: this check runs AFTER the registration
    /// predicate, so the caller has already proved it registered the reference
    /// and may read that locator — quoting it discloses nothing it does not
    /// hold, and the diagnosis is worth more than the symmetry.
    LocatorMismatch {
        submitted: String,
        reference: String,
    },
    /// The reference declares an `expected_digest` and these bytes are not it
    /// (`SIGNOFF-REPAIR.11.14.3.6`).
    ///
    /// ⛔ Neither digest is carried. The caller already holds the ACTUAL one —
    /// it hashed the bytes it sent — and the PINNED one belongs to a reference
    /// this route does not check the caller may read, so quoting it would make
    /// the refusal an oracle over a `res_…` id. The message says what to do
    /// instead, which is the part a legitimate caller does not already have.
    PinMismatch,
    /// The reference is PINNED to a byte digest and this acquisition holds no
    /// bytes (`SIGNOFF-REPAIR.11.24.1.3.2`).
    ///
    /// A pin says *these exact bytes, this row*. An `external-reference`
    /// snapshot can never satisfy it — not because the check is hard, but
    /// because there is nothing here to compare. Refusing by name beats
    /// filing a snapshot that quietly escapes the constraint its own
    /// reference declares.
    PinnedReferenceHoldsNoBytes,
    /// The INLINE surface was handed the external class
    /// (`SIGNOFF-REPAIR.11.24.1.3.2`). `submit` writes bytes under a digest,
    /// which is exactly the shape `migrations/0080`'s CHECK forbids for that
    /// class; refusing here turns a constraint violation reported as a store
    /// fault into the caller error it actually is.
    StorageClassNotInline,
    /// The store itself failed. A database fault does not prove anything
    /// about the caller's input, and must never be reported as though it did.
    Storage(sqlx::Error),
}

impl std::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(_) => write!(f, "the evidence store is unavailable"),
            Self::InvalidDigest(reason) => write!(f, "the raw digest is invalid: {reason}"),
            Self::PinnedReferenceHoldsNoBytes => write!(
                f,
                "the reference pins an expected digest and this acquisition is stored by \
                 external reference — register an unpinned reference for it"
            ),
            Self::StorageClassNotInline => write!(
                f,
                "`{EXTERNAL_REFERENCE}` is not an inline storage class — a snapshot in it \
                 holds no bytes and is written through the external surface"
            ),
            // ⛔ One sentence for two cases — absent, and registered by someone
            // else — because separating them is the oracle
            // (`SIGNOFF-REPAIR.11.14.3.11`).
            Self::ReferenceMissing => write!(
                f,
                "the reference does not exist, or this tenant did not register it"
            ),
            Self::DigestMismatch { declared, actual } => write!(
                f,
                "the bytes hash to `{actual}`, not the declared `{declared}`"
            ),
            Self::LengthMismatch { declared, actual } => write!(
                f,
                "the bytes are {actual} bytes long, not the declared byte_length {declared}"
            ),
            Self::UnknownRetentionClass(got) => write!(
                f,
                "retention_class must be one of {}; got `{got}`",
                RETENTION_CLASSES.join(", ")
            ),
            Self::LocatorMismatch {
                submitted,
                reference,
            } => write!(
                f,
                "this snapshot names `{submitted}` and its reference names \
                 `{reference}` — a snapshot is an acquisition OF its reference, \
                 so the two cannot disagree (`final_locator` is where a redirect \
                 ended and is free)"
            ),
            Self::PinMismatch => write!(
                f,
                "the bytes do not match the digest this reference is pinned to — \
                 a page that changed is a SECOND reference (§12.6), so register \
                 the locator at the new digest and acquire against that"
            ),
        }
    }
}

impl std::error::Error for SnapshotError {}

/// Submit a snapshot: the bytes MUST hash to the declared digest (the
/// content-addressing is verified, not trusted); the same reference +
/// digest is the REPLAY (the same id). The object store upserts the bytes.
///
/// The citation is recorded on BOTH outcomes. A replay is a genuine second
/// acquisition by this tenant, and it is the only record that the shared row
/// belongs on that tenant's read surfaces — skipping it there would hide a
/// row from one of its own authors, which is the trap `SIGNOFF-REPAIR.6.1.5`
/// names and the reason a read-side predicate alone was rejected.
///
/// The object, snapshot and citation writes share one transaction. A replay
/// commits its refresh timestamp with the citing tenant's updated horizon.
pub async fn submit(
    pool: &PgPool,
    submission: &SnapshotSubmission,
    bytes: &[u8],
    retrieved_at: UtcTimestamp,
    citer: &Citer,
) -> Result<SnapshotOutcome, SnapshotError> {
    // ⛔ The inline surface refuses the external class BY NAME rather than
    // letting `migrations/0080`'s CHECK reject the row: this function's whole
    // contract is "bytes, under their digest", which that class forbids, and a
    // constraint violation would surface as `Storage` — a store fault reported
    // for what is a caller error (`SIGNOFF-REPAIR.11.24.1.3.2`).
    if submission.storage_class == EXTERNAL_REFERENCE {
        return Err(SnapshotError::StorageClassNotInline);
    }
    if let Some(reason) = submission.digest_error() {
        return Err(SnapshotError::InvalidDigest(reason));
    }
    let actual = crate::fetcher::digest_sha256_hex(bytes);
    if actual != submission.raw_digest {
        return Err(SnapshotError::DigestMismatch {
            declared: submission.raw_digest.clone(),
            actual,
        });
    }
    if !RETENTION_CLASSES.contains(&submission.retention_class.as_str()) {
        return Err(SnapshotError::UnknownRetentionClass(
            submission.retention_class.clone(),
        ));
    }
    if usize::try_from(submission.byte_length).ok() != Some(bytes.len()) {
        return Err(SnapshotError::LengthMismatch {
            declared: submission.byte_length,
            actual: bytes.len(),
        });
    }
    // The reference must exist and this tenant must have registered it. The
    // locked lookup returns the pin for the digest check and serializes writers
    // for this reference before they check for an existing live snapshot.
    //
    // ⛔ The registration predicate is in the SAME statement as the lookup
    // (`SIGNOFF-REPAIR.11.14.3.11`), so a reference the caller did not register
    // is indistinguishable from one that does not exist — both are
    // `ReferenceMissing`, and no new error exists for the distinction to leak
    // through. Before it, `POST /v1/snapshots` admitted on enrolment alone and a
    // caller holding a `res_…` id could tell the two apart.
    //
    // ⛔ And the pin (`SIGNOFF-REPAIR.11.14.3.6`): before it, the lookup asked
    // `EXISTS` and the §12.1 field a caller supplied to say "these are the bytes
    // I expect" constrained nothing — a reference pinned to one digest accepted
    // a snapshot of entirely different bytes.
    let mut tx = crate::db::begin(pool)
        .await
        .map_err(SnapshotError::Storage)?;
    let (pin, reference_locator): (Option<String>, String) = sqlx::query_as(
        "SELECT r.expected_digest, r.original_locator FROM resource_references r \
         WHERE r.resource_id = $1 AND EXISTS ( \
             SELECT 1 FROM reference_registrations g \
             WHERE g.resource_id = r.resource_id AND g.tenant_id = $2 \
         ) FOR NO KEY UPDATE",
    )
    .bind(&submission.reference_id)
    .bind(&citer.tenant_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(SnapshotError::Storage)?
    .ok_or(SnapshotError::ReferenceMissing)?;
    // ⛔ A snapshot is an acquisition OF its reference, so it cannot name a
    // different document (`SIGNOFF-REPAIR.11.14.3.13`). The comparison is BYTE
    // equality on purpose: §12.1 keeps the original locator immutable and
    // canonicalization separate and scheme-specific, so normalising either side
    // here would BE a canonicalization decision rather than a check. Refusing a
    // disagreement erases nothing.
    //
    // ⚠️ `final_locator` is deliberately untouched — a redirect legitimately
    // ends somewhere else, which is why the receipt records both.
    if submission.original_locator != reference_locator {
        return Err(SnapshotError::LocatorMismatch {
            submitted: submission.original_locator.clone(),
            reference: reference_locator,
        });
    }
    // ⭐ An UNPINNED reference is unaffected, and that is the whole shape of the
    // rule rather than an exemption. `evidence_snapshots` replays on
    // `(reference_id, raw_digest)`, so one reference is designed to hold many
    // versions — which is what §12.6's changing page needs. A PIN says the
    // opposite about its own reference: these bytes, this row. The two compose
    // because `SIGNOFF-REPAIR.11.14.3.2` made `(locator, digest)` the identity,
    // so the changed page is a second reference rather than a second version of
    // the pinned one.
    if let Some(pinned) = pin {
        if pinned != submission.raw_digest {
            return Err(SnapshotError::PinMismatch);
        }
    }
    let snapshot_id = evidence_id("snp");
    sqlx::query(
        "INSERT INTO snapshot_objects (digest, bytes) VALUES ($1, $2) \
         ON CONFLICT (digest) DO NOTHING",
    )
    .bind(&submission.raw_digest)
    .bind(bytes)
    .execute(&mut *tx)
    .await
    .map_err(SnapshotError::Storage)?;
    // ⛔ A LIVE row only (`SIGNOFF-REPAIR.7.4.6`). A tombstone retires one
    // acquisition, so the same bytes acquired again are a NEW acquisition with
    // their own provenance and retention clock. Matching the tombstoned row
    // re-cited evidence the site had retired and reported it as a replay.
    let existing: Option<String> = sqlx::query_scalar(
        "SELECT snapshot_id FROM evidence_snapshots \
         WHERE reference_id = $1 AND raw_digest = $2 AND deleted_at IS NULL LIMIT 1 FOR NO KEY UPDATE",
    )
    .bind(&submission.reference_id)
    .bind(&submission.raw_digest)
    .fetch_optional(&mut *tx)
    .await
    .map_err(SnapshotError::Storage)?;
    if let Some(existing) = existing {
        // The re-fetch policy: the replay refreshes the freshness record
        // (the re-acquisition happened — the bytes are unchanged, the
        // citing tenant's horizon becomes this submission's). Shared with
        // `submit_external` so the two classes cannot drift into different
        // replay behaviour.
        return replay(tx, &existing, citer, submission.fresh_until).await;
    }
    sqlx::query(
        "INSERT INTO evidence_snapshots \
         (snapshot_id, reference_id, original_locator, final_locator, retrieved_at, \
          resolver_id, resolver_version, network_class, auth_class, provider_receipt, \
          immutable_source_version, raw_digest, byte_length, media_type, storage_class, \
          retention_class, extraction_version, quarantine_status, redactions, disclosure_policy, \
          license) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21)",
    )
    .bind(&snapshot_id)
    .bind(&submission.reference_id)
    .bind(&submission.original_locator)
    .bind(&submission.final_locator)
    .bind(crate::db::encode_utc_timestamp(retrieved_at).map_err(SnapshotError::Storage)?)
    .bind(&submission.resolver_id)
    .bind(&submission.resolver_version)
    .bind(&submission.network_class)
    .bind(&submission.auth_class)
    .bind(&submission.provider_receipt)
    .bind(&submission.immutable_source_version)
    .bind(&submission.raw_digest)
    .bind(submission.byte_length)
    .bind(&submission.media_type)
    .bind(&submission.storage_class)
    .bind(&submission.retention_class)
    .bind(&submission.extraction_version)
    .bind(&submission.quarantine_status)
    .bind(&submission.redactions)
    .bind(&submission.disclosure_policy)
    .bind(&submission.license)
    .execute(&mut *tx)
    .await
    .map_err(SnapshotError::Storage)?;
    record_citation(&mut tx, &snapshot_id, citer, submission.fresh_until)
        .await
        .map_err(SnapshotError::Storage)?;
    tx.commit().await.map_err(SnapshotError::Storage)?;
    Ok(SnapshotOutcome {
        snapshot_id,
        replay: false,
    })
}

/// Submit a snapshot for evidence this store does NOT hold the bytes of:
/// §12.9's *verifiable external archival reference* (`SIGNOFF-REPAIR.11.24.1.3.2`).
///
/// ⛔ **Why this exists at all, measured rather than assumed.** R1's product is
/// a git object database on disk, and the obvious repair — inline it, the way
/// R0, R2, R3 and R5 inline their bytes — is UNSOUND for this artefact class.
/// `git::tests::the_acquired_object_database_is_not_a_stable_identity` acquires
/// the SAME immutable commit twice from the same source across a server-side
/// `git repack` and measures two different object databases: the pack is built
/// by the REMOTE's packing configuration, which nobody here controls. Keyed on
/// those bytes, an upstream forge's housekeeping would file a second evidence
/// snapshot for evidence that did not change.
///
/// ⭐ **The identity is `(reference_id, immutable_source_version)`**, enforced
/// by the partial unique index in `migrations/0080` and not merely by the
/// SELECT below — two concurrent acquisitions of one commit must not both
/// insert. For R1 that version is the resolved commit id, which git's own
/// content addressing makes a commitment to the entire tree; re-acquiring and
/// comparing it is what makes the reference *verifiable*.
///
/// ⛔ **A PINNED reference is refused by name.** §12.1's `expected_digest` says
/// *these exact bytes*, and this class holds none to compare, so there is no
/// honest way to satisfy the pin.
///
/// The citation is recorded on BOTH outcomes, for the reason `submit` gives.
pub async fn submit_external(
    pool: &PgPool,
    submission: &ExternalSnapshotSubmission,
    retrieved_at: UtcTimestamp,
    citer: &Citer,
) -> Result<SnapshotOutcome, SnapshotError> {
    // The same three questions `submit` asks, in the same one statement and for
    // the same reasons: the reference exists, THIS TENANT registered it, and
    // its pin (if any) is carried back for the check below. Take the same
    // reference row lock before checking for an existing live snapshot.
    let mut tx = crate::db::begin(pool)
        .await
        .map_err(SnapshotError::Storage)?;
    let (pin, reference_locator): (Option<String>, String) = sqlx::query_as(
        "SELECT r.expected_digest, r.original_locator FROM resource_references r \
         WHERE r.resource_id = $1 AND EXISTS ( \
             SELECT 1 FROM reference_registrations g \
             WHERE g.resource_id = r.resource_id AND g.tenant_id = $2 \
         ) FOR NO KEY UPDATE",
    )
    .bind(&submission.reference_id)
    .bind(&citer.tenant_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(SnapshotError::Storage)?
    .ok_or(SnapshotError::ReferenceMissing)?;
    if submission.original_locator != reference_locator {
        return Err(SnapshotError::LocatorMismatch {
            submitted: submission.original_locator.clone(),
            reference: reference_locator,
        });
    }
    if pin.is_some() {
        return Err(SnapshotError::PinnedReferenceHoldsNoBytes);
    }
    // This class declares no freshness horizon (§12.9: the commit id is the
    // verification), so its citations carry none.
    if let Some(existing) = external_identity(&mut tx, submission).await? {
        return replay(tx, &existing, citer, None).await;
    }
    let snapshot_id = evidence_id("snp");
    let inserted = sqlx::query(
        "INSERT INTO evidence_snapshots \
         (snapshot_id, reference_id, original_locator, final_locator, retrieved_at, \
          resolver_id, resolver_version, network_class, auth_class, provider_receipt, \
          immutable_source_version, raw_digest, external_reference, byte_length, media_type, \
          storage_class, retention_class, extraction_version, quarantine_status, redactions, \
          disclosure_policy, license) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NULL, $12, 0, $13, \
                 $14, $15, NULL, 'none', '[]'::jsonb, '{}'::jsonb, NULL) \
         ON CONFLICT (reference_id, immutable_source_version) \
           WHERE storage_class = 'external-reference' AND deleted_at IS NULL DO NOTHING",
    )
    .bind(&snapshot_id)
    .bind(&submission.reference_id)
    .bind(&submission.original_locator)
    .bind(&submission.final_locator)
    .bind(crate::db::encode_utc_timestamp(retrieved_at).map_err(SnapshotError::Storage)?)
    .bind(&submission.resolver_id)
    .bind(&submission.resolver_version)
    .bind(&submission.network_class)
    .bind(&submission.auth_class)
    .bind(&submission.provider_receipt)
    .bind(&submission.immutable_source_version)
    .bind(&submission.external_reference)
    .bind(&submission.media_type)
    .bind(EXTERNAL_REFERENCE)
    .bind(&submission.retention_class)
    .execute(&mut *tx)
    .await
    .map_err(SnapshotError::Storage)?;
    // ⭐ The race the index closes, handled rather than reported. A concurrent
    // acquisition of the same commit inserted first; `DO NOTHING` left this one
    // with no row, and the right answer is the REPLAY it would have taken had
    // it lost the race a microsecond earlier — not a failure.
    if inserted.rows_affected() == 0 {
        let existing = external_identity(&mut tx, submission)
            .await?
            .ok_or(SnapshotError::ReferenceMissing)?;
        return replay(tx, &existing, citer, None).await;
    }
    record_citation(&mut tx, &snapshot_id, citer, None)
        .await
        .map_err(SnapshotError::Storage)?;
    tx.commit().await.map_err(SnapshotError::Storage)?;
    Ok(SnapshotOutcome {
        snapshot_id,
        replay: false,
    })
}

/// This class's replay key, in ONE place so the SELECT and the index's
/// inference clause cannot drift apart. Live rows only, as the index is since
/// `migrations/0112` (`SIGNOFF-REPAIR.7.4.6`): a tombstoned acquisition of a
/// commit is not what a new acquisition of it replays onto.
async fn external_identity(
    conn: &mut PgConnection,
    submission: &ExternalSnapshotSubmission,
) -> Result<Option<String>, SnapshotError> {
    sqlx::query_scalar(
        "SELECT snapshot_id FROM evidence_snapshots \
         WHERE reference_id = $1 AND storage_class = $2 AND immutable_source_version = $3 \
           AND deleted_at IS NULL \
           LIMIT 1 FOR NO KEY UPDATE",
    )
    .bind(&submission.reference_id)
    .bind(EXTERNAL_REFERENCE)
    .bind(&submission.immutable_source_version)
    .fetch_optional(conn)
    .await
    .map_err(SnapshotError::Storage)
}

/// The replay both submission surfaces take: the re-acquisition happened, so
/// the row's `refreshed_at` moves, the citing tenant's horizon becomes this
/// submission's, and the citation is recorded (the reason `submit` gives for
/// recording it on a replay applies identically here).
///
/// ⛔ The refresh's error is the replay's (`SIGNOFF-REPAIR.7.4.9`): it was
/// discarded, so a refresh that failed was reported as a replay that succeeded.
async fn replay(
    mut tx: Transaction<'_, Postgres>,
    snapshot_id: &str,
    citer: &Citer,
    fresh_until: Option<UtcTimestamp>,
) -> Result<SnapshotOutcome, SnapshotError> {
    sqlx::query(
        "UPDATE evidence_snapshots SET refreshed_at = clock_timestamp() WHERE snapshot_id = $1",
    )
    .bind(snapshot_id)
    .execute(&mut *tx)
    .await
    .map_err(SnapshotError::Storage)?;
    record_citation(&mut tx, snapshot_id, citer, fresh_until)
        .await
        .map_err(SnapshotError::Storage)?;
    tx.commit().await.map_err(SnapshotError::Storage)?;
    Ok(SnapshotOutcome {
        snapshot_id: snapshot_id.to_owned(),
        replay: true,
    })
}

/// Record one citation — idempotent, so a re-acquisition by the same tenant
/// keeps the original time and actor, and takes the new freshness horizon:
/// the horizon is the tenant's latest decision about when to re-acquire, and
/// it is THIS tenant's alone (`SIGNOFF-REPAIR.7.4.9`).
///
/// A tenant that WITHDREW (`SIGNOFF-REPAIR.7.4.4`) and cites again is restored
/// rather than refused: the upsert clears the withdrawal and deliberately
/// leaves `cited_at`/`cited_by` alone. The original citation time and actor are
/// the durable fact; a withdrawal is an episode in that row's life, not a new
/// row. Clearing three already-NULL columns on an ordinary replay is a no-op.
async fn record_citation(
    conn: &mut PgConnection,
    snapshot_id: &str,
    citer: &Citer,
    fresh_until: Option<UtcTimestamp>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO evidence_citations (snapshot_id, tenant_id, cited_by, fresh_until) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (snapshot_id, tenant_id) DO UPDATE \
         SET withdrawn_at = NULL, withdrawn_by = NULL, withdrawal_reason = NULL, \
             fresh_until = EXCLUDED.fresh_until",
    )
    .bind(snapshot_id)
    .bind(&citer.tenant_id)
    .bind(&citer.principal)
    .bind(
        fresh_until
            .map(crate::db::encode_utc_timestamp)
            .transpose()?,
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// The snapshot row (sqlx's tuple impls stop short of the full width).
#[derive(sqlx::FromRow)]
struct SnapshotRow {
    snapshot_id: String,
    reference_id: String,
    original_locator: String,
    final_locator: String,
    retrieved_at: OffsetDateTime,
    resolver_id: String,
    resolver_version: String,
    network_class: String,
    auth_class: String,
    provider_receipt: serde_json::Value,
    immutable_source_version: Option<String>,
    raw_digest: Option<String>,
    external_reference: Option<serde_json::Value>,
    byte_length: i64,
    media_type: String,
    storage_class: String,
    retention_class: String,
    extraction_version: Option<String>,
    quarantine_status: String,
    redactions: serde_json::Value,
    disclosure_policy: serde_json::Value,
    deleted_at: Option<OffsetDateTime>,
    deletion_reason: Option<String>,
    license: Option<String>,
    fresh_until: Option<OffsetDateTime>,
    refreshed_at: Option<OffsetDateTime>,
}

impl TryFrom<SnapshotRow> for StoredSnapshot {
    type Error = sqlx::Error;

    fn try_from(row: SnapshotRow) -> Result<Self, Self::Error> {
        let decode_optional = |value: Option<OffsetDateTime>, column| {
            value
                .map(|at| crate::db::decode_utc_timestamp(at, column))
                .transpose()
        };
        Ok(Self {
            snapshot_id: row.snapshot_id,
            reference_id: row.reference_id,
            original_locator: row.original_locator,
            final_locator: row.final_locator,
            retrieved_at: crate::db::decode_utc_timestamp(row.retrieved_at, "retrieved_at")?,
            resolver_id: row.resolver_id,
            resolver_version: row.resolver_version,
            network_class: row.network_class,
            auth_class: row.auth_class,
            provider_receipt: row.provider_receipt,
            immutable_source_version: row.immutable_source_version,
            raw_digest: row.raw_digest,
            external_reference: row.external_reference,
            byte_length: row.byte_length,
            media_type: row.media_type,
            storage_class: row.storage_class,
            retention_class: row.retention_class,
            extraction_version: row.extraction_version,
            quarantine_status: row.quarantine_status,
            redactions: row.redactions,
            disclosure_policy: row.disclosure_policy,
            deleted_at: decode_optional(row.deleted_at, "deleted_at")?,
            deletion_reason: row.deletion_reason,
            license: row.license,
            fresh_until: decode_optional(row.fresh_until, "fresh_until")?,
            refreshed_at: decode_optional(row.refreshed_at, "refreshed_at")?,
        })
    }
}

/// The stored snapshot's columns — one definition, so the two bound reads
/// cannot drift into different row shapes. `fresh_until` is the READER's own
/// horizon, from its citation (`SIGNOFF-REPAIR.7.4.9`); `$2` is the tenant in
/// both bound reads, as `CITED_BY_TENANT` also relies on.
const SNAPSHOT_COLUMNS: &str =
    "snapshot_id, reference_id, original_locator, final_locator, retrieved_at, \
     resolver_id, resolver_version, network_class, auth_class, provider_receipt, \
     immutable_source_version, raw_digest, external_reference, byte_length, media_type, \
     storage_class, retention_class, extraction_version, quarantine_status, redactions, \
     disclosure_policy, deleted_at, deletion_reason, license, refreshed_at, \
     (SELECT c.fresh_until FROM evidence_citations c \
       WHERE c.snapshot_id = evidence_snapshots.snapshot_id AND c.tenant_id = $2) AS fresh_until";

/// The disclosure predicate (§16.8): a snapshot is readable by a tenant that
/// CITED it and by no other. `$2` is the tenant in both bound reads, so this
/// fragment carries its own parameter index.
///
/// A WITHDRAWN citation is not a citation (`SIGNOFF-REPAIR.7.4.4`). The row is
/// kept so the withdrawal stays auditable, so every disclosure surface must say
/// `withdrawn_at IS NULL` — omitting it on one surface would leave a tenant
/// reading evidence it has declared it no longer relies on.
const CITED_BY_TENANT: &str = "EXISTS (SELECT 1 FROM evidence_citations c \
     WHERE c.snapshot_id = evidence_snapshots.snapshot_id AND c.tenant_id = $2 \
       AND c.withdrawn_at IS NULL)";

/// Read a snapshot this tenant cited (the tombstone state rides the same row).
///
/// A row the tenant did not cite reads as ABSENT rather than forbidden: a
/// refusal that distinguishes the two would confirm that an identifier the
/// caller may not read exists, which is the enumeration this binding closes.
pub async fn get_for_tenant(
    pool: &PgPool,
    snapshot_id: &str,
    tenant_id: &str,
) -> Result<Option<StoredSnapshot>, sqlx::Error> {
    let row: Option<SnapshotRow> = sqlx::query_as::<_, SnapshotRow>(&format!(
        "SELECT {SNAPSHOT_COLUMNS} FROM evidence_snapshots \
         WHERE snapshot_id = $1 AND {CITED_BY_TENANT}"
    ))
    .bind(snapshot_id)
    .bind(tenant_id)
    .fetch_optional(pool)
    .await?;
    row.map(StoredSnapshot::try_from).transpose()
}

/// Whether this tenant cited the snapshot — the gate the CHILD reads
/// (`/derivations`, `/assessments`) apply to their parent before disclosing
/// anything about it, including whether it exists.
/// Generic over the executor so a deliberation can ask this question INSIDE
/// its own transaction (`SIGNOFF-REPAIR.11.14.3.1`): an `assess` contribution
/// and the assessment row it records commit together, so the citation it was
/// admitted on cannot be withdrawn between the check and the write.
pub async fn is_cited_by<'e, E>(
    mut executor: E,
    snapshot_id: &str,
    tenant_id: &str,
) -> Result<bool, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM evidence_citations \
         WHERE snapshot_id = $1 AND tenant_id = $2 AND withdrawn_at IS NULL)",
    )
    .bind(snapshot_id)
    .bind(tenant_id)
    .fetch_one(&mut *executor)
    .await
}

/// Withdraw THIS tenant's citation: it stops relying on the snapshot, and the
/// shared row is untouched (`SIGNOFF-REPAIR.7.4.4`).
///
/// ⛔ This is the act `DELETE /v1/snapshots/{id}` performs, and the one a tenant
/// owns. Tombstoning the row says something about bytes other tenants may cite,
/// which is a site-operator act — `tombstone` below, and the `expire_due` sweep.
///
/// Recorded rather than deleted, per §12.9: a `DELETE FROM evidence_citations`
/// would leave no answer to *who stopped relying on this, when, and why*.
/// Idempotent — the first withdrawal's reason and time win, so a repeated call
/// returns `false` and rewrites nothing.
///
/// ⭐ The last citer withdrawing does NOT tombstone the row, deliberately. An
/// uncited snapshot is simply read by nobody until it is cited again — exactly
/// the state `migrations/0062` describes for every row written before citations
/// existed — and the retention sweep reaps it on its own class TTL. Tombstoning
/// on the last withdrawal would hand any tenant the shared-row authority this
/// leaf has just taken away, by the back door of being the only citer.
pub async fn withdraw_citation(
    pool: &PgPool,
    snapshot_id: &str,
    tenant_id: &str,
    withdrawn_by: &str,
    reason: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE evidence_citations \
         SET withdrawn_at = now(), withdrawn_by = $3, withdrawal_reason = $4 \
         WHERE snapshot_id = $1 AND tenant_id = $2 AND withdrawn_at IS NULL",
    )
    .bind(snapshot_id)
    .bind(tenant_id)
    .bind(withdrawn_by)
    .bind(reason)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// The tombstone: the deletion records the reason + the time — the row
/// stays (never a silent disappearance). Idempotent: the first reason wins.
///
/// ⛔ NO TENANT-BOUND CALLER (`SIGNOFF-REPAIR.7.4.4`). This writes the SHARED
/// row, so every citer sees it; a tenant reaching it could remove evidence
/// another tenant relies on and stamp that tenant's receipt with its own
/// reason. Its callers are the site-operator acts: `expire_due`'s sweep and
/// `site_authority::retention::tombstone_evidence`'s named row.
pub async fn tombstone(
    pool: &PgPool,
    snapshot_id: &str,
    reason: &str,
) -> Result<bool, sqlx::Error> {
    tombstone_in(
        &mut *pool.acquire().await?,
        snapshot_id,
        reason,
        UtcTimestamp::now(),
    )
    .await
}

/// The same tombstone inside a caller's transaction, so a site act's tombstone,
/// its authorization and its audit record commit together — a tombstone that
/// committed without its audit record would be an unattributable deletion
/// (the argument `expire_due` already makes for the sweep).
///
/// `at` is the caller's clock: a site act passes the database time it read
/// after its guard lock. The row used to be stamped `now()`, the transaction's
/// START, which a lock wait makes earlier than the act (`SIGNOFF-REPAIR.11.53`).
pub async fn tombstone_in(
    conn: &mut sqlx::PgConnection,
    snapshot_id: &str,
    reason: &str,
    at: UtcTimestamp,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE evidence_snapshots SET deleted_at = $3, deletion_reason = $2 \
         WHERE snapshot_id = $1 AND deleted_at IS NULL",
    )
    .bind(snapshot_id)
    .bind(reason)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .execute(&mut *conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Mint one evidence identifier.
///
/// The superseded `uuid_like_suffix` was `format!("{:x}{:x}", nanos, pid)` — a
/// shape that resembles a UUID without the single property a UUID is for. A
/// probe of that exact expression on this host measured 8 collisions in 10
/// sequential calls, 918 in 1,000, and 269 among 400 across eight threads:
/// roughly one distinct value per twelve calls, because the realtime clock
/// advances far more slowly than the work between calls. These identifiers are
/// PRIMARY KEYs for evidence rows, so a collision loses a snapshot, a
/// derivation or an assessment.
///
/// A v7 UUID is time-ordered like the old shape and distinct by construction.
pub(crate) fn evidence_id(prefix: &str) -> String {
    format!("{prefix}_{}", uuid::Uuid::now_v7().simple())
}

/// The retention classes a snapshot may carry (`SIGNOFF-REPAIR.11.53`); the
/// submit refuses any other, and `migrations/0117` checks new rows.
pub const RETENTION_CLASSES: [&str; 3] = ["standard", "temporary", "audit"];
const DAY_SECONDS: u64 = 86_400;
const STANDARD_RETENTION: Duration = Duration::from_secs(30 * DAY_SECONDS);
const TEMPORARY_RETENTION: Duration = Duration::from_secs(DAY_SECONDS);

/// The retention classes' TTLs (the §12.9 enforcement): the audit class
/// never expires (binding decisions stay addressable for the charter's
/// audit period); standard = 30 days; temporary = 1 day.
pub fn retention_ttl(retention_class: &str) -> Option<Duration> {
    match retention_class {
        "audit" => None,
        "temporary" => Some(TEMPORARY_RETENTION),
        _ => Some(STANDARD_RETENTION),
    }
}

/// The retention enforcement: every live snapshot whose class TTL has
/// passed (measured from `created_at` against `now`) is TOMBSTONED with
/// the reason — never silently removed. Returns the tombstoned count.
///
/// ⛔ This sweep carries no tenant predicate, and cannot: `retention_class`
/// is a column on the SHARED row, so which snapshots are due is a site-wide
/// fact rather than any one tenant's. That is why the authority to invoke it
/// is a site-operator capability and the caller does not choose `now`
/// (`SIGNOFF-REPAIR.7.4.3`; `site_authority::expire_evidence` passes the
/// database's own `clock_timestamp()`, read after the guard lock).
///
/// Takes a connection rather than the pool so the tombstones, the
/// authorization and its audit commit as ONE transaction — a sweep that
/// committed without its audit record would be an unattributable deletion.
pub async fn expire_due(
    conn: &mut sqlx::PgConnection,
    now: UtcTimestamp,
) -> Result<u64, sqlx::Error> {
    // `SIGNOFF-REPAIR.11.53`: the tombstone carries the sweep's own `now`, not
    // the transaction start. The three classes are the only ones a row can
    // hold (`migrations/0117`), so these two statements cover every row that
    // can expire; `audit` never does.
    let cutoff = |ttl| {
        let at = now
            .checked_sub_duration(ttl)
            .ok_or_else(|| sqlx::Error::Encode(Box::new(InvalidUtcTimestamp)))?;
        crate::db::encode_utc_timestamp(at)
    };
    let standard_cutoff = cutoff(STANDARD_RETENTION)?;
    let temporary_cutoff = cutoff(TEMPORARY_RETENTION)?;
    let result = sqlx::query(
        "UPDATE evidence_snapshots SET deleted_at = $3, deletion_reason = $1 \
         WHERE deleted_at IS NULL AND retention_class = 'standard' AND created_at < $2",
    )
    .bind("the retention expired")
    .bind(standard_cutoff)
    .bind(crate::db::encode_utc_timestamp(now)?)
    .execute(&mut *conn)
    .await?;
    let standard = result.rows_affected();
    let result = sqlx::query(
        "UPDATE evidence_snapshots SET deleted_at = $3, deletion_reason = $1 \
         WHERE deleted_at IS NULL AND retention_class = 'temporary' AND created_at < $2",
    )
    .bind("the retention expired")
    .bind(temporary_cutoff)
    .bind(crate::db::encode_utc_timestamp(now)?)
    .execute(&mut *conn)
    .await?;
    Ok(standard + result.rows_affected())
}

/// The staleness surface: the LIVE snapshots THIS TENANT CITED whose
/// freshness horizon has passed (the assessments read this — the re-fetch is
/// the caller's).
///
/// This is the surface the enumeration ran through. It is a list rather than
/// a lookup by identifier, so an unbound version hands any enrolled principal
/// the whole site's research trail — every other tenant's locators, resolvers
/// and credential classes — without needing to guess a single id.
///
/// ⛔ It stays a TENANT read rather than moving behind a site-operator grant.
/// Nothing operator-shaped consumes it: `git grep -n "snapshots::stale" -- crates`
/// and `git grep -n "snapshots/stale" -- crates` together return the route,
/// this function, its own doc lines and one test — no CLI, no MCP tool, no
/// worker. A freshness horizon is a decision about a tenant's own
/// re-acquisition; the operator-shaped verb over these rows is `expire_due`.
pub async fn stale_for_tenant(
    pool: &PgPool,
    now: UtcTimestamp,
    tenant_id: &str,
) -> Result<Vec<StoredSnapshot>, sqlx::Error> {
    let rows = sqlx::query_as::<_, SnapshotRow>(&format!(
        "SELECT {SNAPSHOT_COLUMNS} FROM evidence_snapshots \
         WHERE deleted_at IS NULL AND {CITED_BY_TENANT} \
           AND EXISTS (SELECT 1 FROM evidence_citations h \
                        WHERE h.snapshot_id = evidence_snapshots.snapshot_id \
                          AND h.tenant_id = $2 AND h.fresh_until < $1) \
         ORDER BY fresh_until"
    ))
    .bind(crate::db::encode_utc_timestamp(now)?)
    .bind(tenant_id)
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(StoredSnapshot::try_from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The property the superseded clock-and-process-id shape did not have.
    /// Eight threads mint fifty identifiers each; all four hundred are distinct.
    /// A probe of the old expression produced 269 collisions in this shape.
    #[test]
    fn evidence_identifiers_stay_distinct_under_concurrency() {
        let handles: Vec<_> = (0..8)
            .map(|_| std::thread::spawn(|| (0..50).map(|_| evidence_id("snp")).collect::<Vec<_>>()))
            .collect();
        let minted: Vec<String> = handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("the minter finished"))
            .collect();
        let distinct: std::collections::HashSet<&String> = minted.iter().collect();
        assert_eq!(minted.len(), 400);
        assert_eq!(
            distinct.len(),
            400,
            "{} of 400 evidence identifiers collided",
            400 - distinct.len()
        );
        assert!(minted.iter().all(|id| id.starts_with("snp_")));
    }

    /// Rapid SEQUENTIAL calls were the worse case: the old shape returned two
    /// distinct values for ten calls.
    #[test]
    fn rapid_sequential_identifiers_stay_distinct() {
        let minted: Vec<String> = (0..1_000).map(|_| evidence_id("drv")).collect();
        let distinct: std::collections::HashSet<&String> = minted.iter().collect();
        assert_eq!(
            distinct.len(),
            1_000,
            "{} of 1000 sequential identifiers collided",
            1_000 - distinct.len()
        );
    }
}
