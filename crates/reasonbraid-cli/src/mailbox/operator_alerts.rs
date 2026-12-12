//! Operator approval and exact mailbox receipts for retained harness alerts.

use super::{
    listener_path, mailbox_role_name, message_body, post_message, resolve_mailbox_peer_name,
    role_mailbox, verified_mailbox_enrollment, OutgoingMessage,
};
use crate::{state_store::MailboxRecord, ApiClient, CliError, Config, PrincipalRef, StateFile};
use reasonbraid_core::{AgentRoleId, MailboxMessageRef};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum OperatorAlertHarness {
    Codex,
    Claude,
    Dsh,
}

impl OperatorAlertHarness {
    pub(super) fn approval_record(self, path: &Path) -> PathBuf {
        path.join(match self {
            Self::Codex => "codex-policy-operator",
            Self::Claude => "claude-refusal-operator",
            Self::Dsh => "dsh-refusal-operator",
        })
    }

    pub(super) fn lock_route(
        self,
        path: &Path,
        role: &PrincipalRef,
    ) -> Result<Option<(MailboxRecord, AgentRoleId)>, CliError> {
        let approval = self.approval_record(path);
        if MailboxRecord::read_current(&approval)?.is_none() {
            return Ok(None);
        }
        let record = MailboxRecord::open_with_observers(&approval)?;
        let Some(operator) = decode_operator(record.load()?)? else {
            return Ok(None);
        };
        if operator.to_string() == role.id {
            return Err(CliError::usage(
                "Choose a separate operator mailbox for the alert.".into(),
            ));
        }
        Ok(Some((record, operator)))
    }
}

pub(super) fn decode_operator(bytes: Option<Vec<u8>>) -> Result<Option<AgentRoleId>, CliError> {
    bytes
        .map(|bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|_| CliError::state("Invalid saved policy alert operator.".into()))
        })
        .transpose()
}

pub(super) async fn verify_source(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<(ApiClient, PrincipalRef), CliError> {
    let name = mailbox_role_name(state, selected_role)?;
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    let saved = state
        .principals
        .get(name)
        .filter(|saved| saved.id == role.id && saved.kind == "role")
        .ok_or_else(|| CliError::usage("Choose a saved role name with --as.".into()))?;
    verified_mailbox_enrollment(&api, &role, saved).await?;
    Ok((api, role))
}

/// Approve an exact same-tenant operator destination for one harness.
pub async fn configure_operator(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    harness: OperatorAlertHarness,
    operator: &str,
) -> Result<String, CliError> {
    let (api, role) = verify_source(cfg, state, selected_role, explicit_server).await?;
    let operator = resolve_mailbox_peer_name(&api, &role, operator).await?;
    if operator.to_string() == role.id {
        return Err(CliError::usage(
            "Choose a separate operator mailbox for the alert.".into(),
        ));
    }
    let path = harness.approval_record(&listener_path(cfg, &api, &role));
    let bytes = serde_json::to_vec(&operator)
        .map_err(|_| CliError::state("Could not encode the policy alert operator.".into()))?;
    MailboxRecord::open_with_observers(&path)?.publish(&bytes)?;
    Ok(json!({"operator_delivery":"configured"}).to_string())
}

pub(super) fn delivery_digest(
    role: &PrincipalRef,
    operator: AgentRoleId,
    alert_id: &str,
) -> String {
    let source = json!([role.id, operator, alert_id]);
    format!("{:x}", Sha256::digest(source.to_string()))
}

pub(super) async fn deliver_exact(
    path: &Path,
    api: &ApiClient,
    role: &PrincipalRef,
    operator: AgentRoleId,
    idempotency_key: &str,
    notice: &str,
) -> Result<MailboxMessageRef, CliError> {
    if let Some(receipt) = read_receipt(path)? {
        return Ok(receipt);
    }

    let body = message_body(Some(notice))?;
    let (receipt, _) = post_message(
        api,
        role,
        &OutgoingMessage {
            recipient_role: &operator.to_string(),
            kind: "other",
            body: &body,
            reply_to: None,
            idempotency_key,
        },
    )
    .await?;
    let message_id = receipt["message_id"]
        .as_str()
        .and_then(|id| MailboxMessageRef::new(id).ok())
        .ok_or_else(|| CliError::Malformed("Invalid policy alert delivery receipt.".into()))?;
    let record = MailboxRecord::open_with_observers(path)?;
    let bytes = serde_json::to_vec(&message_id).map_err(|_| {
        CliError::state("Could not encode the policy alert delivery receipt.".into())
    })?;
    if let Some(previous) = record.load()? {
        if previous != bytes {
            return Err(CliError::state(
                "The policy alert delivery receipt changed.".into(),
            ));
        }
    } else {
        record.publish(&bytes)?;
    }
    Ok(message_id)
}

pub(super) fn read_receipt(path: &Path) -> Result<Option<MailboxMessageRef>, CliError> {
    MailboxRecord::read_current(path)?
        .map(|bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|_| CliError::state("Invalid policy alert delivery receipt.".into()))
        })
        .transpose()
}
