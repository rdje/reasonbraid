//! Explicit mailbox administration over the existing bounded control client.

use crate::{or_json, ApiClient, CliError, Config, PrincipalRef};
use reasonbraid_core::{AgentRoleId, EventId, TenantId};
use serde_json::json;

/// The operator retains these exact values when reconciling an uncertain grant.
pub struct HandleGrantArgs<'a> {
    pub recipient: &'a str,
    pub request_id: &'a str,
    pub expires_at: &'a str,
    pub reason: &'a str,
}

/// Submit once; current root/tenant/parent authority is decided by the server.
pub async fn run_handle_grant(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    args: HandleGrantArgs<'_>,
    json_out: bool,
) -> Result<String, CliError> {
    if principal.kind != "human" {
        return Err(CliError::usage(
            "an additional Handle grant requires --as an enrolled human".into(),
        ));
    }
    let tenant: TenantId = tenant
        .parse()
        .map_err(|_| CliError::usage("--tenant requires a strict ten_ identifier".into()))?;
    let recipient: AgentRoleId = args
        .recipient
        .parse()
        .map_err(|_| CliError::usage("--recipient requires an agent role".into()))?;
    let request: EventId = args
        .request_id
        .parse()
        .map_err(|_| CliError::usage("--request-id requires a strict evt_ identifier".into()))?;
    let response = ApiClient::for_base(&cfg.server_base)?
        .post_admin(
            &principal.id,
            "/v1/admin/mailbox/handle-grants",
            json!({"tenant_id":tenant,"recipient_role":recipient,"request_id":request,
                "requested_expires_at":args.expires_at,"reason":args.reason}),
        )
        .await?;
    or_json(&response, json_out)
}
