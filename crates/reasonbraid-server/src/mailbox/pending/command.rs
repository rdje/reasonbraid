//! Original-only projection on the retained creating transaction. Returned core
//! DATA supplies no host execution owner; the caller must finish its live gates.
use super::OriginalExposure;
use reasonbraid_core::{
    MailboxBody, MailboxCommandData, MailboxCommandParts, MailboxInputMessage, MailboxLimits,
    MailboxLimitsParts, MailboxMessageParts, MailboxMessageRef, MailboxReservationParts,
    MailboxResources, MailboxRootParts, MAX_MAILBOX_BODY_BYTES,
};
use sqlx::types::Json;
use std::num::{NonZeroU32, NonZeroU64};
use time::OffsetDateTime;

#[derive(sqlx::FromRow)]
struct Source {
    sender_id: String,
    kind: String,
    body: String,
    reply_to: Option<String>,
    created_at: OffsetDateTime,
    expires_at: OffsetDateTime,
    input_depth: i64,
    root_message_id: String,
    root_issued_at: OffsetDateTime,
    root_expires_at: OffsetDateTime,
    per_attempt: Json<MailboxResources>,
    per_root: Json<MailboxResources>,
    max_reply_depth: i64,
    max_concurrent: i64,
}
fn malformed() -> sqlx::Error {
    sqlx::Error::Protocol("original mailbox command projection is incomplete".into())
}
impl OriginalExposure<'_, '_> {
    /// Consume only the actual original event. No Stored/Offer lookup can call
    /// this method. The authenticated factory still owns post-callback current
    /// caller/H/window checks and confirmed commit before returning any BODY.
    pub(crate) async fn into_command(self) -> Result<MailboxCommandData, sqlx::Error> {
        let original = self.original;
        let source:Option<Source>=sqlx::query_as(
            "SELECT m.sender_id,m.kind,m.body,m.reply_to,m.created_at,m.expires_at,
                    l.input_depth,l.root_message_id,r.issued_at AS root_issued_at,r.expires_at AS root_expires_at,
                    p.per_attempt,rp.per_root,rp.max_reply_depth,rp.max_concurrent
             FROM mailbox_commands c
             JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
             JOIN mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
             JOIN mailbox_roots r ON (r.tenant_id,r.root_message_id)=(l.tenant_id,l.root_message_id)
             JOIN mailbox_policy_versions p ON (p.tenant_id,p.recipient_role,p.policy_version)=(c.tenant_id,c.recipient_role,c.policy_version)
             JOIN mailbox_policy_versions rp ON (rp.tenant_id,rp.recipient_role,rp.policy_version)=(r.tenant_id,r.founder_role,r.policy_version)
             JOIN mailbox_command_accounting a ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id)
             JOIN mailbox_local_bindings b ON (b.tenant_id,b.command_id)=(c.tenant_id,c.command_id)
             WHERE c.tenant_id=$1 AND c.command_id=$2
               AND a.state='offered' AND a.exposed_at=$3 AND mailbox_accounting_row_valid(a,c)
               AND b.node_id=c.node_id AND b.lease_epoch=c.lease_epoch AND b.bound_at=$3
               AND c.input_body_sha256=sha256(convert_to(m.body,'UTF8'))
               AND octet_length(m.body) BETWEEN 1 AND $4
               AND m.acknowledged_at IS NULL",
        )
            .bind(&original.tenant_id)
            .bind(&original.command_id)
            .bind(crate::db::encode_utc_timestamp(self.exposed_at)?)
            .bind(MAX_MAILBOX_BODY_BYTES as i64)
            .fetch_optional(&mut **self.tx).await?;
        let source = source.ok_or_else(malformed)?;
        if source.per_attempt != original.held || source.root_message_id != original.root_message_id
        {
            return Err(malformed());
        }
        let input = MailboxInputMessage::try_from(MailboxMessageParts {
            tenant_id: original.tenant_id.parse().map_err(|_| malformed())?,
            message_id: MailboxMessageRef::new(original.input_message_id)
                .map_err(|_| malformed())?,
            sender_role: source.sender_id.parse().map_err(|_| malformed())?,
            recipient_role: original.recipient_role.parse().map_err(|_| malformed())?,
            kind: serde_json::from_value(serde_json::Value::String(source.kind))
                .map_err(|_| malformed())?,
            body: MailboxBody::new(source.body).map_err(|_| malformed())?,
            reply_to: source
                .reply_to
                .map(MailboxMessageRef::new)
                .transpose()
                .map_err(|_| malformed())?,
            created_at: crate::db::decode_utc_timestamp(source.created_at, "created_at")?,
            expires_at: crate::db::decode_utc_timestamp(source.expires_at, "expires_at")?,
        })
        .map_err(|_| malformed())?;
        let limits = MailboxLimits::try_from(MailboxLimitsParts {
            // This attempt's captured recipient ceiling, not the founding
            // recipient's per-attempt ceiling. Aggregate/depth/slots/window
            // retain the immutable original root's provenance.
            per_attempt: source.per_attempt.0,
            per_root: source.per_root.0,
            max_reply_depth: source.max_reply_depth.try_into().map_err(|_| malformed())?,
            max_concurrent: NonZeroU32::new(
                source.max_concurrent.try_into().map_err(|_| malformed())?,
            )
            .ok_or_else(malformed)?,
            issued_at: crate::db::decode_utc_timestamp(source.root_issued_at, "root_issued_at")?,
            expires_at: crate::db::decode_utc_timestamp(source.root_expires_at, "root_expires_at")?,
        })
        .map_err(|_| malformed())?;
        MailboxCommandData::try_from(MailboxCommandParts {
            command_id: original.command_id.parse().map_err(|_| malformed())?,
            input,
            root: MailboxRootParts {
                root_message_id: MailboxMessageRef::new(original.root_message_id)
                    .map_err(|_| malformed())?,
                input_depth: source.input_depth.try_into().map_err(|_| malformed())?,
                limits,
            },
            reservation: MailboxReservationParts {
                reservation_id: original.reservation_id.parse().map_err(|_| malformed())?,
                held: original.held.0,
                issued_at: original.issued_at.into(),
                expires_at: original.expires_at.into(),
            },
            policy_version: NonZeroU64::new(
                original
                    .policy_version
                    .try_into()
                    .map_err(|_| malformed())?,
            )
            .ok_or_else(malformed)?,
            authorization_id: original.authz_ref.parse().map_err(|_| malformed())?,
            lease_epoch: original.lease_epoch,
        })
        .map_err(|_| malformed())
    }
}
