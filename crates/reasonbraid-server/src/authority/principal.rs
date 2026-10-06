//! Minimal principal routing shared by guarded writes. These reads discover
//! coordination IDs; callers recheck the route and liveness under retained guards.

use std::collections::BTreeSet;

use reasonbraid_core::{GrantSubject, TenantId};
use sqlx::PgConnection;

use super::transaction::GuardError;

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct PrincipalRoute {
    pub(crate) enrollment: Option<TenantId>,
    retirement: Option<TenantId>,
}

impl PrincipalRoute {
    pub(crate) fn scopes(&self, target: TenantId) -> BTreeSet<TenantId> {
        [Some(target), self.enrollment, self.retirement]
            .into_iter()
            .flatten()
            .collect()
    }
}

fn stored_tenant(value: String) -> Result<TenantId, GuardError> {
    value.parse().map_err(|_| {
        GuardError::Storage(sqlx::Error::Protocol(
            "invalid stored principal tenant route".to_owned(),
        ))
    })
}

/// Identity/retirement tenant IDs only, without evaluating foreign policy.
pub(crate) async fn principal_route(
    conn: &mut PgConnection,
    principal: &GrantSubject,
) -> Result<PrincipalRoute, GuardError> {
    let GrantSubject::Role(role) = principal else {
        return Ok(PrincipalRoute::default());
    };
    let enrollment: Option<String> =
        sqlx::query_scalar("SELECT tenant_id FROM agent_roles WHERE role_id = $1")
            .bind(role.to_string())
            .fetch_optional(&mut *conn)
            .await?;
    let retirement: Option<String> =
        sqlx::query_scalar("SELECT tenant_id FROM role_retirements WHERE role_id = $1")
            .bind(role.to_string())
            .fetch_optional(&mut *conn)
            .await?;
    Ok(PrincipalRoute {
        enrollment: enrollment.map(stored_tenant).transpose()?,
        retirement: retirement.map(stored_tenant).transpose()?,
    })
}
