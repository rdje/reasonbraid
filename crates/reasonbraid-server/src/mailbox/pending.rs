//! Original private server reservation, not a node/lease or execution permit.

use chrono::{DateTime, Utc};
use sqlx::{Postgres, Transaction};

use super::reservation::{self, Outcome, Request, Stored};

/// Only the actual new admission event can create this object. It retains the
/// same creating transaction, cannot be cloned/decoded, and never returns BODY.
/// Dropping it discards private ownership; stored data cannot reconstruct it.
#[must_use = "finish the original private disposition before committing its transaction"]
pub(crate) struct Pending<'scope, 'connection> {
    tx: &'scope mut Transaction<'connection, Postgres>,
    original: Stored,
}

#[must_use = "handle the fresh private disposition or the non-owning outcome"]
pub(crate) enum PendingOutcome<'scope, 'connection> {
    New(Pending<'scope, 'connection>),
    /// Scoped metadata/refusal/collision only, never a new private owner.
    Other(Outcome),
}

/// Metadata read back from the actual release write, not permission or proof of
/// provider execution. The caller still owns commit/rollback of the whole unit.
#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
pub(crate) struct Released {
    pub command_id: String,
    pub reservation_id: String,
    pub closed_at: DateTime<Utc>,
}

/// Caller derives the same-tenant role; all ordinary reservation guards remain
/// actual operations. Node/epoch/cap remain data, not credentials or host proof.
/// Only Reserved from this new mutation becomes Pending; never Existing lookup.
pub(crate) async fn reserve_in_tx<'scope, 'connection>(
    tx: &'scope mut Transaction<'connection, Postgres>,
    request: &Request<'_>,
) -> Result<PendingOutcome<'scope, 'connection>, sqlx::Error> {
    match reservation::admit_and_reserve_in_tx(tx, request).await? {
        Outcome::Reserved(original) => Ok(PendingOutcome::New(Pending { tx, original })),
        other => Ok(PendingOutcome::Other(other)),
    }
}

impl Pending<'_, '_> {
    /// Original metadata only; copying it cannot copy this live transaction.
    pub(crate) fn stored(&self) -> &Stored {
        &self.original
    }

    /// Consume the actual fresh private operation on its creating transaction.
    /// No constructor accepts parsed state, telemetry absence or a boolean proof.
    /// Expiry does not invalidate this retained never-exposed cancellation, but
    /// any missing/invalid/exposed accounting aborts the caller composition.
    pub(crate) async fn release_unexposed(self) -> Result<Released, sqlx::Error> {
        let original = &self.original;
        let valid: Option<String> = sqlx::query_scalar(
            "SELECT a.command_id FROM mailbox_command_accounting a
             JOIN mailbox_commands c ON (c.tenant_id,c.command_id)=(a.tenant_id,a.command_id)
             WHERE a.tenant_id=$1 AND a.command_id=$2 AND c.reservation_id=$3
               AND a.state='reserved' AND a.exposed_at IS NULL AND a.received_at IS NULL
               AND a.closed_at IS NULL AND mailbox_accounting_row_valid(a,c) FOR UPDATE OF a",
        )
        .bind(&original.tenant_id)
        .bind(&original.command_id)
        .bind(&original.reservation_id)
        .fetch_optional(&mut **self.tx)
        .await?;
        if valid.is_none() {
            return Err(sqlx::Error::Protocol(
                "original private mailbox reservation is incomplete or no longer unexposed".into(),
            ));
        }
        // The actual accounting lock is retained before sampling this SQL clock.
        // RETURNING provides canonical stored precision, never a Rust time echo.
        sqlx::query_as(
            "UPDATE mailbox_command_accounting a
             SET state='released_unexposed',closed_at=clock_timestamp()
             FROM mailbox_commands c
             WHERE (c.tenant_id,c.command_id)=(a.tenant_id,a.command_id)
               AND a.tenant_id=$1 AND a.command_id=$2 AND c.reservation_id=$3
               AND a.state='reserved' AND a.exposed_at IS NULL AND a.received_at IS NULL
             RETURNING a.command_id,c.reservation_id,a.closed_at",
        )
        .bind(&original.tenant_id)
        .bind(&original.command_id)
        .bind(&original.reservation_id)
        .fetch_one(&mut **self.tx)
        .await
    }
}

#[cfg(test)]
#[path = "../../tests/support/mod.rs"]
mod pg_test_support;

#[cfg(test)]
mod tests;
