//! The cross-domain audit receipts (`PHASE-8.1.4`, ADR-026): the
//! cross-domain actions record a RECEIPT — the remote domain's own
//! digest-pinned reference + the local record it attached to. The
//! receipts CROSS-REFERENCE, never merge: the local chain stays the local
//! truth (the ADR-022 groundwork's federation form). ⚠️ The remote reference is
//! what the remote side presented, and whether the remote domain keeps a
//! record it addresses depends on the kind: an agreement's is the
//! counterparty's `terms_digest`, which it stores; a card import's is the
//! card's digest, and the origin keeps no record of the cards it mints
//! (`SIGNOFF-REPAIR.11.45`).

use reasonbraid_core::{InvalidUtcTimestamp, UtcTimestamp};
use sqlx::PgPool;
use time::OffsetDateTime;

/// The receipt kinds.
pub const KIND_CARD_IMPORT: &str = "card_import";
pub const KIND_AGREEMENT: &str = "agreement";
/// The importing tenant's receipt for work its origin-bound identity's node
/// acknowledged (`SIGNOFF-REPAIR.5.3.5.3.3`).
pub const KIND_ORIGIN_DELIVERY: &str = "origin_delivery";
/// The origin tenant's receipt for work its node holds under another tenant's
/// admission (`SIGNOFF-REPAIR.5.3.5.3.3`).
pub const KIND_ORIGIN_EXECUTION: &str = "origin_execution";

/// Record one receipt IN the caller's transaction — the cross-domain
/// action and its receipt commit together (the audit trail rides the
/// action, never a follow-up).
pub(crate) async fn record_in_tx<'e, E>(
    mut tx: E,
    tenant_id: &str,
    remote_tenant_id: &str,
    kind: &str,
    remote_ref: &str,
    local_ref: &str,
) -> Result<(), sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO cross_domain_receipts \
         (receipt_id, tenant_id, remote_tenant_id, kind, remote_ref, local_ref) \
         VALUES ('xrec_' || gen_random_uuid()::text, $1, $2, $3, $4, $5)",
    )
    .bind(tenant_id)
    .bind(remote_tenant_id)
    .bind(kind)
    .bind(remote_ref)
    .bind(local_ref)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The stored receipt (the read surface).
#[derive(Debug, Clone, serde::Serialize)]
pub struct StoredReceipt {
    pub receipt_id: String,
    pub tenant_id: String,
    pub remote_tenant_id: String,
    pub kind: String,
    pub remote_ref: String,
    pub local_ref: String,
    pub created_at: UtcTimestamp,
}

/// The tenant's receipts (oldest first — the read surface).
pub async fn list(pool: &PgPool, tenant_id: &str) -> Result<Vec<StoredReceipt>, sqlx::Error> {
    let rows = sqlx::query_as::<
        _,
        (
            String,
            String,
            String,
            String,
            String,
            String,
            OffsetDateTime,
        ),
    >(
        "SELECT receipt_id, tenant_id, remote_tenant_id, kind, remote_ref, local_ref, created_at \
         FROM cross_domain_receipts WHERE tenant_id = $1 ORDER BY created_at",
    )
    .bind(tenant_id)
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(
            |(receipt_id, tenant_id, remote_tenant_id, kind, remote_ref, local_ref, created_at)| {
                let created_at = UtcTimestamp::from_unix_parts(
                    created_at.unix_timestamp(),
                    created_at.nanosecond(),
                )
                .ok_or_else(|| sqlx::Error::ColumnDecode {
                    index: "created_at".into(),
                    source: Box::new(InvalidUtcTimestamp),
                })?;
                Ok(StoredReceipt {
                    receipt_id,
                    tenant_id,
                    remote_tenant_id,
                    kind,
                    remote_ref,
                    local_ref,
                    created_at,
                })
            },
        )
        .collect()
}
