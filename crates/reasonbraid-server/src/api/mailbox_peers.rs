//! Online mailbox subscriptions and short-lived announcements on one server.

use std::{
    collections::{hash_map::Entry, HashMap},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use futures_util::TryStreamExt;
use reasonbraid_core::{
    actor_handle_for_subject, GrantAction, GrantSubject, ResourceTarget, TenantId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{mailbox_owner, resolve_principal, ApiState, ControlApiError};
use crate::authority::{self, transaction::GuardMode, AuthorizationOutcome, CommandAuthz};
use crate::profiles::{filter_profile, AgentProfile, ReaderClass};

const LEASE_DURATION: Duration = Duration::from_secs(600);

type PeerKey = (String, String);

#[derive(Default)]
struct Presence {
    announcements: HashMap<PeerKey, Instant>,
    subscriptions: HashMap<PeerKey, usize>,
}

#[derive(Default)]
pub(super) struct Directory(Arc<Mutex<Presence>>);

/// Keep the role online until this event connection ends. A role can have
/// more than one subscription, so closing one releases only its own entry.
pub(super) struct OnlinePeer {
    directory: Arc<Mutex<Presence>>,
    key: PeerKey,
}

impl Drop for OnlinePeer {
    fn drop(&mut self) {
        if let Ok(mut presence) = self.directory.lock() {
            if let Entry::Occupied(mut count) = presence.subscriptions.entry(self.key.clone()) {
                *count.get_mut() -= 1;
                if *count.get() == 0 {
                    count.remove();
                }
            }
        }
    }
}

impl Directory {
    fn current(&self, now: Instant) -> Result<MutexGuard<'_, Presence>, ControlApiError> {
        let mut presence = self.0.lock().map_err(|_| ControlApiError::internal())?;
        presence.announcements.retain(|_, expiry| *expiry > now);
        Ok(presence)
    }

    fn renew(&self, tenant_id: String, role_id: String) -> Result<(), ControlApiError> {
        self.current(Instant::now())?
            .announcements
            .insert((tenant_id, role_id), Instant::now() + LEASE_DURATION);
        Ok(())
    }

    pub(super) fn connect(
        &self,
        tenant: String,
        role: &str,
    ) -> Result<OnlinePeer, ControlApiError> {
        let key = (tenant, role.to_owned());
        let mut presence = self.0.lock().map_err(|_| ControlApiError::internal())?;
        *presence.subscriptions.entry(key.clone()).or_default() += 1;
        Ok(OnlinePeer {
            directory: self.0.clone(),
            key,
        })
    }
}

async fn enrolled_role(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<(String, String), ControlApiError> {
    let refused = || {
        ControlApiError::unauthorized("Enroll as an active agent role to use mailbox discovery.")
    };
    let GrantSubject::Role(role) = resolve_principal(headers)? else {
        return Err(refused());
    };
    let role_id = role.to_string();
    let tenant_id = sqlx::query_scalar(
        "SELECT tenant_id FROM agent_roles WHERE role_id = $1
         AND NOT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = $1)",
    )
    .bind(&role_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(refused)?;
    Ok((tenant_id, role_id))
}

#[derive(Serialize)]
pub(super) struct Announcement {
    expires_in_seconds: u64,
}

pub(super) async fn announce(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Announcement>, ControlApiError> {
    let (tenant_id, role_id) = enrolled_role(&state, &headers).await?;
    state.mailbox_peers.renew(tenant_id, role_id)?;
    Ok(Json(Announcement {
        expires_in_seconds: LEASE_DURATION.as_secs(),
    }))
}

pub(super) async fn withdraw(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<StatusCode, ControlApiError> {
    let key = enrolled_role(&state, &headers).await?;
    state
        .mailbox_peers
        .current(Instant::now())?
        .announcements
        .remove(&key);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct Peer {
    role_id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    display_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    online: Option<bool>,
}

#[derive(Serialize)]
pub(super) struct MailboxPeers {
    peers: Vec<Peer>,
}

pub(super) async fn list(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<MailboxPeers>, ControlApiError> {
    let (tenant_id, role_id) = enrolled_role(&state, &headers).await?;
    let candidates: Vec<String> = {
        let presence = state.mailbox_peers.current(Instant::now())?;
        presence
            .announcements
            .keys()
            .chain(presence.subscriptions.keys())
            .filter(|(tenant, role)| tenant == &tenant_id && role != &role_id)
            .map(|(_, role)| role.clone())
            .collect()
    };
    if candidates.is_empty() {
        return Ok(Json(MailboxPeers { peers: Vec::new() }));
    }

    let rows: Vec<(String, String, Option<Value>)> = sqlx::query_as(
        "SELECT r.role_id, r.name, v.profile FROM agent_roles r
         LEFT JOIN agent_profiles p ON p.role_id = r.role_id
         LEFT JOIN profile_versions v ON v.role_id = p.role_id AND v.version = p.current_version
         WHERE r.tenant_id = $1 AND r.role_id = ANY($2)
         AND NOT EXISTS (SELECT 1 FROM role_retirements WHERE role_id IN (r.role_id, $3))
         ORDER BY r.name, r.role_id",
    )
    .bind(&tenant_id)
    .bind(&candidates)
    .bind(&role_id)
    .fetch_all(&state.pool)
    .await?;

    // A subscription or announcement can end while the database read waits.
    let visible: Vec<_> = {
        let presence = state.mailbox_peers.current(Instant::now())?;
        rows.into_iter()
            .filter_map(|(role_id, name, stored)| {
                let key = (tenant_id.clone(), role_id.clone());
                let online = presence.subscriptions.contains_key(&key);
                (online || presence.announcements.contains_key(&key))
                    .then_some((role_id, name, stored, online))
            })
            .collect()
    };
    let peers = visible
        .into_iter()
        .map(|(role_id, name, stored, online)| Peer {
            role_id,
            name,
            display_label: tenant_visible_label(stored),
            online: online.then_some(true),
        })
        .collect();
    Ok(Json(MailboxPeers { peers }))
}

fn tenant_visible_label(stored: Option<Value>) -> Option<String> {
    let profile: AgentProfile = serde_json::from_value(stored?).ok()?;
    let visible = filter_profile(&profile, ReaderClass::Tenant);
    visible["display_label"].as_str().map(str::to_owned)
}

#[derive(Deserialize)]
pub(super) struct PeerName {
    name: String,
}

#[derive(Serialize)]
pub(super) struct ResolvedPeer {
    role_id: String,
}

/// Resolve one mailbox address without changing or disclosing its presence.
pub(super) async fn resolve(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(input): Query<PeerName>,
) -> Result<Json<ResolvedPeer>, ControlApiError> {
    if input.name.trim().is_empty() || input.name.contains('\0') {
        return Err(ControlApiError::invalid_command(
            "Supply an exact peer name.",
        ));
    }
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let tenant_id: TenantId = tenant.parse().map_err(|_| {
        ControlApiError::internal_with_log(format!("stored tenant id `{tenant}` is malformed"))
    })?;
    let sender = principal.id_string();
    let mut tx = crate::db::begin(&state.pool).await?;
    authority::transaction::acquire_in_tx(&mut tx, tenant_id, GuardMode::Shared).await?;
    if authority::role_retired(&mut tx, &sender).await? {
        return Err(ControlApiError::unauthorized(
            "A retired role cannot resolve peers.",
        ));
    }
    let at = authority::transaction::database_now_in_tx(&mut tx).await?;
    let authz = CommandAuthz {
        actor: actor_handle_for_subject(&principal),
        principal,
        delegation: None,
        action: GrantAction::MessageSend,
        target: ResourceTarget::Tenant { tenant_id },
    };
    if let AuthorizationOutcome::Denied { reason, record_id } =
        authority::authorize_in_tx(&mut *tx, &authz, at.into()).await?
    {
        tx.commit().await?;
        return Err(ControlApiError::unauthorized(format!(
            "authorization denied ({record_id}): {reason}"
        )));
    }

    let mut rows = sqlx::query_as::<_, (String, String, Option<Value>)>(
        "SELECT r.role_id, r.name, v.profile FROM agent_roles r
         LEFT JOIN agent_profiles p ON p.role_id = r.role_id
         LEFT JOIN profile_versions v ON v.role_id = p.role_id AND v.version = p.current_version
         WHERE r.tenant_id = $1 AND r.role_id <> $2
           AND NOT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = r.role_id)
           AND (r.name = $3 OR v.profile ->> 'display_label' = $3)",
    )
    .bind(tenant)
    .bind(sender)
    .bind(&input.name)
    .fetch(&mut *tx);
    let mut matched = None;
    let mut ambiguous = false;
    while let Some((role_id, name, profile)) = rows.try_next().await? {
        if name != input.name
            && tenant_visible_label(profile).as_deref() != Some(input.name.as_str())
        {
            continue;
        }
        if matched.replace(role_id).is_some() {
            ambiguous = true;
            break;
        }
    }
    drop(rows);
    tx.commit().await?;
    if ambiguous {
        return Err(ControlApiError {
            status: StatusCode::CONFLICT,
            code: "ambiguous_peer",
            message: "More than one peer matches. Use the intended peer's exact enrollment name or role ID."
                .into(),
        });
    }
    let role_id =
        matched.ok_or_else(|| ControlApiError::not_found("No addressable peer with that name."))?;
    Ok(Json(ResolvedPeer { role_id }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renewal_replaces_the_lease_and_expiry_removes_it() {
        let directory = Directory::default();
        let key = ("tenant".to_string(), "role".to_string());
        let now = Instant::now();
        directory
            .current(now)
            .unwrap()
            .announcements
            .insert(key.clone(), now + Duration::from_secs(10));
        directory.renew(key.0.clone(), key.1.clone()).unwrap();

        let presence = directory.current(now).unwrap();
        let leases = &presence.announcements;
        assert_eq!(leases.len(), 1);
        let expiry = leases[&key];
        assert!(expiry >= now + LEASE_DURATION);
        drop(presence);
        assert!(directory.current(expiry).unwrap().announcements.is_empty());
    }
}
