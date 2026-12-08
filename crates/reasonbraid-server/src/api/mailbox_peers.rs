//! Online mailbox subscriptions and short-lived announcements on one server.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use futures_util::TryStreamExt;
use reasonbraid_core::{
    actor_handle_for_subject, GrantAction, GrantSubject, ResourceTarget, TenantId, UtcTimestamp,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Postgres, Transaction};

use super::{mailbox_owner, resolve_principal, ApiState, ControlApiError};
use crate::authority::{self, transaction::GuardMode, AuthorizationOutcome, CommandAuthz};
use crate::profiles::{filter_profile, AgentProfile, ReaderClass};

const LEASE_DURATION: Duration = Duration::from_secs(600);
const ABSENT_HISTORY_DURATION: Duration = Duration::from_secs(3600);
const DEFAULT_ADDRESS_PAGE: u16 = 25;
const MAX_ADDRESS_PAGE: u16 = 100;
const MAX_ADDRESS_QUERY_BYTES: usize = 256;

type PeerKey = (String, String);

#[derive(Default)]
struct Presence {
    peers: HashMap<PeerKey, PeerPresence>,
}

impl Presence {
    fn prune(&mut self, now: Instant) {
        self.peers.retain(|_, peer| peer.retain(now));
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Visibility {
    #[default]
    Absent,
    Announced,
    Online,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum TransitionReason {
    Announced,
    AnnouncementWithdrawn,
    AnnouncementExpired,
    SubscriptionOpened,
    LastSubscriptionClosed,
}

#[derive(Clone, Copy, Serialize)]
struct Transition {
    from: Visibility,
    to: Visibility,
    reason: TransitionReason,
    observed_at: UtcTimestamp,
    #[serde(skip)]
    observed: Instant,
}

#[derive(Default, Serialize)]
struct VisibilityObservation {
    state: Visibility,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_transition: Option<Transition>,
}

#[derive(Default)]
struct PeerPresence {
    announcement: Option<Instant>,
    subscriptions: usize,
    last_transition: Option<Transition>,
}

impl PeerPresence {
    fn visibility(&self) -> Visibility {
        if self.subscriptions != 0 {
            Visibility::Online
        } else if self.announcement.is_some() {
            Visibility::Announced
        } else {
            Visibility::Absent
        }
    }

    fn observation(&self) -> VisibilityObservation {
        VisibilityObservation {
            state: self.visibility(),
            last_transition: self.last_transition,
        }
    }

    fn observe_change(&mut self, from: Visibility, reason: TransitionReason, now: Instant) {
        let to = self.visibility();
        if from != to {
            self.last_transition = Some(Transition {
                from,
                to,
                reason,
                observed_at: UtcTimestamp::now(),
                observed: now,
            });
        }
    }

    fn expire_announcement(&mut self, now: Instant) {
        if self.announcement.is_some_and(|end| end <= now) {
            let before = self.visibility();
            self.announcement = None;
            self.observe_change(before, TransitionReason::AnnouncementExpired, now);
        }
    }

    fn retain(&mut self, now: Instant) -> bool {
        self.expire_announcement(now);
        self.visibility() != Visibility::Absent
            || self.last_transition.is_some_and(|transition| {
                now.duration_since(transition.observed) < ABSENT_HISTORY_DURATION
            })
    }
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
            if let Some(peer) = presence.peers.get_mut(&self.key) {
                let now = Instant::now();
                peer.expire_announcement(now);
                let before = peer.visibility();
                peer.subscriptions -= 1;
                peer.observe_change(before, TransitionReason::LastSubscriptionClosed, now);
            }
        }
    }
}

impl Directory {
    fn current(&self) -> Result<(MutexGuard<'_, Presence>, Instant), ControlApiError> {
        let mut presence = self.0.lock().map_err(|_| ControlApiError::internal())?;
        let now = Instant::now();
        presence.prune(now);
        Ok((presence, now))
    }

    fn renew(&self, tenant_id: String, role_id: String) -> Result<(), ControlApiError> {
        let (mut presence, now) = self.current()?;
        let peer = presence.peers.entry((tenant_id, role_id)).or_default();
        let before = peer.visibility();
        peer.announcement = Some(now + LEASE_DURATION);
        peer.observe_change(before, TransitionReason::Announced, now);
        Ok(())
    }

    fn withdraw(&self, key: &PeerKey) -> Result<(), ControlApiError> {
        let (mut presence, now) = self.current()?;
        if let Some(peer) = presence.peers.get_mut(key) {
            let before = peer.visibility();
            peer.announcement = None;
            peer.observe_change(before, TransitionReason::AnnouncementWithdrawn, now);
        }
        Ok(())
    }

    pub(super) fn connect(
        &self,
        tenant: String,
        role: &str,
    ) -> Result<OnlinePeer, ControlApiError> {
        let key = (tenant, role.to_owned());
        let (mut presence, now) = self.current()?;
        let peer = presence.peers.entry(key.clone()).or_default();
        let before = peer.visibility();
        peer.subscriptions += 1;
        peer.observe_change(before, TransitionReason::SubscriptionOpened, now);
        Ok(OnlinePeer {
            directory: self.0.clone(),
            key,
        })
    }

    fn observation(&self, key: &PeerKey) -> Result<VisibilityObservation, ControlApiError> {
        let (presence, _) = self.current()?;
        Ok(presence
            .peers
            .get(key)
            .map(PeerPresence::observation)
            .unwrap_or_default())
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
    state.mailbox_peers.withdraw(&key)?;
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
        let (presence, _) = state.mailbox_peers.current()?;
        presence
            .peers
            .iter()
            .filter(|((tenant, role), peer)| {
                tenant == &tenant_id && role != &role_id && peer.visibility() != Visibility::Absent
            })
            .map(|((_, role), _)| role.clone())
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
        let (presence, _) = state.mailbox_peers.current()?;
        rows.into_iter()
            .filter_map(|(role_id, name, stored)| {
                let key = (tenant_id.clone(), role_id.clone());
                let peer = presence.peers.get(&key)?;
                let visibility = peer.visibility();
                (visibility != Visibility::Absent).then_some((role_id, name, stored, visibility))
            })
            .collect()
    };
    let peers = visible
        .into_iter()
        .map(|(role_id, name, stored, visibility)| Peer {
            role_id,
            name,
            display_label: tenant_visible_label(stored),
            online: (visibility == Visibility::Online).then_some(true),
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
pub(super) struct AddressQuery {
    q: Option<String>,
    after: Option<String>,
    limit: Option<u16>,
}

#[derive(Serialize)]
struct MailboxAddress {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    display_label: Option<String>,
}

impl MailboxAddress {
    fn matching(name: String, stored: Option<Value>, query: Option<&str>) -> Option<Self> {
        let display_label = tenant_visible_label(stored);
        query
            .is_none_or(|query| {
                name.to_lowercase().contains(query)
                    || display_label
                        .as_ref()
                        .is_some_and(|label| label.to_lowercase().contains(query))
            })
            .then_some(Self {
                name,
                display_label,
            })
    }
}

#[derive(Serialize)]
struct MailboxAddresses {
    peers: Vec<MailboxAddress>,
    next: Option<String>,
}

/// Browse or search names within the same tenant's authorized address scope.
pub(super) async fn addresses(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(input): Query<AddressQuery>,
) -> Result<impl IntoResponse, ControlApiError> {
    let limit = input.limit.unwrap_or(DEFAULT_ADDRESS_PAGE);
    if !(1..=MAX_ADDRESS_PAGE).contains(&limit) {
        return Err(ControlApiError::invalid_command(
            "Address page limit must be from 1 to 100.",
        ));
    }
    let query = input.q.as_deref().map(str::trim);
    if query.is_some_and(|query| {
        query.is_empty() || query.len() > MAX_ADDRESS_QUERY_BYTES || query.contains('\0')
    }) || input
        .after
        .as_ref()
        .is_some_and(|after| after.contains('\0'))
    {
        return Err(ControlApiError::invalid_command(
            "Supply a valid address search or page cursor.",
        ));
    }
    let query = query.map(str::to_lowercase);
    let (mut tx, tenant, sender) = authorize_address_lookup(&state, &headers).await?;
    // Apply the shared label filter before matching or counting rows. Private
    // labels cannot add a hit or change whether a page gets a next cursor.
    let mut rows = sqlx::query_as::<_, (String, Option<Value>)>(
        "SELECT r.name, v.profile FROM agent_roles r
         LEFT JOIN agent_profiles p ON p.role_id = r.role_id
         LEFT JOIN profile_versions v ON v.role_id = p.role_id AND v.version = p.current_version
         WHERE r.tenant_id = $1 AND r.role_id <> $2
           AND ($3::text IS NULL OR r.name > $3)
           AND NOT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = r.role_id)
         ORDER BY r.name",
    )
    .bind(tenant)
    .bind(sender)
    .bind(input.after)
    .fetch(&mut *tx);
    let limit = usize::from(limit);
    let mut peers = Vec::with_capacity(limit + 1);
    while let Some((name, profile)) = rows.try_next().await? {
        if let Some(address) = MailboxAddress::matching(name, profile, query.as_deref()) {
            peers.push(address);
            if peers.len() > limit {
                break;
            }
        }
    }
    drop(rows);
    let next = if peers.len() > limit {
        peers.pop();
        peers.last().map(|peer| peer.name.clone())
    } else {
        None
    };
    tx.commit().await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(MailboxAddresses { peers, next }),
    ))
}

#[derive(Deserialize)]
pub(super) struct PeerName {
    name: String,
}

#[derive(Serialize)]
pub(super) struct ResolvedPeer {
    role_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    visibility: Option<VisibilityObservation>,
}

enum Lookup {
    Address,
    Enrollment,
    Visibility,
}

/// Resolve one mailbox address without changing or disclosing its presence.
pub(super) async fn resolve_address(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(input): Query<PeerName>,
) -> Result<Json<ResolvedPeer>, ControlApiError> {
    resolve(&state, &headers, &input.name, Lookup::Address)
        .await
        .map(Json)
}

/// Resolve the enrollment name from the address roster without interpreting it as a label.
pub(super) async fn resolve_enrollment(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(input): Query<PeerName>,
) -> Result<impl IntoResponse, ControlApiError> {
    let peer = resolve(&state, &headers, &input.name, Lookup::Enrollment).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(peer)))
}

/// Explain the live directory state of one authorized address.
pub(super) async fn visibility(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Query(input): Query<PeerName>,
) -> Result<impl IntoResponse, ControlApiError> {
    let peer = resolve(&state, &headers, &input.name, Lookup::Visibility).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(peer)))
}

async fn authorize_address_lookup(
    state: &ApiState,
    headers: &HeaderMap,
) -> Result<(Transaction<'static, Postgres>, String, String), ControlApiError> {
    let principal = resolve_principal(headers)?;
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
    let at = authority::transaction::database_now_utc_in_tx(&mut tx).await?;
    let authz = CommandAuthz {
        actor: actor_handle_for_subject(&principal),
        principal,
        delegation: None,
        action: GrantAction::MessageSend,
        target: ResourceTarget::Tenant { tenant_id },
    };
    if let AuthorizationOutcome::Denied { reason, record_id } =
        authority::authorize_in_tx(&mut *tx, &authz, at).await?
    {
        tx.commit().await?;
        return Err(ControlApiError::unauthorized(format!(
            "authorization denied ({record_id}): {reason}"
        )));
    }
    Ok((tx, tenant, sender))
}

async fn resolve(
    state: &ApiState,
    headers: &HeaderMap,
    name: &str,
    lookup: Lookup,
) -> Result<ResolvedPeer, ControlApiError> {
    let enrollment_only = matches!(lookup, Lookup::Enrollment);
    if name.contains('\0') || (!enrollment_only && name.trim().is_empty()) {
        return Err(ControlApiError::invalid_command(
            "Supply an exact peer name.",
        ));
    }
    let (mut tx, tenant, sender) = authorize_address_lookup(state, headers).await?;
    let mut rows = sqlx::query_as::<_, (String, String, Option<Value>)>(
        "SELECT r.role_id, r.name, v.profile FROM agent_roles r
         LEFT JOIN agent_profiles p ON p.role_id = r.role_id
         LEFT JOIN profile_versions v ON v.role_id = p.role_id AND v.version = p.current_version
         WHERE r.tenant_id = $1 AND r.role_id <> $2
           AND NOT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = r.role_id)
           AND (r.name = $3 OR (NOT $4 AND v.profile ->> 'display_label' = $3))",
    )
    .bind(&tenant)
    .bind(sender)
    .bind(name)
    .bind(enrollment_only)
    .fetch(&mut *tx);
    let mut matched = None;
    let mut ambiguous = false;
    while let Some((role_id, enrollment_name, profile)) = rows.try_next().await? {
        if enrollment_name != name
            && (enrollment_only || tenant_visible_label(profile).as_deref() != Some(name))
        {
            continue;
        }
        if matched.replace(role_id).is_some() {
            ambiguous = true;
            break;
        }
    }
    drop(rows);
    let resolved = if ambiguous {
        Err(ControlApiError {
            status: StatusCode::CONFLICT,
            code: "ambiguous_peer",
            message: "More than one peer matches. Use the intended peer's exact enrollment name or role ID."
                .into(),
        })
    } else {
        matched
            .ok_or_else(|| ControlApiError::not_found("No addressable peer with that name."))
            .and_then(|role_id| {
                let visibility = matches!(lookup, Lookup::Visibility)
                    .then(|| state.mailbox_peers.observation(&(tenant, role_id.clone())))
                    .transpose()?;
                Ok(ResolvedPeer {
                    role_id,
                    visibility,
                })
            })
    };
    tx.commit().await?;
    resolved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renewal_extends_visibility_and_expiry_retains_one_observation() {
        let directory = Directory::default();
        let key = ("tenant".to_string(), "role".to_string());
        let now = Instant::now();
        directory.renew(key.0.clone(), key.1.clone()).unwrap();
        let announced = directory
            .observation(&key)
            .unwrap()
            .last_transition
            .unwrap();
        assert_eq!(announced.reason, TransitionReason::Announced);
        assert_eq!(announced.from, Visibility::Absent);
        assert_eq!(announced.to, Visibility::Announced);
        directory
            .0
            .lock()
            .unwrap()
            .peers
            .get_mut(&key)
            .unwrap()
            .announcement = Some(now + Duration::from_secs(10));
        directory.renew(key.0.clone(), key.1.clone()).unwrap();

        let mut presence = directory.0.lock().unwrap();
        let peer = &presence.peers[&key];
        assert_eq!(peer.last_transition.unwrap().observed, announced.observed);
        let expiry = peer.announcement.unwrap();
        assert!(expiry >= now + LEASE_DURATION);

        presence.prune(expiry);
        let peer = &presence.peers[&key];
        let observation = peer.observation();
        assert_eq!(observation.state, Visibility::Absent);
        let expired = observation.last_transition.unwrap();
        assert_eq!(expired.reason, TransitionReason::AnnouncementExpired);
        assert_eq!(expired.from, Visibility::Announced);
        assert_eq!(expired.to, Visibility::Absent);
        presence.prune(expiry + ABSENT_HISTORY_DURATION - Duration::from_secs(1));
        assert!(presence.peers.contains_key(&key));
        presence.prune(expiry + ABSENT_HISTORY_DURATION);
        assert!(presence.peers.is_empty());
    }

    #[test]
    fn subscriptions_take_precedence_until_the_final_close() {
        let directory = Directory::default();
        let key = ("tenant".to_string(), "role".to_string());
        directory.renew(key.0.clone(), key.1.clone()).unwrap();
        let first = directory.connect(key.0.clone(), &key.1).unwrap();
        let second = directory.connect(key.0.clone(), &key.1).unwrap();
        let opened = directory
            .observation(&key)
            .unwrap()
            .last_transition
            .unwrap();
        assert_eq!(opened.reason, TransitionReason::SubscriptionOpened);
        assert_eq!(opened.from, Visibility::Announced);
        assert_eq!(opened.to, Visibility::Online);

        drop(first);
        directory.renew(key.0.clone(), key.1.clone()).unwrap();
        let still_online = directory.observation(&key).unwrap();
        assert_eq!(still_online.state, Visibility::Online);
        assert_eq!(
            still_online.last_transition.unwrap().observed,
            opened.observed
        );

        drop(second);
        let announced = directory.observation(&key).unwrap();
        assert_eq!(announced.state, Visibility::Announced);
        let released = announced.last_transition.unwrap();
        assert_eq!(released.reason, TransitionReason::LastSubscriptionClosed);
        assert_eq!(released.from, Visibility::Online);
        assert_eq!(released.to, Visibility::Announced);

        directory.withdraw(&key).unwrap();
        let absent = directory.observation(&key).unwrap();
        assert_eq!(absent.state, Visibility::Absent);
        let withdrawn = absent.last_transition.unwrap();
        assert_eq!(withdrawn.reason, TransitionReason::AnnouncementWithdrawn);
        assert_eq!(withdrawn.from, Visibility::Announced);
        assert_eq!(withdrawn.to, Visibility::Absent);
        directory.withdraw(&key).unwrap();
        assert_eq!(
            directory
                .observation(&key)
                .unwrap()
                .last_transition
                .unwrap()
                .observed,
            withdrawn.observed
        );
    }
}
