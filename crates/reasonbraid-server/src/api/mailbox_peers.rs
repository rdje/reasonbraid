//! Short-lived, self-announced mailbox reachability on one server instance.

use std::{
    collections::HashMap,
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

/// Keyed by tenant and role. An announcement carries no messaging authority
/// and is independent of the node directory.
type Leases = HashMap<(String, String), Instant>;

#[derive(Default)]
pub(super) struct Directory(Mutex<Leases>);

impl Directory {
    fn current(&self, now: Instant) -> Result<MutexGuard<'_, Leases>, ControlApiError> {
        let mut leases = self.0.lock().map_err(|_| ControlApiError::internal())?;
        leases.retain(|_, expiry| *expiry > now);
        Ok(leases)
    }

    fn renew(&self, tenant_id: String, role_id: String) -> Result<(), ControlApiError> {
        let mut leases = self.current(Instant::now())?;
        leases.insert((tenant_id, role_id), Instant::now() + LEASE_DURATION);
        Ok(())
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
    state.mailbox_peers.current(Instant::now())?.remove(&key);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct Peer {
    role_id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    display_label: Option<String>,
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
    let candidates: Vec<String> = state
        .mailbox_peers
        .current(Instant::now())?
        .keys()
        .filter(|(tenant, role)| tenant == &tenant_id && role != &role_id)
        .map(|(_, role)| role.clone())
        .collect();
    if candidates.is_empty() {
        return Ok(Json(MailboxPeers { peers: Vec::new() }));
    }

    let mut rows: Vec<(String, String, Option<Value>)> = sqlx::query_as(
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

    // An announcement can expire or be withdrawn while the database read waits.
    {
        let leases = state.mailbox_peers.current(Instant::now())?;
        rows.retain(|(role_id, _, _)| leases.contains_key(&(tenant_id.clone(), role_id.clone())));
    }
    let peers = rows
        .into_iter()
        .map(|(role_id, name, stored)| {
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
            .insert(key.clone(), now + Duration::from_secs(10));
        directory.renew(key.0.clone(), key.1.clone()).unwrap();

        let leases = directory.current(now).unwrap();
        assert_eq!(leases.len(), 1);
        let expiry = leases[&key];
        assert!(expiry >= now + LEASE_DURATION);
        drop(leases);
        assert!(directory.current(expiry).unwrap().is_empty());
    }
}
