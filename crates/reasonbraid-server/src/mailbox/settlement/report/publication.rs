//! Original reply/quota/ACK on a caller transaction; no terminal acceptance.

use super::super::{lock_original_in_tx, Scope};
use crate::authority::{transaction::GuardError, GuardMode, TenantTransaction};
use crate::messages::{Draft, SendError, SendOutcome, SendRefusal, Stored};
use reasonbraid_core::{
    AuthorizationRecordId, GrantSubject, MailboxNoReplyReason, MailboxOutcome, MailboxReport,
    TenantId, UtcTimestamp,
};
use sqlx::{Postgres, Transaction};

#[derive(Debug)]
pub(crate) enum Error {
    Guard(GuardError),
    Send(SendError),
    Storage(sqlx::Error),
    CallerBinding,
    RollbackRequired,
}
impl From<GuardError> for Error {
    fn from(value: GuardError) -> Self {
        Self::Guard(value)
    }
}
impl From<sqlx::Error> for Error {
    fn from(value: sqlx::Error) -> Self {
        Self::Storage(value)
    }
}
impl From<SendError> for Error {
    fn from(value: SendError) -> Self {
        Self::Send(value)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Guard(error) => write!(f, "{error}"),
            Self::Send(error) => write!(f, "{error:?}"),
            Self::Storage(error) => write!(f, "{error}"),
            Self::CallerBinding => f.write_str("original publication caller binding differs"),
            Self::RollbackRequired => {
                f.write_str("whole original publication transaction requires rollback")
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Published {
    pub message: Stored,
    pub authz_ref: AuthorizationRecordId,
}
#[derive(Debug)]
pub(crate) enum Outcome {
    Published(Box<Published>),
    Refused(MailboxNoReplyReason),
    Incomplete,
}

/// Server-derived selectors only, not cached eligibility, caller or host proof.
/// Every check reads actual retained rows again at the final post-quota instant.
pub(crate) struct Original {
    tenant: TenantId,
    node: String,
    command: String,
    input: String,
    recipient: String,
    receiver: String,
    root: String,
    key: String,
}
impl Original {
    pub(in crate::mailbox::settlement) async fn from_locked(
        tenant: TenantId,
        locked: &mut super::super::Locked<'_, '_>,
    ) -> Result<Option<Self>, Error> {
        let receiver:Option<String>=sqlx::query_scalar("SELECT m.sender_id FROM role_messages m JOIN agent_roles sender ON (sender.tenant_id,sender.role_id)=(m.tenant_id,m.sender_id) WHERE m.tenant_id=$1 AND m.message_id=$2 AND m.recipient_role=$3")
            .bind(&locked.tenant).bind(&locked.route.input_message_id).bind(&locked.route.recipient_role).fetch_optional(&mut **locked.tx).await?;
        let Some(receiver) = receiver else {
            return Ok(None);
        };
        Ok(Some(Original {
            tenant,
            node: locked.node.clone(),
            command: locked.command.clone(),
            input: locked.route.input_message_id.clone(),
            recipient: locked.route.recipient_role.clone(),
            receiver,
            root: locked
                .route
                .root_message_id
                .clone()
                .ok_or(Error::RollbackRequired)?,
            key: format!("mailbox-reply:{}", locked.command),
        }))
    }
    pub(super) fn draft<'a>(&'a self, body: &'a str) -> Draft<'a> {
        Draft {
            recipient_role: &self.receiver,
            kind: "reply",
            body,
            reply_to: Some(&self.input),
            idempotency_key: &self.key,
            expires_in_seconds: None,
        }
    }
    pub(crate) fn tenant(&self) -> TenantId {
        self.tenant
    }
    pub(crate) fn matches_caller(&self, principal: &GrantSubject) -> bool {
        self.matches_sender(&principal.id_string())
    }
    pub(crate) fn matches_sender(&self, sender: &str) -> bool {
        sender == self.recipient
    }

    pub(crate) async fn check_in_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        at: UtcTimestamp,
    ) -> Result<Option<MailboxNoReplyReason>, sqlx::Error> {
        #[derive(sqlx::FromRow)]
        struct Current {
            same_source: bool,
            input_acked: bool,
            input_live: bool,
            policy_live: bool,
            root_live: bool,
            source_refused: bool,
            answered: bool,
        }
        let current:Option<Current>=sqlx::query_as(
            "SELECT (m.sender_id=$5 AND m.kind IN ('question','bug_report','feature_request','reply','other')
                      AND m.thread_id IS NULL AND sha256(convert_to(m.body,'UTF8'))=c.input_body_sha256) AS same_source,
             m.acknowledged_at IS NOT NULL AS input_acked,
             (m.created_at<=$4 AND $4<m.expires_at) AS input_live,
             (allocation.policy_version=c.policy_version AND p.enabled AND p.issued_at<=$4 AND $4<p.expires_at) AS policy_live,
             (l.root_message_id=$6 AND root.issued_at<=$4 AND $4<root.expires_at
              AND l.input_depth IS NOT NULL AND l.input_depth>=0 AND l.input_depth<root_policy.max_reply_depth) AS root_live,
             EXISTS(SELECT 1 FROM message_refusals f WHERE f.tenant_id=c.tenant_id AND f.recipient_role=c.recipient_role AND f.sender_id IN(m.sender_id,'*')) AS source_refused,
             EXISTS(SELECT 1 FROM mailbox_answers ans WHERE (ans.tenant_id,ans.input_message_id,ans.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)) AS answered
             FROM mailbox_commands c JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
             JOIN agent_roles sender ON (sender.tenant_id,sender.role_id)=(m.tenant_id,m.sender_id)
             JOIN mailbox_allocations allocation ON (allocation.tenant_id,allocation.recipient_role)=(c.tenant_id,c.recipient_role)
             JOIN mailbox_policy_versions p ON (p.tenant_id,p.recipient_role,p.policy_version)=(allocation.tenant_id,allocation.recipient_role,allocation.policy_version)
             JOIN mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
             JOIN mailbox_roots root ON (root.tenant_id,root.root_message_id)=(l.tenant_id,l.root_message_id)
             JOIN mailbox_policy_versions root_policy ON (root_policy.tenant_id,root_policy.recipient_role,root_policy.policy_version)=(root.tenant_id,root.founder_role,root.policy_version)
             WHERE c.tenant_id=$1 AND c.command_id=$2 AND c.node_id=$3",
        )
            .bind(self.tenant.to_string())
            .bind(&self.command)
            .bind(&self.node)
            .bind(crate::db::encode_utc_timestamp(at)?)
            .bind(&self.receiver)
            .bind(&self.root)
            .fetch_optional(&mut **tx).await?;
        let Some(current) = current else {
            return Err(sqlx::Error::Protocol(
                "original publication history is incomplete".into(),
            ));
        };
        use MailboxNoReplyReason::*;
        Ok(if !current.same_source {
            Some(ReplyRefused)
        } else if current.input_acked {
            Some(InputAcknowledged)
        } else if !current.input_live {
            Some(InputExpired)
        } else if !current.policy_live || !current.root_live {
            Some(PolicyChanged)
        } else if current.source_refused || current.answered {
            Some(ReplyRefused)
        } else {
            None
        })
    }
}

/// Actual caller principal is authenticated independently, not reconstructed
/// from the original command. Node/lease/local binding and original host proof
/// remain caller/endpoint/producer premises, rechecked after waits before commit.
/// This creates provisional reply/quota/ACK only, no terminal record or commit.
/// On Error the caller MUST roll back everything, then reconcile SAME report.
// Composed by private terminal completion; the production route remains unmounted.
pub(crate) async fn publish_in_tx(
    context: &mut TenantTransaction<'_>,
    principal: &GrantSubject,
    scope: &Scope,
    report: &MailboxReport,
) -> Result<Outcome, Error> {
    crate::messages::send::handling::check_caller(context, scope.tenant, principal).await?;
    let MailboxOutcome::Answer { body } = &report.outcome else {
        return Ok(Outcome::Incomplete);
    };
    let source = {
        let tx = context.transaction(scope.tenant, GuardMode::Shared)?;
        let mut locked = match lock_original_in_tx(tx, scope, report.command_id).await? {
            Ok(locked) => locked,
            Err(_) => return Ok(Outcome::Incomplete),
        };
        if !matches!(locked.current.state.as_str(), "offered" | "received") {
            return Ok(Outcome::Incomplete);
        }
        if principal.id_string() != locked.route.recipient_role {
            return Err(Error::CallerBinding);
        }
        match Original::from_locked(scope.tenant, &mut locked).await? {
            Some(source) => source,
            None => return Ok(Outcome::Refused(MailboxNoReplyReason::ReplyRefused)),
        }
    };
    let draft = Draft {
        recipient_role: &source.receiver,
        kind: "reply",
        body: body.as_str(),
        reply_to: Some(&source.input),
        idempotency_key: &source.key,
        expires_in_seconds: None,
    };
    let sent = crate::messages::send::handling::send_original_in_tx(
        context,
        scope.tenant,
        principal,
        &source,
        &draft,
    )
    .await;
    let sent = match sent {
        Err(SendError::Handling(crate::messages::send::handling::Error::Retired(_))) => {
            return Ok(Outcome::Refused(MailboxNoReplyReason::RoleRetired))
        }
        other => other?,
    };
    let (message, at, authz_ref) = match sent {
        SendOutcome::Inserted {
            message,
            at,
            authz_ref,
            ..
        } => (message, at, authz_ref),
        SendOutcome::Existing { .. } => {
            return Ok(Outcome::Refused(MailboxNoReplyReason::ReplyRefused))
        }
        SendOutcome::KeyConflict { .. } | SendOutcome::AdjudicatedRefusal { .. } => {
            return Err(Error::RollbackRequired)
        }
        SendOutcome::Refused(reason) => {
            return Ok(Outcome::Refused(match reason {
                SendRefusal::Original(reason) => reason,
                SendRefusal::Authorization { .. } => MailboxNoReplyReason::AuthorityRevoked,
                SendRefusal::RecipientRetired => MailboxNoReplyReason::RoleRetired,
                SendRefusal::QuotaExceeded { .. } | SendRefusal::QuotaUnconfigured { .. } => {
                    MailboxNoReplyReason::ReplyQuotaUnavailable
                }
                SendRefusal::RecipientMissing
                | SendRefusal::ReplyInvisible { .. }
                | SendRefusal::RecipientRefuses => MailboxNoReplyReason::ReplyRefused,
                SendRefusal::InvalidDraft(_) => return Err(Error::RollbackRequired),
            }))
        }
    };
    // SAME actual fresh send decision time, never BEGIN or a caller timestamp.
    // The input was already locked before quota; this may not overwrite a manual ACK.
    let tx = context.transaction(scope.tenant, GuardMode::Shared)?;
    let updated=sqlx::query("UPDATE role_messages SET acknowledged_at=$4 WHERE tenant_id=$1 AND message_id=$2 AND recipient_role=$3 AND acknowledged_at IS NULL AND created_at<=$4 AND $4<expires_at")
        .bind(scope.tenant.to_string()).bind(&source.input).bind(&source.recipient).bind(crate::db::encode_utc_timestamp(at)?)
        .execute(&mut **tx).await?;
    if updated.rows_affected() != 1 {
        return Err(Error::RollbackRequired);
    }
    let authz_ref = authz_ref
        .parse()
        .map_err(|_| sqlx::Error::Protocol("invalid generated send audit identity".into()))?;
    Ok(Outcome::Published(Box::new(Published {
        message,
        authz_ref,
    })))
}

#[cfg(test)]
pub(crate) mod tests;
