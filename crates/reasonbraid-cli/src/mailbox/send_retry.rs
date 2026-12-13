//! Private custody of the exact request for an uncertain direct send.

use std::collections::BTreeMap;

use reasonbraid_core::{AgentRoleId, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{
    check_send_key, format_sent, message_body, post_message, role_mailbox,
    send_definitively_refused, OutgoingMessage,
};
use crate::{state_store::MailboxRecord, ApiClient, CliError, Config, PrincipalRef, StateFile};

// Match the normal server-side expiry of a direct send with no custom TTL.
const RETRY_WINDOW_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    #[serde(deserialize_with = "crate::state_store::unique_map")]
    pending: BTreeMap<String, PendingSend>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PendingSend {
    server: String,
    sender: String,
    tenant: Option<String>,
    recipient: AgentRoleId,
    kind: String,
    key: String,
    body_hash: [u8; 32],
    expires_at_ms: i64,
}

fn read(raw: Option<Vec<u8>>) -> Result<Journal, CliError> {
    raw.map_or_else(
        || Ok(Journal::default()),
        |bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|_| CliError::state("The private direct-send journal is invalid.".into()))
        },
    )
}

fn update(
    cfg: &Config,
    change: impl FnOnce(&mut Journal) -> Result<(), CliError>,
) -> Result<(), CliError> {
    let writer = MailboxRecord::open_with_observers(&cfg.state_dir.join("mailbox-send"))?;
    let mut journal = read(writer.load()?)?;
    let now = UtcTimestamp::now().unix_millis();
    journal.pending.retain(|_, entry| entry.expires_at_ms > now);
    change(&mut journal)?;
    let bytes = serde_json::to_vec(&journal)
        .map_err(|_| CliError::state("Could not encode the private direct-send journal.".into()))?;
    writer.publish(&bytes)
}

pub(super) async fn send(
    cfg: &Config,
    api: &ApiClient,
    role: &PrincipalRef,
    request: &OutgoingMessage<'_>,
) -> Result<(Value, bool), CliError> {
    let retry_id = Uuid::new_v4().to_string();
    let recipient = request
        .recipient_role
        .parse()
        .map_err(|_| CliError::Malformed("the recipient has an invalid role ID".into()))?;
    let pending = PendingSend {
        server: api.base.clone(),
        sender: role.id.clone(),
        tenant: role.tenant.clone(),
        recipient,
        kind: request.kind.to_owned(),
        key: request.idempotency_key.to_owned(),
        body_hash: Sha256::digest(request.body.as_str().as_bytes()).into(),
        expires_at_ms: UtcTimestamp::now().unix_millis() + RETRY_WINDOW_MS,
    };
    update(cfg, |journal| {
        if journal.pending.contains_key(&retry_id) {
            return Err(CliError::state(
                "Could not allocate a direct-send retry ID.".into(),
            ));
        }
        journal.pending.insert(retry_id.clone(), pending);
        Ok(())
    })?;

    let result = send_exact(api, role, request, Some(&retry_id)).await;
    if !matches!(result, Err(CliError::SendUnconfirmed { .. })) {
        retire(cfg, &retry_id);
    }
    result
}

fn retire(cfg: &Config, retry_id: &str) {
    // The remote outcome is established. If local cleanup fails, the original
    // write remains available for exact retry until its ordinary expiry.
    let _ = update(cfg, |journal| {
        journal.pending.remove(retry_id);
        Ok(())
    });
}

pub(super) async fn send_exact(
    api: &ApiClient,
    role: &PrincipalRef,
    request: &OutgoingMessage<'_>,
    retry_id: Option<&str>,
) -> Result<(Value, bool), CliError> {
    post_message(api, role, request).await.map_err(|cause| {
        if send_definitively_refused(&cause) {
            cause
        } else {
            CliError::SendUnconfirmed {
                cause: Box::new(cause),
                retry_id: retry_id.map(str::to_owned),
            }
        }
    })
}

/// Retry an unconfirmed direct send without another directory lookup.
pub async fn run_retry_send(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    retry_id: &str,
    text: Option<&str>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let journal = read(MailboxRecord::read_current(
        &cfg.state_dir.join("mailbox-send"),
    )?)?;
    let pending = journal
        .pending
        .get(retry_id)
        .filter(|entry| {
            entry.server == api.base
                && entry.sender == role.id
                && entry.tenant == role.tenant
                && entry.expires_at_ms > UtcTimestamp::now().unix_millis()
        })
        .ok_or_else(|| {
            CliError::usage("No current direct-send retry matches this CLI state and role.".into())
        })?;
    let body = message_body(text)?;
    let body_hash: [u8; 32] = Sha256::digest(body.as_str().as_bytes()).into();
    if pending.body_hash != body_hash {
        return Err(CliError::usage(
            "Supply the exact text of the original send.".into(),
        ));
    }
    check_send_key(&pending.key)?;
    let recipient = pending.recipient.to_string();
    let message = OutgoingMessage {
        recipient_role: &recipient,
        kind: &pending.kind,
        body: &body,
        reply_to: None,
        idempotency_key: &pending.key,
    };
    let (receipt, replayed) = send_exact(&api, &role, &message, Some(retry_id)).await?;
    format_sent(&receipt, replayed, "Message", json_out)
}
