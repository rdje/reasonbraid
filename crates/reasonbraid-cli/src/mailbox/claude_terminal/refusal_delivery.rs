//! Deliver retained Claude Code refusals independently of terminal ownership.

use super::{listener_path, refusals, REFUSAL};
use crate::{
    mailbox::{
        operator_alerts::{
            deliver_exact, delivery_digest, read_receipt, verify_source, DispatchOutcome,
            OperatorAlertHarness,
        },
        verified_mailbox_enrollment,
    },
    ApiClient, CliError, Config, PrincipalRef, StateFile, StoredPrincipal,
};
use reasonbraid_core::{AgentRoleId, MailboxMessageRef};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const STATUS: &str = "claude-refusal-dispatch";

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
    let (_approval, operator) = OperatorAlertHarness::Claude
        .lock_route(&path, &role)?
        .ok_or_else(|| {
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
) -> Result<DispatchOutcome, CliError> {
    let Some((_approval, operator)) = OperatorAlertHarness::Claude
        .lock_route(path, role)?
        .filter(|(_, current)| *current == approved)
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
        return Ok(DispatchOutcome::CaughtUp);
    };
    verified_mailbox_enrollment(api, role, saved).await?;
    let message_id = send(path, api, role, operator, &alert_id).await?;
    Ok(DispatchOutcome::Delivered {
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
    OperatorAlertHarness::Claude
        .dispatch(path, &path.join(STATUS), |operator| {
            send_next(path, api, role, saved, operator)
        })
        .await;
}

pub(super) fn observe(path: &Path) -> Result<Option<Value>, CliError> {
    OperatorAlertHarness::Claude.observe_dispatch(path, &path.join(STATUS))
}
