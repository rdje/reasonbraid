//! Prepared caller routing DATA. No mailbox endpoint or reusable allowance.

use super::NodeChannelState;
use crate::authority::{self, principal::PrincipalRoute, transaction::GuardError};
use reasonbraid_core::{AgentRoleId, GrantSubject, TenantId, UtcTimestamp};
use sqlx::{Executor, Postgres};
use std::{
    collections::BTreeSet,
    fmt,
    time::{Duration, Instant},
};
use time::OffsetDateTime;

mod guarded;
pub(crate) use guarded::MailboxCaller;

struct Snapshot {
    binding: Binding,
    at: UtcTimestamp,
    lease_expires_at: UtcTimestamp,
}

#[derive(Clone, PartialEq, Eq)]
struct Binding {
    node: String,
    tenant: TenantId,
    role: AgentRoleId,
}

/// Selectors and coordination IDs only. Recheck all current facts under retained
/// guards before any domain operation; this value carries no action permission.
#[derive(Clone)]
pub struct MailboxCallerRoute {
    binding: Binding,
    principal_route: PrincipalRoute,
}
impl MailboxCallerRoute {
    pub fn node_id(&self) -> &str {
        &self.binding.node
    }
    pub fn tenant_id(&self) -> TenantId {
        self.binding.tenant
    }
    pub fn role_id(&self) -> AgentRoleId {
        self.binding.role
    }
    /// These IDs are not evidence that their guards have been acquired.
    pub fn coordination_scopes(&self) -> BTreeSet<TenantId> {
        self.principal_route.scopes(self.binding.tenant)
    }
}

/// Keep original guarded-routing failures, including uncertain commit outcomes.
#[derive(Debug)]
#[non_exhaustive]
pub enum MailboxCallerError {
    Guard(GuardError),
    Ineligible,
}
impl From<GuardError> for MailboxCallerError {
    fn from(error: GuardError) -> Self {
        Self::Guard(error)
    }
}
impl From<sqlx::Error> for MailboxCallerError {
    fn from(error: sqlx::Error) -> Self {
        Self::Guard(GuardError::Storage(error))
    }
}
impl fmt::Display for MailboxCallerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Guard(error) => fmt::Display::fmt(error, f),
            Self::Ineligible => {
                f.write_str("a current same-tenant local mailbox binding is required")
            }
        }
    }
}
impl std::error::Error for MailboxCallerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Guard(error) => Some(error),
            Self::Ineligible => None,
        }
    }
}

async fn mailbox_route_snapshot<'e>(
    executor: impl Executor<'e, Database = Postgres>,
    node: &str,
    token: &str,
    epoch: i64,
    deadline: Instant,
) -> Result<Snapshot, MailboxCallerError> {
    let query = sqlx::query_as::<_, (String, String, String, OffsetDateTime, OffsetDateTime)>(
        "WITH route_clock AS MATERIALIZED (SELECT clock_timestamp() AS at)
         SELECT n.node_id,n.tenant_id,re.role_id,route_clock.at,l.lease_expires_at FROM nodes n
         JOIN node_leases l ON l.node_id=n.node_id
         JOIN role_execution re ON re.node_id=n.node_id AND re.tenant_id=n.tenant_id
         CROSS JOIN route_clock
         WHERE n.node_id=$1 AND l.fencing_token=$2 AND l.lease_epoch=$3
           AND l.lease_expires_at>route_clock.at
           AND l.handshake_channel_version=$4
           AND l.handshake_lease_epoch=l.lease_epoch
           AND l.handshake_token_sha256=sha256(convert_to(l.fencing_token, 'UTF8'))
           AND EXISTS(SELECT 1 FROM node_certificates c WHERE c.node_id=n.node_id
                      AND c.revoked_at IS NULL AND c.expires_at>route_clock.at)
           AND NOT EXISTS(SELECT 1 FROM card_imports ci WHERE ci.role_id=re.role_id)
         LIMIT 2",
    )
    .bind(node)
    .bind(token)
    .bind(epoch)
    .bind(crate::mailbox::claim::PREPARED_CHANNEL_VERSION);
    let rows = tokio::time::timeout_at(
        tokio::time::Instant::from_std(deadline),
        query.fetch_all(executor),
    )
    .await
    .map_err(|_| GuardError::Deadline)??;
    let [(node, tenant, role, at, lease_expires_at)] = rows.as_slice() else {
        return Err(MailboxCallerError::Ineligible);
    };
    let invalid = |_| sqlx::Error::Protocol("invalid stored mailbox caller route".into());
    Ok(Snapshot {
        binding: Binding {
            node: node.clone(),
            tenant: tenant.parse().map_err(invalid)?,
            role: role.parse().map_err(invalid)?,
        },
        at: crate::db::decode_utc_timestamp(*at, "at")?,
        lease_expires_at: crate::db::decode_utc_timestamp(*lease_expires_at, "lease_expires_at")?,
    })
}

impl NodeChannelState {
    /// Discover a sole local Role from this state's actual leased node, without
    /// a supplied Role/tenant or development-principal header. No HTTP surface.
    /// The result can stale immediately and never authorizes mailbox disclosure.
    pub async fn discover_mailbox_route(
        &self,
        node: &str,
        token: &str,
        epoch: i64,
    ) -> Result<MailboxCallerRoute, MailboxCallerError> {
        self.discover_mailbox_route_before(
            node,
            token,
            epoch,
            Instant::now() + Duration::from_secs(15),
        )
        .await
    }

    pub(crate) async fn discover_mailbox_route_before(
        &self,
        node: &str,
        token: &str,
        epoch: i64,
        deadline: Instant,
    ) -> Result<MailboxCallerRoute, MailboxCallerError> {
        let deadline = deadline.min(Instant::now() + Duration::from_secs(15));
        let binding = mailbox_route_snapshot(&self.pool, node, token, epoch, deadline)
            .await?
            .binding;
        let principal_route = authority::principal_write_route(
            &self.pool,
            &GrantSubject::Role(binding.role),
            binding.tenant,
            deadline,
        )
        .await?;
        // Routing takes a tenant guard and can wait. A successful initial
        // snapshot is not evidence that this session/binding is still current.
        let current = mailbox_route_snapshot(&self.pool, node, token, epoch, deadline).await?;
        if current.binding != binding {
            return Err(MailboxCallerError::Ineligible);
        }
        Ok(MailboxCallerRoute {
            binding,
            principal_route,
        })
    }
}
