//! Original private server reservation, not a node/lease or execution permit.

use reasonbraid_core::UtcTimestamp;
use sqlx::{Postgres, Transaction};
use time::OffsetDateTime;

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
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Released {
    pub command_id: String,
    pub reservation_id: String,
    pub closed_at: UtcTimestamp,
}

/// Conservative exposure metadata. This grants no BODY, current node/lease,
/// local binding or host execution permission; the caller still owns commit.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Offered {
    pub original: Stored,
    pub exposed_at: UtcTimestamp,
}

/// Actual new exposure event with its creating transaction still borrowed.
/// No constructor accepts Offered/Stored, a receipt or a state assertion.
/// This is server mutation lifetime only, not current caller/BODY/host proof.
#[must_use = "finish the same-transaction original composition before discarding this event"]
pub(crate) struct OriginalExposure<'scope, 'connection> {
    tx: &'scope mut Transaction<'connection, Postgres>,
    original: Stored,
    exposed_at: UtcTimestamp,
}

mod command;

impl<'scope, 'connection> OriginalExposure<'scope, 'connection> {
    pub(crate) fn stored(&self) -> &Stored {
        &self.original
    }

    pub(crate) fn exposed_at(&self) -> UtcTimestamp {
        self.exposed_at
    }

    /// Lend ONLY the actual creating transaction. Caller still owns all guards,
    /// commit/rollback and live gates; do not issue transaction-control SQL.
    pub(crate) fn transaction(&mut self) -> &mut Transaction<'connection, Postgres> {
        self.tx
    }

    /// One-way loss of the live event; these fields cannot recreate it.
    pub(crate) fn into_metadata(self) -> Offered {
        Offered {
            original: self.original,
            exposed_at: self.exposed_at,
        }
    }
}

#[must_use = "handle the original exposure or the same retained unexposed operation"]
pub(crate) enum OriginalExposureOutcome<'scope, 'connection> {
    Exposed(OriginalExposure<'scope, 'connection>),
    WindowClosed(Pending<'scope, 'connection>),
}

#[must_use = "commit the exposure data or dispose of the retained original private operation"]
pub(crate) enum ExposureOutcome<'scope, 'connection> {
    Exposed(Offered),
    /// Confirmed no exposure write; this is the SAME actual creating object.
    WindowClosed(Pending<'scope, 'connection>),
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

impl<'scope, 'connection> Pending<'scope, 'connection> {
    /// Original metadata only; copying it cannot copy this live transaction.
    pub(crate) fn stored(&self) -> &Stored {
        &self.original
    }

    async fn lock_unexposed(&mut self) -> Result<(), sqlx::Error> {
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
        Ok(())
    }

    /// Consume the actual fresh private operation on its creating transaction.
    /// No constructor accepts parsed state, telemetry absence or a boolean proof.
    /// Expiry does not invalidate this retained never-exposed cancellation, but
    /// any missing/invalid/exposed accounting aborts the caller composition.
    pub(crate) async fn release_unexposed(mut self) -> Result<Released, sqlx::Error> {
        self.lock_unexposed().await?;
        let original = &self.original;
        // The actual accounting lock is retained before sampling this SQL clock.
        // RETURNING provides canonical stored precision, never a Rust time echo.
        let (command_id, reservation_id, closed_at): (String, String, OffsetDateTime) =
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
            .await?;
        Ok(Released {
            command_id,
            reservation_id,
            closed_at: crate::db::decode_utc_timestamp(closed_at, "closed_at")?,
        })
    }

    /// Consume only the actual new private operation. Its exposure clock is
    /// sampled once after all actual locks, bounded to the immutable original
    /// dispatch window. Metadata is provisional; this method returns no body.
    /// A closed window keeps the original object available for private release.
    pub(crate) async fn expose(self) -> Result<ExposureOutcome<'scope, 'connection>, sqlx::Error> {
        Ok(match self.expose_original().await? {
            OriginalExposureOutcome::Exposed(original) => {
                ExposureOutcome::Exposed(original.into_metadata())
            }
            OriginalExposureOutcome::WindowClosed(original) => {
                ExposureOutcome::WindowClosed(original)
            }
        })
    }

    /// Retain the actual mutation and creating transaction for further original
    /// composition. No lookup/data value can construct this scoped event.
    pub(crate) async fn expose_original(
        mut self,
    ) -> Result<OriginalExposureOutcome<'scope, 'connection>, sqlx::Error> {
        self.lock_unexposed().await?;
        let stamp: Option<OffsetDateTime> = sqlx::query_scalar(
            "WITH exposure_clock AS MATERIALIZED (SELECT clock_timestamp() AS at)
             UPDATE mailbox_command_accounting a
             SET state='offered',exposed_at=exposure_clock.at
             FROM mailbox_commands c CROSS JOIN exposure_clock
             WHERE (c.tenant_id,c.command_id)=(a.tenant_id,a.command_id)
               AND a.tenant_id=$1 AND a.command_id=$2 AND c.reservation_id=$3
               AND a.state='reserved' AND a.exposed_at IS NULL AND a.received_at IS NULL
               AND exposure_clock.at>=a.recorded_at AND exposure_clock.at<c.expires_at
             RETURNING a.exposed_at",
        )
        .bind(&self.original.tenant_id)
        .bind(&self.original.command_id)
        .bind(&self.original.reservation_id)
        .fetch_optional(&mut **self.tx)
        .await?;
        match stamp {
            Some(stamp) => Ok(OriginalExposureOutcome::Exposed(OriginalExposure {
                tx: self.tx,
                original: self.original,
                exposed_at: crate::db::decode_utc_timestamp(stamp, "exposed_at")?,
            })),
            None => Ok(OriginalExposureOutcome::WindowClosed(self)),
        }
    }
}

#[cfg(test)]
use crate::pg_test_support;

#[cfg(test)]
mod tests;
