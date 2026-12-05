//! Guarded durable ordering DATA. This loan retains the actual caller and row;
//! it is not current permission, a claim result or an execution owner.

use super::{handle_in_caller, sources::Cursor, AuthorizationOutcome, Error, MailboxCaller};
use reasonbraid_core::{MailboxMessageRef, UtcTimestamp};
use sqlx::{postgres::PgRow, Row as _};

#[derive(Clone, PartialEq, Eq)]
struct Row {
    cursor_created_at: Option<UtcTimestamp>,
    cursor_message_id: Option<String>,
    authz_ref: String,
}

impl sqlx::FromRow<'_, PgRow> for Row {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            cursor_created_at: row
                .try_get::<Option<time::OffsetDateTime>, _>("cursor_created_at")?
                .map(|at| crate::db::decode_utc_timestamp(at, "cursor_created_at"))
                .transpose()?,
            cursor_message_id: row.try_get("cursor_message_id")?,
            authz_ref: row.try_get("authz_ref")?,
        })
    }
}

#[must_use = "finish or restore the actual scan position before its caller commits"]
pub(crate) struct Position<'scope, 'tx, 'connection> {
    caller: &'scope mut MailboxCaller<'tx, 'connection>,
    original: Option<Row>,
    current: Row,
}

#[must_use = "handle the guarded metadata loan or current denial"]
pub(crate) enum Open<'scope, 'tx, 'connection> {
    Opened(Position<'scope, 'tx, 'connection>),
    Denied { record_id: String, reason: String },
}

#[must_use = "finish the moved metadata loan or handle its actual denial"]
pub(crate) enum Move<'scope, 'tx, 'connection> {
    Moved(Position<'scope, 'tx, 'connection>),
    Denied { record_id: String, reason: String },
}

fn malformed() -> Error {
    sqlx::Error::Protocol("stored mailbox scan position is malformed".into()).into()
}

async fn current_handle(caller: &mut MailboxCaller<'_, '_>) -> Result<AuthorizationOutcome, Error> {
    let at = caller.revalidate().await?;
    handle_in_caller(caller, at).await
}

/// Call before lower allocation/root/source/handling/spend locks. A missing hint
/// may be seeded, never confused with missing original paid history. The current
/// caller retains its lease row as well as the actual existing/seeded position.
pub(crate) async fn open<'scope, 'tx, 'connection>(
    caller: &'scope mut MailboxCaller<'tx, 'connection>,
) -> Result<Open<'scope, 'tx, 'connection>, Error> {
    let authz = match current_handle(caller).await? {
        AuthorizationOutcome::Allowed { record_id, .. } => record_id,
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Open::Denied { record_id, reason })
        }
    };
    let tenant = caller.route().tenant_id().to_string();
    let recipient = caller.route().role_id().to_string();
    // RETURNING witnesses an actual seed, not a caller-supplied absence flag.
    let seeded: Option<String> = sqlx::query_scalar(
        "INSERT INTO mailbox_scan_positions(tenant_id,recipient_role,cursor_created_at,cursor_message_id,authz_ref)
         VALUES($1,$2,NULL,NULL,$3) ON CONFLICT DO NOTHING RETURNING recipient_role",
    ).bind(&tenant).bind(&recipient).bind(authz)
        .fetch_optional(&mut **caller.transaction()?).await?;
    let row: Row = sqlx::query_as(
        "SELECT cursor_created_at,cursor_message_id,authz_ref FROM mailbox_scan_positions
         WHERE tenant_id=$1 AND recipient_role=$2 FOR UPDATE",
    )
    .bind(&tenant)
    .bind(&recipient)
    .fetch_one(&mut **caller.transaction()?)
    .await?;
    let original = seeded.is_none().then(|| row.clone());
    let mut position = Position {
        caller,
        original,
        current: row,
    };
    // Neither the seed nor locking SELECT's earlier snapshot is current H.
    match current_handle(position.caller).await? {
        AuthorizationOutcome::Allowed { .. } => {
            let _ = position.cursor()?;
            Ok(Open::Opened(position))
        }
        AuthorizationOutcome::Denied { record_id, reason } => {
            position.restore_inner().await?;
            Ok(Open::Denied { record_id, reason })
        }
    }
}

impl<'scope, 'tx, 'connection> Position<'scope, 'tx, 'connection> {
    /// Lend only the retained actual caller. No pool, commit or guard upgrade.
    pub(crate) fn caller(&mut self) -> &mut MailboxCaller<'tx, 'connection> {
        self.caller
    }

    /// Exact stored timestamp/reference, with the actual caller's data scope.
    /// Even an imported cursor remains a lower-bound hint, never permission.
    pub(crate) fn cursor(&self) -> Result<Option<Cursor>, Error> {
        match (
            &self.current.cursor_created_at,
            &self.current.cursor_message_id,
        ) {
            (None, None) => Ok(None),
            (Some(at), Some(message)) => Ok(Some(Cursor::from_position(
                self.caller.route().tenant_id(),
                self.caller.route().role_id(),
                *at,
                MailboxMessageRef::new(message.clone()).map_err(|_| malformed())?,
            ))),
            _ => Err(malformed()),
        }
    }

    /// Before lower domain locks only. A later logical denial can restore the
    /// original position through this same retained row; dropping does no write.
    pub(crate) async fn advance(
        mut self,
        next: Option<&Cursor>,
    ) -> Result<Move<'scope, 'tx, 'connection>, Error> {
        let tenant = self.caller.route().tenant_id();
        let recipient = self.caller.route().role_id();
        if next.is_some_and(|cursor| !cursor.matches(tenant, recipient)) {
            return Err(Error::CursorScope);
        }
        let authz = match current_handle(self.caller).await? {
            AuthorizationOutcome::Allowed { record_id, .. } => record_id,
            AuthorizationOutcome::Denied { record_id, reason } => {
                self.restore_inner().await?;
                return Ok(Move::Denied { record_id, reason });
            }
        };
        let parts = next.map(Cursor::position);
        self.current = sqlx::query_as(
            "UPDATE mailbox_scan_positions SET cursor_created_at=$3,cursor_message_id=$4,authz_ref=$5
             WHERE tenant_id=$1 AND recipient_role=$2 RETURNING cursor_created_at,cursor_message_id,authz_ref",
        ).bind(tenant.to_string()).bind(recipient.to_string())
            .bind(parts.map(|(at, _)| crate::db::encode_utc_timestamp(at)).transpose()?)
            .bind(parts.map(|(_,message)| message.as_str()))
            .bind(authz).fetch_one(&mut **self.caller.transaction()?).await?;
        match current_handle(self.caller).await? {
            AuthorizationOutcome::Allowed { .. } => Ok(Move::Moved(self)),
            AuthorizationOutcome::Denied { record_id, reason } => {
                self.restore_inner().await?;
                Ok(Move::Denied { record_id, reason })
            }
        }
    }

    async fn restore_inner(&mut self) -> Result<(), Error> {
        let tenant = self.caller.route().tenant_id().to_string();
        let recipient = self.caller.route().role_id().to_string();
        let changed = if let Some(original) = &self.original {
            if self.current == *original {
                return Ok(());
            }
            sqlx::query(
                "UPDATE mailbox_scan_positions SET cursor_created_at=$3,cursor_message_id=$4,authz_ref=$5
                 WHERE tenant_id=$1 AND recipient_role=$2",
            ).bind(&tenant).bind(&recipient)
                .bind(original.cursor_created_at.map(crate::db::encode_utc_timestamp).transpose()?)
                .bind(&original.cursor_message_id).bind(&original.authz_ref)
                .execute(&mut **self.caller.transaction()?).await?.rows_affected()
        } else {
            sqlx::query(
                "DELETE FROM mailbox_scan_positions WHERE tenant_id=$1 AND recipient_role=$2",
            )
            .bind(&tenant)
            .bind(&recipient)
            .execute(&mut **self.caller.transaction()?)
            .await?
            .rows_affected()
        };
        if changed != 1 {
            return Err(malformed());
        }
        Ok(())
    }

    /// Restore logical data/absence after a later denial; no grant is recreated.
    /// The row is already held, so this takes no new higher lock after domain work.
    pub(crate) async fn restore(mut self) -> Result<(), Error> {
        self.restore_inner().await
    }

    /// Release only the Rust loan. Actual row/tenant/lease locks remain owned by
    /// the original transaction until its runner confirms commit or rollback.
    pub(crate) fn finish(self) {}
}
