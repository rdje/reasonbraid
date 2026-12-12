//! Deliver an observed DSH refusal through its separately approved operator route.

use super::{frontend_events, listener_path};
use crate::{
    mailbox::{
        dsh_acp_owner::native_events::refusals,
        operator_alerts::{deliver_exact, delivery_digest, verify_source, OperatorAlertHarness},
    },
    CliError, Config, StateFile,
};
use serde_json::json;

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
    let digest = delivery_digest(&role, operator, alert_id);
    let key = format!("dsh-refusal-v1-{digest}");
    let notice = format!(
        "ReasonBraid observed a DSH CONTENT_REFUSED for role {}. Retained alert {alert_id}.",
        role.id,
    );
    let receipt_path = path.join("dsh-refusal-deliveries").join(digest);
    let message_id = deliver_exact(&receipt_path, &api, &role, operator, &key, &notice).await?;
    Ok(json!({"harness":"dsh","alert_id":alert_id,"message_id":message_id}).to_string())
}
