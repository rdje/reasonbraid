//! Deliver observed DSH refusals through their separately approved operator route.

use super::{frontend_events, listener_path};
use crate::{
    mailbox::{
        dsh_acp_owner::native_events::refusals,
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

const STATUS: &str = "dsh-refusal-dispatch";

fn receipt_path(path: &Path, digest: &str) -> PathBuf {
    path.join("dsh-refusal-deliveries").join(digest)
}

async fn send(
    path: &Path,
    api: &ApiClient,
    role: &PrincipalRef,
    operator: AgentRoleId,
    alert_id: &str,
) -> Result<MailboxMessageRef, CliError> {
    let digest = delivery_digest(role, operator, alert_id);
    let key = format!("dsh-refusal-v1-{digest}");
    let notice = format!(
        "ReasonBraid observed a DSH CONTENT_REFUSED for role {}. Retained alert {alert_id}.",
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

pub async fn deliver(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    alert_id: &str,
) -> Result<String, CliError> {
    let (api, role) = verify_source(cfg, state, selected_role, explicit_server).await?;
    let path = listener_path(cfg, &api, &role);
    if !refusals::contains(&path, &role.id, frontend_events::latest(&path)?, alert_id)? {
        return Err(CliError::usage(
            "Alert is absent from the retained DSH refusals.".into(),
        ));
    }
    let (_approval, operator) = OperatorAlertHarness::Dsh
        .lock_route(&path, &role)?
        .ok_or_else(|| CliError::usage("This role has no approved DSH alert operator.".into()))?;
    let message_id = send(&path, &api, &role, operator, alert_id).await?;
    Ok(json!({"harness":"dsh","alert_id":alert_id,"message_id":message_id}).to_string())
}

async fn send_next(
    path: &Path,
    api: &ApiClient,
    role: &PrincipalRef,
    saved: &StoredPrincipal,
    approved: AgentRoleId,
) -> Result<DispatchOutcome, CliError> {
    let Some((_approval, operator)) = OperatorAlertHarness::Dsh
        .lock_route(path, role)?
        .filter(|(_, current)| *current == approved)
    else {
        return Err(CliError::state(
            "The approved DSH alert operator changed.".into(),
        ));
    };
    let pending = refusals::next_pending(path, &role.id, frontend_events::latest(path)?, |id| {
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
    OperatorAlertHarness::Dsh
        .dispatch(path, &path.join(STATUS), |operator| {
            send_next(path, api, role, saved, operator)
        })
        .await;
}

pub(in crate::mailbox) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    OperatorAlertHarness::Dsh.observe_dispatch(path, &path.join(STATUS))
}
