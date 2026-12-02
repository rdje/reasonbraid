//! Online mailbox subscriptions and short-lived announcements on one server.

use std::{
    collections::{hash_map::Entry, HashMap},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use reasonbraid_core::GrantSubject;
use serde::Serialize;
use serde_json::Value;

use super::{resolve_principal, ApiState, ControlApiError};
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
        .map(|(role_id, name, stored, online)| {
            let profile: Option<AgentProfile> =
                stored.and_then(|stored| serde_json::from_value(stored).ok());
            let display_label = profile.and_then(|profile| {
                let visible = filter_profile(&profile, ReaderClass::Tenant);
                visible["display_label"].as_str().map(str::to_owned)
            });
            Peer {
                role_id,
                name,
                display_label,
                online: online.then_some(true),
            }
        })
        .collect();
    Ok(Json(MailboxPeers { peers }))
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
