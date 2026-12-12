//! Deliver retained Claude Code refusals independently of terminal ownership.

use super::{listener_path, refusals, REFUSAL};
use crate::{
    mailbox::{
        operator_alerts::{
            decode_operator, deliver_exact, delivery_digest, read_receipt, verify_source,
            OperatorAlertHarness,
        },
        session::PROBE_TIMEOUT,
        verified_mailbox_enrollment,
    },
    state_store::MailboxRecord,
    ApiClient, CliError, Config, PrincipalRef, StateFile, StoredPrincipal,
};
use reasonbraid_core::{AgentRoleId, MailboxMessageRef, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const STATUS: &str = "claude-refusal-dispatch";

#[derive(Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Outcome {
    Delivered {
        alert_id: String,
        message_id: MailboxMessageRef,
    },
    CaughtUp,
    Retrying {
        reason: RetryReason,
        #[serde(skip_serializing_if = "Option::is_none")]
        http_status: Option<u16>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum RetryReason {
    TimedOut,
    TransportError,
    ServerError,
    ReportUnavailable,
}

impl Outcome {
    fn retry(error: &CliError) -> Self {
        let cause = match error {
            CliError::SendUnconfirmed { cause, .. } => cause.as_ref(),
            other => other,
        };
        let (reason, http_status) = match cause {
            CliError::Server { status, .. } => (RetryReason::ServerError, Some(*status)),
            CliError::Http(_) => (RetryReason::TransportError, None),
            _ => (RetryReason::ReportUnavailable, None),
        };
        Self::Retrying {
            reason,
            http_status,
        }
    }
}

#[derive(Deserialize, Serialize)]
struct Report {
    operator: AgentRoleId,
    checked_at: UtcTimestamp,
    outcome: Outcome,
}

fn approved_operator(path: &Path) -> Result<Option<AgentRoleId>, CliError> {
    let approval = OperatorAlertHarness::Claude.approval_record(path);
    decode_operator(MailboxRecord::read_current(&approval)?)
}

fn lock_route(
    path: &Path,
    role: &PrincipalRef,
) -> Result<Option<(MailboxRecord, AgentRoleId)>, CliError> {
    let approval = OperatorAlertHarness::Claude.approval_record(path);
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

fn receipt_path(path: &Path, digest: &str) -> PathBuf {
    path.join("claude-refusal-deliveries").join(digest)
}

async fn send(
    path: &Path,
    api: &ApiClient,
    role: &PrincipalRef,
    operator: AgentRoleId,
    alert_id: &str,
) -> Result<MailboxMessageRef, CliError> {
    let digest = delivery_digest(role, operator, alert_id);
    let key = format!("claude-refusal-v1-{digest}");
    let notice = format!(
        "ReasonBraid observed a Claude Code refusal for role {}. \
         Retained alert {alert_id}. Review the retained alert before taking further action.",
        role.id,
    );
    deliver_exact(
        &receipt_path(path, &digest),
        api,
        role,
        operator,
        &key,
        &notice,
    )
    .await
}

/// Send one retained refusal through the separately approved Claude Code operator route.
pub async fn deliver_refusal(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    alert_id: &str,
) -> Result<String, CliError> {
    let (api, role) = verify_source(cfg, state, selected_role, explicit_server).await?;
    let path = listener_path(cfg, &api, &role);
    if !refusals::contains(&path.join(REFUSAL), &role.id, alert_id)? {
        return Err(CliError::usage(
            "Alert is absent from the retained Claude Code refusals.".into(),
        ));
    }
    let (_approval, operator) = lock_route(&path, &role)?.ok_or_else(|| {
        CliError::usage("This role has no approved Claude Code alert operator.".into())
    })?;
    let message_id = send(&path, &api, &role, operator, alert_id).await?;
    Ok(json!({"harness":"claude_code","alert_id":alert_id,"message_id":message_id}).to_string())
}

async fn send_next(
    path: &Path,
    api: &ApiClient,
    role: &PrincipalRef,
    saved: &StoredPrincipal,
    approved: AgentRoleId,
) -> Result<Outcome, CliError> {
    let Some((_approval, operator)) =
        lock_route(path, role)?.filter(|(_, current)| *current == approved)
    else {
        return Err(CliError::state(
            "The approved Claude Code alert operator changed.".into(),
        ));
    };
    let pending = refusals::next_pending(&path.join(REFUSAL), &role.id, |id| {
        let digest = delivery_digest(role, operator, id);
        Ok(read_receipt(&receipt_path(path, &digest))?.is_some())
    })?;
    let Some(alert_id) = pending else {
        return Ok(Outcome::CaughtUp);
    };
    verified_mailbox_enrollment(api, role, saved).await?;
    let message_id = send(path, api, role, operator, &alert_id).await?;
    Ok(Outcome::Delivered {
        alert_id,
        message_id,
    })
}

pub(in crate::mailbox) async fn dispatch(
    path: &Path,
    api: &ApiClient,
    role: &PrincipalRef,
    saved: &StoredPrincipal,
) {
    let Ok(Some(operator)) = approved_operator(path) else {
        return;
    };
    let pending = send_next(path, api, role, saved, operator);
    let outcome = match tokio::time::timeout(PROBE_TIMEOUT, pending).await {
        Ok(Ok(outcome)) => outcome,
        Ok(Err(error)) => Outcome::retry(&error),
        Err(_) => Outcome::Retrying {
            reason: RetryReason::TimedOut,
            http_status: None,
        },
    };
    let report = Report {
        operator,
        checked_at: UtcTimestamp::now(),
        outcome,
    };
    if let Err(error) = publish(path, &report) {
        eprintln!("ReasonBraid could not publish Claude refusal delivery status: {error}");
    }
}

fn publish(path: &Path, report: &Report) -> Result<(), CliError> {
    let bytes = serde_json::to_vec(report)
        .map_err(|_| CliError::state("Could not encode Claude refusal delivery status.".into()))?;
    MailboxRecord::open_with_observers(&path.join(STATUS))?.publish(&bytes)
}

pub(super) fn observe(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(operator) = approved_operator(path)? else {
        return Ok(None);
    };
    if let Some(bytes) = MailboxRecord::read_current(&path.join(STATUS))? {
        let report: Report = serde_json::from_slice(&bytes)
            .map_err(|_| CliError::state("Invalid Claude refusal delivery status.".into()))?;
        if report.operator == operator {
            let mut status = json!(report.outcome);
            status["checked_at"] = json!(report.checked_at);
            return Ok(Some(status));
        }
    }
    Ok(Some(json!({"state":"configured"})))
}
