//! Observe the approved Codex session through the managed mailbox worker.

use super::{resolve_pairing, MailboxRecord, ManagedGrant};
use crate::{
    mailbox::{
        listener_path, mailbox_role_name, resolve_mailbox_peer_name, role_mailbox,
        session::{
            policy_monitor::{Observer, SourceState, POLL_INTERVAL},
            read_policy_stops, PROBE_TIMEOUT,
        },
        verified_mailbox_enrollment,
    },
    state_store::mailbox_workspace_root,
    ApiClient, CliError, Config, PrincipalRef, StateFile, StoredPrincipal,
};
use reasonbraid_core::{AgentRoleId, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{future, path::Path};
use tokio::time::{self, MissedTickBehavior};

const OUTCOME: &str = "managed/codex-policy";
const OPERATOR: &str = "codex-policy-operator";

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum DeliveryState {
    CaughtUp,
    Queued,
    Retrying,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Outcome {
    revision: String,
    state: SourceState,
    observed_at_ms: i64,
    retained: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    operator_delivery: Option<DeliveryState>,
}

fn operator_role(path: &Path) -> Result<Option<AgentRoleId>, CliError> {
    MailboxRecord::read_current(&path.join(OPERATOR))?
        .map(|bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|_| CliError::state("Invalid saved policy alert operator.".into()))
        })
        .transpose()
}

/// Save an operator destination for the managed worker's exact saved role.
pub async fn configure_operator(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    operator: &str,
) -> Result<String, CliError> {
    let name = mailbox_role_name(state, selected_role)?;
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    let saved = state
        .principals
        .get(name)
        .filter(|saved| saved.id == role.id && saved.kind == "role")
        .ok_or_else(|| CliError::usage("Choose a saved role name with --as.".into()))?;
    verified_mailbox_enrollment(&api, &role, saved).await?;
    let operator = resolve_mailbox_peer_name(&api, &role, operator).await?;
    if operator.to_string() == role.id {
        return Err(CliError::usage(
            "Choose a separate operator mailbox for the alert.".into(),
        ));
    }
    let path = listener_path(cfg, &api, &role).join(OPERATOR);
    let bytes = serde_json::to_vec(&operator)
        .map_err(|_| CliError::state("Could not encode the policy alert operator.".into()))?;
    MailboxRecord::open_with_observers(&path)?.publish(&bytes)?;
    Ok(json!({"operator_delivery":"configured"}).to_string())
}

pub(in crate::mailbox) fn open_outcome(path: &Path) -> Result<MailboxRecord, CliError> {
    let record = MailboxRecord::open(&path.join(OUTCOME))?;
    record.publish(b"null")?;
    Ok(record)
}

pub(in crate::mailbox) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(managed) = ManagedGrant::read(path)? else {
        return Ok(None);
    };
    if !managed.grant.active() {
        return Ok(Some(json!({"state": "inactive"})));
    }
    if let Some(record) = MailboxRecord::reader(&path.join(OUTCOME))? {
        if MailboxRecord::is_owned(&path.join("managed"))? && record.is_owned()? {
            let outcome = record
                .read_current()?
                .map(|bytes| serde_json::from_slice::<Option<Outcome>>(&bytes))
                .transpose()
                .map_err(|_| CliError::state("Invalid managed Codex policy observation.".into()))?
                .flatten()
                .filter(|outcome| outcome.revision == managed.revision);
            if let Some(outcome) = outcome {
                let mut status = json!({
                    "state": outcome.state,
                    "observed_at_ms": outcome.observed_at_ms,
                    "retained": outcome.retained,
                });
                if let Some(delivery) = outcome.operator_delivery {
                    status["operator_delivery"] = json!(delivery);
                }
                return Ok(Some(status));
            }
        }
    }
    Ok(Some(json!({"state": "configured"})))
}

pub(in crate::mailbox) async fn watch(
    cfg: &Config,
    api: &ApiClient,
    role: &PrincipalRef,
    saved: Option<&StoredPrincipal>,
    path: &Path,
    mut report: Option<MailboxRecord>,
    running: impl Fn() -> Result<bool, CliError>,
) {
    let (Some(saved), Ok(root)) = (saved, mailbox_workspace_root()) else {
        return future::pending().await;
    };
    let mut interval = time::interval(POLL_INTERVAL);
    interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut previous = None;
    loop {
        interval.tick().await;
        let Ok(Some(mut managed)) = ManagedGrant::read(path) else {
            continue;
        };
        let grant = &mut managed.grant;
        if !grant.active() || grant.validate_role(&role.id).is_err() {
            continue;
        }
        let current = || -> Result<bool, CliError> {
            Ok(running()?
                && ManagedGrant::read(path)?.is_some_and(|candidate| {
                    candidate.revision == managed.revision && candidate.grant.active()
                }))
        };
        let pairing = &mut grant.pairing;
        let records = Observer::for_pairing(cfg, api, &role.id, pairing);
        let authorized =
            time::timeout(PROBE_TIMEOUT, verified_mailbox_enrollment(api, role, saved))
                .await
                .is_ok_and(|result| result.is_ok());
        let page = if authorized
            && current().unwrap_or(false)
            && resolve_pairing(&root, pairing).is_ok()
        {
            read_policy_stops(api, pairing).await.ok()
        } else {
            None
        };
        // Confirm and retain under the same lock used to replace the host binding.
        let Ok(binding_guard) = MailboxRecord::open(&path.join("managed-wake-config")) else {
            continue;
        };
        if !current().unwrap_or(false) {
            continue;
        }
        let (state, observed_at_ms, retained) = match records.record(page.map(|(_, stops)| stops)) {
            Ok(observation) => (
                observation.state,
                observation.observed_at_ms,
                Some(observation.retained),
            ),
            Err(_) => (
                SourceState::Unavailable,
                UtcTimestamp::now().unix_millis(),
                None,
            ),
        };
        drop(binding_guard);
        let delivery = match operator_role(path) {
            Ok(None) => None,
            Ok(Some(operator)) if authorized => {
                let admitted = || Ok(current()? && operator_role(path)? == Some(operator));
                let dispatch =
                    records.deliver_pending(api, role, pairing.role_id, operator, admitted);
                Some(match time::timeout(PROBE_TIMEOUT, dispatch).await {
                    Ok(Ok(false)) => DeliveryState::CaughtUp,
                    Ok(Ok(true)) => DeliveryState::Queued,
                    _ => DeliveryState::Retrying,
                })
            }
            _ => Some(DeliveryState::Retrying),
        };
        if !current().unwrap_or(false) {
            continue;
        }
        let summary = (managed.revision.clone(), state, retained, delivery);
        if previous.as_ref() != Some(&summary) {
            if report.is_none() {
                report = open_outcome(path).ok();
            }
            let Some(report) = &report else {
                continue;
            };
            let outcome = Outcome {
                revision: managed.revision,
                state,
                observed_at_ms,
                retained,
                operator_delivery: delivery,
            };
            if let Ok(bytes) = serde_json::to_vec(&outcome) {
                if report.publish(&bytes).is_ok() {
                    previous = Some(summary);
                }
            }
        }
    }
}
