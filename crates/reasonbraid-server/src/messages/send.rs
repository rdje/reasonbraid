//! Shared send admission on a caller-owned, guarded transaction.

use reasonbraid_core::{
    actor_handle_for_subject, GrantAction, GrantSubject, MailboxNoReplyReason, ResourceTarget,
    TenantId, UtcTimestamp,
};
use sqlx::{Postgres, Transaction};

use super::{Draft, Stored};
use crate::authority::{self, AuthorizationOutcome, CommandAuthz};
use crate::quota::QuotaError;

pub(crate) mod adjudication;
pub(crate) mod delegation;
pub(crate) mod handling;

/// Provisional data only. The caller owns commit or collision rollback.
/// Existing is a key lookup, not a fingerprint-matched replay or host proof.
#[derive(Debug)]
pub(crate) enum SendOutcome {
    Inserted {
        message: Stored,
        at: UtcTimestamp,
        authz_ref: String,
        administrative_ref: Option<String>,
    },
    Existing {
        message: Stored,
        at: UtcTimestamp,
        administrative_ref: Option<String>,
    },
    KeyConflict {
        at: UtcTimestamp,
    },
    Refused(SendRefusal),
    AdjudicatedRefusal {
        administrative_ref: String,
        at: UtcTimestamp,
        reason: SendRefusal,
    },
}
impl SendOutcome {
    fn refused(reason: SendRefusal, administrative_ref: Option<String>, at: UtcTimestamp) -> Self {
        match administrative_ref {
            Some(administrative_ref) => Self::AdjudicatedRefusal {
                administrative_ref,
                at,
                reason,
            },
            None => Self::Refused(reason),
        }
    }
}

/// Logical refusals whose existing audit/denial effects may commit with the
/// caller's chosen outcome. Storage failures are deliberately separate.
#[derive(Debug)]
pub(crate) enum SendRefusal {
    InvalidDraft(super::Refusal),
    Authorization {
        reason: String,
        record_id: String,
    },
    RecipientMissing,
    RecipientRetired,
    ReplyInvisible {
        message_id: String,
    },
    RecipientRefuses,
    QuotaExceeded {
        ceiling: i64,
        window_seconds: i64,
    },
    QuotaUnconfigured {
        scope_kind: String,
        scope_id: String,
    },
    Original(MailboxNoReplyReason),
}

#[derive(Debug)]
pub(crate) enum SendError {
    Storage(sqlx::Error),
    QuotaStorage(sqlx::Error),
    Delegation(delegation::Error),
    Handling(handling::Error),
}

impl From<delegation::Error> for SendError {
    fn from(error: delegation::Error) -> Self {
        Self::Delegation(error)
    }
}

impl From<handling::Error> for SendError {
    fn from(error: handling::Error) -> Self {
        Self::Handling(error)
    }
}

impl From<authority::transaction::GuardError> for SendError {
    fn from(error: authority::transaction::GuardError) -> Self {
        delegation::Error::Guard(error).into()
    }
}

enum Identity<'a> {
    Direct(&'a GrantSubject),
    Delegated(&'a delegation::Checked<'a>),
    Handling(&'a handling::Checked<'a>),
    Adjudicated(&'a adjudication::Checked<'a>),
    Correction {
        caller: &'a adjudication::Checked<'a>,
        source: &'a crate::mailbox::settlement::report::publication::Original,
    },
    Original {
        caller: &'a handling::Checked<'a>,
        source: &'a crate::mailbox::settlement::report::publication::Original,
    },
}

enum Admission {
    Allowed {
        record_id: String,
        administrative_ref: Option<String>,
    },
    Refused {
        reason: SendRefusal,
        administrative_ref: Option<String>,
    },
}

impl Identity<'_> {
    fn sender(&self) -> String {
        match self {
            Self::Direct(principal) => principal.id_string(),
            Self::Delegated(checked) => checked.sender(),
            Self::Handling(checked) => checked.sender(),
            Self::Adjudicated(checked)
            | Self::Correction {
                caller: checked, ..
            } => checked.sender(),
            Self::Original { caller, .. } => caller.sender(),
        }
    }

    fn command(&self, tenant: TenantId) -> CommandAuthz {
        match self {
            Self::Direct(principal) => CommandAuthz {
                actor: actor_handle_for_subject(principal),
                principal: (*principal).clone(),
                delegation: None,
                action: GrantAction::MessageSend,
                target: ResourceTarget::Tenant { tenant_id: tenant },
            },
            Self::Delegated(checked) => checked.command(tenant),
            Self::Handling(checked) => checked.command(tenant),
            Self::Adjudicated(checked)
            | Self::Correction {
                caller: checked, ..
            } => checked.command(tenant),
            Self::Original { caller, .. } => caller.command(tenant),
        }
    }

    async fn validate(&self, tx: &mut Transaction<'_, Postgres>) -> Result<(), SendError> {
        if let Self::Delegated(checked) = self {
            checked.validate(tx).await?;
        }
        if let Self::Adjudicated(checked)
        | Self::Correction {
            caller: checked, ..
        } = self
        {
            checked.validate(tx).await?;
        }
        if let Self::Handling(checked) = self {
            checked.validate(tx).await?;
        }
        if let Self::Original { caller, .. } = self {
            caller.validate(tx).await?;
        }
        Ok(())
    }

    async fn admit(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        command: &CommandAuthz,
        at: UtcTimestamp,
    ) -> Result<Admission, SendError> {
        if let Self::Original { source, .. } = self {
            if let Some(reason) = source.check_in_tx(tx, at).await? {
                return Ok(Admission::Refused {
                    reason: SendRefusal::Original(reason),
                    administrative_ref: None,
                });
            }
        }
        let handling = match self {
            Self::Handling(checked) => Some(*checked),
            Self::Original { caller, .. } => Some(*caller),
            _ => None,
        };
        if let Some(checked) = handling {
            let mut handle = checked.command(*command.target.tenant_id());
            handle.action = GrantAction::MessageHandle;
            // Both actions use this SAME advancing instant sampled after the
            // actual waits. A prior Handle allowance is never carried forward.
            let result = authorize(tx, &handle, at).await?;
            if matches!(result, Admission::Refused { .. }) {
                return Ok(result);
            }
        }
        let administrative_ref = if let Self::Adjudicated(checked)
        | Self::Correction {
            caller: checked, ..
        } = self
        {
            let administrative = checked.administrative(*command.target.tenant_id());
            match authorize(tx, &administrative, at).await? {
                Admission::Allowed { record_id, .. } => Some(record_id),
                refused => return Ok(refused),
            }
        } else {
            None
        };
        if let Self::Correction { source, .. } = self {
            if let Some(reason) = source.check_in_tx(tx, at).await? {
                return Ok(Admission::Refused {
                    reason: SendRefusal::Original(reason),
                    administrative_ref,
                });
            }
        }
        match authorize(tx, command, at).await? {
            Admission::Allowed { record_id, .. } => Ok(Admission::Allowed {
                record_id,
                administrative_ref,
            }),
            Admission::Refused { reason, .. } => Ok(Admission::Refused {
                reason,
                administrative_ref,
            }),
        }
    }
}

async fn authorize(
    tx: &mut Transaction<'_, Postgres>,
    command: &CommandAuthz,
    at: UtcTimestamp,
) -> Result<Admission, SendError> {
    match authority::authorize_in_tx(&mut **tx, command, at).await? {
        AuthorizationOutcome::Denied { reason, record_id } => {
            crate::telemetry::metrics().incr("authorization_denials");
            Ok(Admission::Refused {
                reason: SendRefusal::Authorization { reason, record_id },
                administrative_ref: None,
            })
        }
        AuthorizationOutcome::Allowed { record_id, .. } => Ok(Admission::Allowed {
            record_id,
            administrative_ref: None,
        }),
    }
}

impl From<sqlx::Error> for SendError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error)
    }
}

/// Captured conversation data, never an admission or execution permit.
#[derive(sqlx::FromRow)]
struct ParentLineage {
    root_message_id: String,
    input_depth: Option<i64>,
}

/// The caller retains the actual tenant authority guard and authenticates the
/// derived principal; these parameters are not identity or guard proof. This
/// helper evaluates MessageSend but does not grant MessageHandle or establish
/// original producer/completion custody. It never commits, rolls back, acquires
/// a pool connection or calls HTTP. Error aborts the composition; KeyConflict
/// requires caller rollback before a scoped key readback/payload comparison.
pub(crate) async fn send_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: TenantId,
    principal: &GrantSubject,
    draft: &Draft<'_>,
) -> Result<SendOutcome, SendError> {
    send_with_identity_in_tx(tx, tenant_id, Identity::Direct(principal), draft).await
}

async fn send_with_identity_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: TenantId,
    identity: Identity<'_>,
    draft: &Draft<'_>,
) -> Result<SendOutcome, SendError> {
    let ttl = match super::check(draft) {
        Ok(ttl) => ttl,
        Err(refusal) => return Ok(SendOutcome::Refused(SendRefusal::InvalidDraft(refusal))),
    };
    let tenant = tenant_id.to_string();
    let sender = identity.sender();
    identity.validate(tx).await?;
    let at = authority::transaction::database_now_utc_in_tx(tx).await?;
    let command = identity.command(tenant_id);
    // Stored messages have no original-delegate caller or handling admission
    // binding. These lookups pass their current conjunction before cached content.
    // Direct authenticated-principal replay keeps its historical behavior.
    let initial_administrative_ref = if !matches!(identity, Identity::Direct(_)) {
        match identity.admit(tx, &command, at).await? {
            Admission::Allowed {
                administrative_ref, ..
            } => administrative_ref,
            Admission::Refused {
                reason,
                administrative_ref,
            } => return Ok(SendOutcome::refused(reason, administrative_ref, at)),
        }
    } else {
        None
    };
    if let Some(message) = super::by_key(tx, &tenant, &sender, draft.idempotency_key).await? {
        return Ok(SendOutcome::Existing {
            message,
            at,
            administrative_ref: initial_administrative_ref,
        });
    }
    // Completion takes root before quota. Capture a visible parent's immutable
    // lineage and retain that actual root lock in the same order. If absent,
    // keep the absence: discovering a new root after the quota wait would invert
    // the order. A later admission can separately catch up real ancestry.
    let parent_lineage = if draft.kind == "reply" {
        sqlx::query_as::<_, ParentLineage>(
            "SELECT l.root_message_id,l.input_depth
             FROM role_messages m JOIN mailbox_message_lineage l
               ON (l.tenant_id,l.message_id,l.recipient_role)=
                  (m.tenant_id,m.message_id,m.recipient_role)
             JOIN mailbox_roots r
               ON (r.tenant_id,r.root_message_id)=(l.tenant_id,l.root_message_id)
             WHERE m.tenant_id=$1 AND m.message_id=$2
               AND (m.sender_id=$3 OR m.recipient_role=$3) FOR UPDATE OF r",
        )
        .bind(&tenant)
        .bind(draft.reply_to)
        .bind(&sender)
        .fetch_optional(&mut **tx)
        .await?
    } else {
        None
    };
    let configured = crate::quota::lock_sender_in_tx(tx, &tenant, &sender).await?;
    identity.validate(tx).await?;
    let at = authority::transaction::database_now_utc_in_tx(tx).await?;
    let (authz_ref, administrative_ref) = match identity.admit(tx, &command, at).await? {
        Admission::Allowed {
            record_id,
            administrative_ref,
        } => (record_id, administrative_ref),
        Admission::Refused {
            reason,
            administrative_ref,
        } => return Ok(SendOutcome::refused(reason, administrative_ref, at)),
    };
    if !super::recipient_in_tenant(tx, &tenant, draft.recipient_role).await? {
        return Ok(SendOutcome::refused(
            SendRefusal::RecipientMissing,
            administrative_ref,
            at,
        ));
    }
    if authority::role_retired(tx, draft.recipient_role).await? {
        return Ok(SendOutcome::refused(
            SendRefusal::RecipientRetired,
            administrative_ref,
            at,
        ));
    }
    if let Some(reply_to) = draft.reply_to {
        if !super::visible_to(tx, &tenant, &sender, reply_to).await? {
            return Ok(SendOutcome::refused(
                SendRefusal::ReplyInvisible {
                    message_id: reply_to.to_owned(),
                },
                administrative_ref,
                at,
            ));
        }
    }
    if super::refuses(tx, &tenant, draft.recipient_role, &sender).await? {
        return Ok(SendOutcome::refused(
            SendRefusal::RecipientRefuses,
            administrative_ref,
            at,
        ));
    }
    let quota = if configured {
        crate::quota::check_in_tx(&mut **tx, &tenant, crate::quota::SCOPE_SENDER, &sender, at).await
    } else {
        Err(QuotaError::Unconfigured {
            scope_kind: crate::quota::SCOPE_SENDER.to_owned(),
            scope_id: sender.clone(),
        })
    };
    if let Err(refusal) = quota {
        let refusal = match refusal {
            QuotaError::Exceeded {
                ceiling,
                window_seconds,
            } => SendRefusal::QuotaExceeded {
                ceiling,
                window_seconds,
            },
            QuotaError::Unconfigured {
                scope_kind,
                scope_id,
            } => SendRefusal::QuotaUnconfigured {
                scope_kind,
                scope_id,
            },
            QuotaError::Storage(error) => return Err(SendError::QuotaStorage(error)),
        };
        return Ok(SendOutcome::refused(refusal, administrative_ref, at));
    }
    match super::insert(tx, &tenant, &sender, draft, ttl, at).await? {
        Some(message) => {
            if let Some(parent) = parent_lineage {
                let depth = parent
                    .input_depth
                    .and_then(|depth| u32::try_from(depth).ok())
                    .and_then(|depth| depth.checked_add(1))
                    .map(i64::from);
                // Source identity/time are read from our actual inserted row.
                // Manual mail remains available past automatic root limits;
                // overflow or an inherited stop stays NULL, never a fresh root.
                sqlx::query(
                    "INSERT INTO mailbox_message_lineage
                     (tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at)
                     SELECT tenant_id,message_id,recipient_role,$4,$5,created_at
                     FROM role_messages WHERE tenant_id=$1 AND message_id=$2 AND recipient_role=$3",
                )
                .bind(&tenant)
                .bind(&message.message_id)
                .bind(&message.recipient_role)
                .bind(parent.root_message_id)
                .bind(depth)
                .execute(&mut **tx)
                .await?;
            }
            Ok(SendOutcome::Inserted {
                message,
                at,
                authz_ref,
                administrative_ref,
            })
        }
        None => Ok(SendOutcome::KeyConflict { at }),
    }
}

#[cfg(test)]
use crate::pg_test_support;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use sqlx::{Executor, PgPool};
    use std::sync::Arc;

    pub(super) async fn enroll(client: &reqwest::Client, base: &str, body: Value) -> Value {
        let response = client
            .post(format!("{base}/v1/enrollments"))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        response.json().await.unwrap()
    }

    async fn send_http(
        client: &reqwest::Client,
        base: &str,
        sender: &str,
        body: Value,
    ) -> (u16, Value) {
        let response = client
            .post(format!("{base}/v1/messages"))
            .header(crate::PRINCIPAL_HEADER, sender)
            .json(&body)
            .send()
            .await
            .unwrap();
        (response.status().as_u16(), response.json().await.unwrap())
    }

    async fn effects<'e, E>(
        executor: E,
        tenant: &str,
        sender: &str,
        actor: &str,
        input: &str,
    ) -> (i64, i64, i64, bool)
    where
        E: Executor<'e, Database = Postgres>,
    {
        sqlx::query_as(
            "SELECT
             (SELECT count(*) FROM authorization_records
               WHERE tenant_id=$1 AND actor=$3 AND action='message_send'),
             (SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id=e.quota_id
               WHERE q.tenant_id=$1 AND q.scope_kind='sender' AND q.scope_id=$2),
             (SELECT count(*) FROM role_messages WHERE tenant_id=$1 AND sender_id=$2),
             (SELECT acknowledged_at IS NOT NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$4)",
        ).bind(tenant).bind(sender).bind(actor).bind(input).fetch_one(executor).await.unwrap()
    }

    #[tokio::test]
    async fn caller_composes_reply_quota_and_ack_before_commit() {
        let Some(pool): Option<PgPool> = pg_test_support::pool().await else {
            return;
        };
        sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let ca = Arc::new(crate::ca::ensure_server_ca(&pool).await.unwrap());
        let router = crate::api_router(pool.clone()).merge(crate::node_router(pool.clone(), ca));
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let client = reqwest::Client::new();
        let admin = enroll(
            &client,
            &base,
            json!({"kind":"human","name":"send-composition"}),
        )
        .await;
        let tenant = admin["tenant_id"].as_str().unwrap();
        let tenant_id: TenantId = tenant.parse().unwrap();
        let a = enroll(
            &client,
            &base,
            json!({"kind":"role","name":"compose-a","tenant_id":tenant}),
        )
        .await;
        let b = enroll(
            &client,
            &base,
            json!({"kind":"role","name":"compose-b","tenant_id":tenant}),
        )
        .await;
        let sender = a["principal_id"].as_str().unwrap();
        let recipient = b["principal_id"].as_str().unwrap();
        let principal = GrantSubject::Role(sender.parse().unwrap());
        let actor = actor_handle_for_subject(&principal).to_string();
        let (status, source) = send_http(
            &client,
            &base,
            recipient,
            json!({
                "recipient_role":sender,"kind":"question","body":"which build?",
                "idempotency_key":"compose-input"
            }),
        )
        .await;
        assert_eq!(status, 201, "{source}");
        let input = source["message_id"].as_str().unwrap();
        let body = "  exact é🦀\nanswer  ";
        let draft = Draft {
            recipient_role: recipient,
            kind: "reply",
            body,
            reply_to: Some(input),
            idempotency_key: "compose-answer",
            expires_in_seconds: None,
        };
        let mut tx = crate::db::begin(&pool).await.unwrap();
        authority::transaction::acquire_in_tx(
            &mut tx,
            tenant_id,
            authority::transaction::GuardMode::Shared,
        )
        .await
        .unwrap();
        let SendOutcome::Inserted {
            message: discarded, ..
        } = send_in_tx(&mut tx, tenant_id, &principal, &draft)
            .await
            .unwrap()
        else {
            panic!("original composed send must insert provisionally")
        };
        assert_eq!(discarded.body, body);
        assert!(matches!(
            super::super::acknowledge(
                &mut tx,
                tenant,
                sender,
                input,
                super::super::AcknowledgementPolicy::AllowUnread,
            )
            .await
            .unwrap(),
            super::super::Acknowledged::Now(_)
        ));
        assert_eq!(
            effects(&mut *tx, tenant, sender, &actor, input).await,
            (1, 1, 1, true)
        );
        assert_eq!(
            effects(&pool, tenant, sender, &actor, input).await,
            (0, 0, 0, false),
            "borrowed primitives must not commit any of their provisional effects"
        );
        tx.rollback().await.unwrap();
        assert_eq!(
            effects(&pool, tenant, sender, &actor, input).await,
            (0, 0, 0, false)
        );

        let mut tx = crate::db::begin(&pool).await.unwrap();
        authority::transaction::acquire_in_tx(
            &mut tx,
            tenant_id,
            authority::transaction::GuardMode::Shared,
        )
        .await
        .unwrap();
        let SendOutcome::Inserted { message, .. } =
            send_in_tx(&mut tx, tenant_id, &principal, &draft)
                .await
                .unwrap()
        else {
            panic!("rolled-back metadata must not become an existing committed send")
        };
        assert_ne!(message.message_id, discarded.message_id);
        assert_eq!(message.body, body);
        assert_eq!(message.reply_to.as_deref(), Some(input));
        assert!(matches!(
            super::super::acknowledge(
                &mut tx,
                tenant,
                sender,
                input,
                super::super::AcknowledgementPolicy::AllowUnread,
            )
            .await
            .unwrap(),
            super::super::Acknowledged::Now(_)
        ));
        assert_eq!(
            effects(&pool, tenant, sender, &actor, input).await,
            (0, 0, 0, false)
        );
        tx.commit().await.unwrap();
        let committed = (1, 1, 1, true);
        assert_eq!(
            effects(&pool, tenant, sender, &actor, input).await,
            committed
        );

        let public_draft = json!({
            "recipient_role":recipient,"kind":"reply","body":body,"reply_to":input,
            "idempotency_key":"compose-answer"
        });
        let (status, replay) = send_http(&client, &base, sender, public_draft.clone()).await;
        assert_eq!(status, 200, "{replay}");
        assert_eq!(replay["replayed"], true);
        assert_eq!(replay["message_id"], message.message_id);
        let mut different = public_draft.clone();
        different["body"] = json!("different answer");
        let (status, mismatch) = send_http(&client, &base, sender, different).await;
        assert_eq!(status, 409, "{mismatch}");
        assert_eq!(mismatch["code"], "idempotency_mismatch");
        assert_eq!(
            effects(&pool, tenant, sender, &actor, input).await,
            committed
        );

        // A quota event-storage failure is an error, never a logical quota
        // denial whose partial authorization could be committed by the caller.
        sqlx::query(
            "CREATE FUNCTION test_send_quota_storage_failure() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN RAISE EXCEPTION 'owned quota storage fault'; RETURN NULL; END; $$",
        ).execute(&pool).await.unwrap();
        sqlx::query(
            "CREATE TRIGGER test_send_quota_storage_failure AFTER INSERT ON quota_events
             FOR EACH ROW EXECUTE FUNCTION test_send_quota_storage_failure()",
        )
        .execute(&pool)
        .await
        .unwrap();
        let mut storage_fault = public_draft.clone();
        storage_fault["idempotency_key"] = json!("compose-quota-fault");
        let (status, error) = send_http(&client, &base, sender, storage_fault).await;
        assert_eq!(status, 500, "{error}");
        assert_eq!(
            effects(&pool, tenant, sender, &actor, input).await,
            committed
        );
        sqlx::query("DROP TRIGGER test_send_quota_storage_failure ON quota_events")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DROP FUNCTION test_send_quota_storage_failure()")
            .execute(&pool)
            .await
            .unwrap();
        let mut unrepresentable = public_draft;
        unrepresentable["idempotency_key"] = json!("compose-nul-fault");
        unrepresentable["body"] = json!("answer\0cannot-store");
        let (status, error) = send_http(&client, &base, sender, unrepresentable).await;
        assert_eq!(status, 400, "{error}");
        assert_eq!(error["code"], "unrepresentable_input");
        assert_eq!(
            effects(&pool, tenant, sender, &actor, input).await,
            committed
        );
        delegation::tests::actor_preserving_send(
            &pool,
            tenant_id,
            &admin,
            sender,
            recipient,
            input,
            (&client, &base),
        )
        .await;
        handling::tests::coherent_role_send(
            &pool,
            tenant_id,
            &principal,
            recipient,
            input,
            admin["principal_id"].as_str().unwrap(),
            (&client, &base),
        )
        .await;
        adjudication::tests::administrative_conjunction(
            &pool, tenant_id, &admin, &principal, recipient, input,
        )
        .await;
        crate::mailbox::settlement::report::correction::tests::saved_answer_flow(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
            recipient,
            (&client, &base),
        )
        .await;
        crate::budget::tests::thread_breaker_counts_mailbox(&pool, tenant_id).await;
        crate::budget::tests::typed_breaker_failure(&pool, tenant_id).await;
        crate::mailbox::reservation::tests::breaker::shared_admission(
            &pool,
            tenant_id,
            &principal,
            recipient,
            (&client, &base),
        )
        .await;
        crate::mailbox::ledger::usage::tests::inspect_usage(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
            recipient,
            (&client, &base),
        )
        .await;
        crate::mailbox::custody_tests::transfer_history(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
        )
        .await;
        crate::mailbox::policy::tests::finite_policy_versions(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
        )
        .await;
        crate::site_authority::tenant::tests::caller_owned_site_gate(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
        )
        .await;
        crate::mailbox::grant_request_tests::prepared_request_receipts(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
            (&client, &base),
        )
        .await;
        crate::mailbox::grants::tests::additional_handle_grants(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
        )
        .await;
        crate::api::mailbox_admin::tests::public_handle_grants(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
            (&client, &base),
        )
        .await;
        crate::api::mailbox_admin::tests::policy::selected_policy(
            &pool,
            tenant_id,
            &principal,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
            (&client, &base),
        )
        .await;
        crate::api::mailbox_admin::tests::policy_configuration::finite_configuration(
            &pool,
            tenant_id,
            &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
            (&client, &base),
        )
        .await;
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
        println!("send composition witness: provisional reply/quota/ACK invisible; caller rollback empty; caller commit visible; replay200/mismatch409/quota-storage500/NUL400 preserve committed counts");
    }
}
