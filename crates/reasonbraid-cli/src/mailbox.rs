//! Explicit mailbox administration over the existing bounded control client.

use crate::{or_json, ApiClient, CliError, Config, PrincipalRef};
use reasonbraid_core::{AgentRoleId, EventId, MailboxResources, TenantId};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::num::NonZeroU32;

fn scope(tenant: &str, recipient: &str) -> Result<(TenantId, AgentRoleId), CliError> {
    Ok((
        tenant
            .parse()
            .map_err(|_| CliError::usage("--tenant requires a strict ten_ identifier".into()))?,
        recipient
            .parse()
            .map_err(|_| CliError::usage("--recipient requires an agent role".into()))?,
    ))
}

/// Strict wire data, not a locally admitted policy. Keep every limit explicit;
/// the server owns expiry parsing, domain bounds and current authority.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PolicyConfig {
    enabled: bool,
    total_dimensions: MailboxResources,
    per_attempt: MailboxResources,
    per_root: MailboxResources,
    max_reply_depth: u32,
    max_concurrent: NonZeroU32,
    expires_at: String,
}

/// Explicit configuration data; None means first creation, never a wildcard.
pub struct PolicyArgs<'a> {
    pub recipient: &'a str,
    pub expected_version: Option<i64>,
    pub config: &'a str,
    pub reason: &'a str,
}

/// Inspect selected DATA for CAS/recovery, under server-side administration.
pub async fn run_policy_inspect(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    recipient: &str,
    json_out: bool,
) -> Result<String, CliError> {
    let (tenant, recipient) = scope(tenant, recipient)?;
    let response = ApiClient::for_base(&cfg.server_base)?
        .get_admin(
            &principal.id,
            &format!("/v1/admin/mailbox/policies/{recipient}"),
            &tenant.to_string(),
        )
        .await?;
    or_json(&response, json_out)
}

/// One bounded CAS request. Never infer limits, selected version or a retry.
pub async fn run_policy_configure(
    cfg: &Config,
    principal: &PrincipalRef,
    tenant: &str,
    args: PolicyArgs<'_>,
    json_out: bool,
) -> Result<String, CliError> {
    let (tenant, recipient) = scope(tenant, args.recipient)?;
    if args.expected_version.is_some_and(|version| version <= 0) {
        return Err(CliError::usage(
            "--expected-version must be positive".into(),
        ));
    }
    // Deserialize the original JSON directly into strict structs. A generic
    // Value map would silently collapse duplicate keys before server validation.
    let config: PolicyConfig = serde_json::from_str(args.config)
        .map_err(|error| CliError::usage(format!("invalid --config JSON: {error}")))?;
    let response = ApiClient::for_base(&cfg.server_base)?
        .post_admin(
            &principal.id,
            "/v1/admin/mailbox/policies",
            json!({"tenant_id":tenant,"recipient_role":recipient,
                "expected_version":args.expected_version,"config":config,"reason":args.reason}),
        )
        .await?;
    or_json(&response, json_out)
}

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
    let (tenant, recipient) = scope(tenant, args.recipient)?;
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
