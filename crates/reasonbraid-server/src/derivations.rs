//! The derivation graph (PHASE-4.6.2, ROADMAP §12.6): every transformation
//! is a `Derivation` edge — the derived content carries its OWN ADR-011
//! digest (verified over the content, never trusted) and the parent link to
//! the snapshot it came from. A quote, a summary, an OCR result, or a
//! model-generated caption is NEVER the original — the graph says so, and
//! the parent stays addressable.
//!
//! A derivation is filed against a snapshot THIS TENANT CITED
//! (`SIGNOFF-REPAIR.11.14.3.15`). A parent it did not cite answers the same
//! `ParentMissing` an absent one gets, so the write surface stops being an
//! existence oracle over `snp_…` ids — the binding every READ of a snapshot
//! already carries.

use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::OffsetDateTime;

/// The typed derivation submission.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DerivationSubmission {
    pub parent_snapshot_id: String,
    /// The transformation kind (the §12.6 named set): `chunk`, `text`,
    /// `excerpt`, `summary`, `ocr`, `caption`, `analysis`.
    pub derived_kind: String,
    pub derived_digest: String,
    pub content: String,
    #[serde(default)]
    pub extraction_version: Option<String>,
    #[serde(default)]
    pub source_selector: Option<String>,
}

/// The stored derivation (the read surface).
#[derive(Debug, Clone, Serialize)]
pub struct StoredDerivation {
    pub derivation_id: String,
    pub parent_snapshot_id: String,
    pub derived_kind: String,
    pub derived_digest: String,
    pub content: String,
    pub extraction_version: Option<String>,
    pub source_selector: Option<String>,
    pub derived_at: UtcTimestamp,
}

// Only `Debug` derives: the storage variant carries the original SQLx error
// so it survives to `std::error::Error::source`, and that error is neither
// `Clone` nor `Eq`. This matches the `GrantCreateError` contract from `.3.3.4.3.1`.
#[derive(Debug)]
#[non_exhaustive]
pub enum DerivationError {
    InvalidDigest,
    DigestMismatch {
        declared: String,
        actual: String,
    },
    ParentMissing,
    /// The caller cites the parent, and it is TOMBSTONED (`SIGNOFF-REPAIR.7.4.6`):
    /// it must not be relied upon, so nothing new is derived from it. Named
    /// rather than folded into `ParentMissing`, because every citer already
    /// reads the tombstone and its reason on the row.
    ParentTombstoned {
        reason: Option<String>,
    },
    /// The store itself failed. A database fault does not prove anything
    /// about the caller's input, and must never be reported as though it did.
    Storage(sqlx::Error),
}

impl std::fmt::Display for DerivationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(_) => write!(f, "the evidence store is unavailable"),
            Self::InvalidDigest => write!(f, "the derived digest is not the ADR-011 shape"),
            Self::DigestMismatch { declared, actual } => write!(
                f,
                "the content hashes to `{actual}`, not the declared `{declared}`"
            ),
            // ⛔ One sentence for two cases — absent, and cited by someone else —
            // because separating them is the oracle (`SIGNOFF-REPAIR.11.14.3.15`).
            Self::ParentMissing => write!(
                f,
                "the parent snapshot does not exist, or this tenant did not cite it"
            ),
            Self::ParentTombstoned { reason } => write!(
                f,
                "the parent snapshot is tombstoned ({}) and must not be relied upon; \
                 acquire the evidence again for a live snapshot",
                reason.as_deref().unwrap_or("no reason recorded")
            ),
        }
    }
}

impl std::error::Error for DerivationError {}

/// Submit a derivation: the content MUST hash to the declared digest; the
/// parent snapshot must exist; the same parent + kind + digest is the
/// REPLAY (the same id).
pub async fn submit(
    pool: &PgPool,
    submission: &DerivationSubmission,
    citer_tenant: &str,
) -> Result<String, DerivationError> {
    if !submission.derived_digest.starts_with("sha256:")
        || submission.derived_digest.len() != 7 + 64
        || !submission.derived_digest[7..]
            .chars()
            .all(|c| c.is_ascii_hexdigit())
    {
        return Err(DerivationError::InvalidDigest);
    }
    let actual = crate::fetcher::digest_sha256_hex(submission.content.as_bytes());
    if actual != submission.derived_digest {
        return Err(DerivationError::DigestMismatch {
            declared: submission.derived_digest.clone(),
            actual,
        });
    }
    // The parent must exist AND this tenant must have cited it
    // (`SIGNOFF-REPAIR.11.14.3.15`). One statement answers both, so a snapshot
    // the caller never acquired is indistinguishable from one that does not
    // exist — both are `ParentMissing`, and no new error exists for the
    // distinction to leak through.
    //
    // ⛔ Before this, the check was `SELECT EXISTS … WHERE snapshot_id = $1`
    // with no tenant predicate, and this function took no tenant at all. A
    // caller holding a `snp_…` id could tell existence from absence and, on
    // success, attach a derivation to a snapshot another tenant acquired —
    // invisibly, because `GET /v1/snapshots/{id}/derivations` is citation-bound
    // and would not show it back.
    //
    // ⛔ And the cited parent must be LIVE (`SIGNOFF-REPAIR.7.4.6`). The probe
    // returns the tombstone rather than filtering on it, so a citer is told why
    // — before this, a tombstoned parent passed and took derivations. It runs
    // before the replay lookup, so re-filing a derivation made while the parent
    // was live is refused too: a replay is a caller relying on it again.
    let parent: Option<(bool, Option<String>)> = sqlx::query_as(
        "SELECT s.deleted_at IS NOT NULL, s.deletion_reason FROM evidence_snapshots s \
         JOIN evidence_citations c ON c.snapshot_id = s.snapshot_id AND c.tenant_id = $2 \
           AND c.withdrawn_at IS NULL \
         WHERE s.snapshot_id = $1",
    )
    .bind(&submission.parent_snapshot_id)
    .bind(citer_tenant)
    .fetch_optional(pool)
    .await
    .map_err(DerivationError::Storage)?;
    match parent {
        None => return Err(DerivationError::ParentMissing),
        Some((true, reason)) => return Err(DerivationError::ParentTombstoned { reason }),
        Some((false, _)) => {}
    }
    let existing = || {
        sqlx::query_scalar::<_, String>(
            "SELECT derivation_id FROM derivations \
             WHERE parent_snapshot_id = $1 AND derived_kind = $2 AND derived_digest = $3",
        )
        .bind(&submission.parent_snapshot_id)
        .bind(&submission.derived_kind)
        .bind(&submission.derived_digest)
        .fetch_optional(pool)
    };
    if let Some(existing) = existing().await.map_err(DerivationError::Storage)? {
        return Ok(existing);
    }
    let derivation_id = crate::snapshots::evidence_id("drv");
    let inserted = sqlx::query_scalar::<_, String>(
        "INSERT INTO derivations \
         (derivation_id, parent_snapshot_id, derived_kind, derived_digest, content, \
          extraction_version, source_selector) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (parent_snapshot_id, derived_kind, derived_digest) DO NOTHING \
         RETURNING derivation_id",
    )
    .bind(&derivation_id)
    .bind(&submission.parent_snapshot_id)
    .bind(&submission.derived_kind)
    .bind(&submission.derived_digest)
    .bind(&submission.content)
    .bind(&submission.extraction_version)
    .bind(&submission.source_selector)
    .fetch_optional(pool)
    .await
    .map_err(DerivationError::Storage)?;
    if let Some(inserted) = inserted {
        return Ok(inserted);
    }
    existing()
        .await
        .map_err(DerivationError::Storage)?
        .ok_or(DerivationError::Storage(sqlx::Error::RowNotFound))
}

/// The parent/derived traversal: every derivation of the snapshot, oldest
/// first.
pub async fn children_of(
    pool: &PgPool,
    parent_snapshot_id: &str,
) -> Result<Vec<StoredDerivation>, sqlx::Error> {
    let rows = sqlx::query_as::<_, DerivationRow>(
        "SELECT derivation_id, parent_snapshot_id, derived_kind, derived_digest, content, \
                extraction_version, source_selector, derived_at \
         FROM derivations WHERE parent_snapshot_id = $1 ORDER BY derived_at",
    )
    .bind(parent_snapshot_id)
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(StoredDerivation::try_from).collect()
}

#[derive(sqlx::FromRow)]
struct DerivationRow {
    derivation_id: String,
    parent_snapshot_id: String,
    derived_kind: String,
    derived_digest: String,
    content: String,
    extraction_version: Option<String>,
    source_selector: Option<String>,
    derived_at: OffsetDateTime,
}

impl TryFrom<DerivationRow> for StoredDerivation {
    type Error = sqlx::Error;

    fn try_from(row: DerivationRow) -> Result<Self, Self::Error> {
        Ok(Self {
            derivation_id: row.derivation_id,
            parent_snapshot_id: row.parent_snapshot_id,
            derived_kind: row.derived_kind,
            derived_digest: row.derived_digest,
            content: row.content,
            extraction_version: row.extraction_version,
            source_selector: row.source_selector,
            derived_at: crate::db::decode_utc_timestamp(row.derived_at, "derived_at")?,
        })
    }
}
