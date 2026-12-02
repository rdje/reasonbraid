//! Role mailbox reads and explicit administration over the bounded control client.

use crate::{or_json, resolve_principal, ApiClient, CliError, Config, PrincipalRef, StateFile};
use reasonbraid_core::{AgentRoleId, EventId, MailboxResources, TenantId};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fmt::Write;
use std::num::NonZeroU32;

#[derive(Deserialize)]
struct InboxPage {
    messages: Vec<InboxMessage>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct InboxMessage {
    message_id: String,
    sender_id: String,
    kind: String,
    body: String,
}

/// Show the existing role's waiting mail with no change to the queue.
pub async fn run_inbox(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    limit: u16,
    after: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    let role = match selected_role {
        Some(name) => resolve_principal(state, name)?,
        None => {
            let mut roles = state
                .principals
                .iter()
                .filter(|(_, entry)| entry.kind == "role");
            let (name, _) = roles.next().ok_or_else(|| CliError::usage(
                "No agent role is saved in this CLI state. Use your existing state or see /onboarding on your ReasonBraid server.".into(),
            ))?;
            if roles.next().is_some() {
                return Err(CliError::usage(
                    "Several agent roles are saved here. Choose one with --as ROLE_NAME.".into(),
                ));
            }
            resolve_principal(state, name)?
        }
    };
    if role.kind != "role" {
        return Err(CliError::usage(
            "Choose an enrolled agent role with --as ROLE_NAME.".into(),
        ));
    }

    let api = ApiClient::for_base(&cfg.server_base)?;
    let response = match api.mailbox_inbox(&role.id, limit, after).await {
        Err(CliError::Http(error)) if error.is_connect() => {
            return Err(CliError::usage(format!(
                "Could not reach ReasonBraid at {}. Check that the service is running or pass --server SERVER_URL.",
                cfg.server_base,
            )));
        }
        result => result?,
    };
    if json_out {
        return or_json(&response, true);
    }
    let page: InboxPage = serde_json::from_value(response)
        .map_err(|error| CliError::Malformed(format!("inbox page: {error}")))?;
    if page.messages.is_empty() {
        return Ok("No waiting messages.\n".into());
    }
    let mut output = String::new();
    for message in page.messages {
        writeln!(
            output,
            "{} from {} ({})",
            message.message_id.escape_debug(),
            message.sender_id.escape_debug(),
            message.kind.escape_debug(),
        )
        .expect("a String accepts writes");
        for line in message.body.lines() {
            writeln!(output, "  {}", line.escape_debug()).expect("a String accepts writes");
        }
        output.push('\n');
    }
    if let Some(cursor) = page.next {
        writeln!(
            output,
            "For the next page, add --after {}.",
            cursor.escape_debug()
        )
        .expect("a String accepts writes");
    }
    Ok(output)
}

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
