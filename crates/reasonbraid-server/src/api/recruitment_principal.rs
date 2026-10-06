//! Minimal principal routing shared by recruitment writes. These reads discover
//! coordination IDs; callers recheck the route and liveness under retained guards.

use std::collections::BTreeSet;

use reasonbraid_core::{GrantSubject, TenantId};
use sqlx::PgConnection;

use super::ControlApiError;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct PrincipalRoute {
    pub(super) enrollment: Option<TenantId>,
    retirement: Option<TenantId>,
}

impl PrincipalRoute {
    pub(super) fn scopes(&self, target: TenantId) -> BTreeSet<TenantId> {
        [Some(target), self.enrollment, self.retirement]
            .into_iter()
            .flatten()
            .collect()
    }
}

fn stored_tenant(value: String) -> Result<TenantId, ControlApiError> {
    value.parse().map_err(|_| {
        ControlApiError::internal_with_log(
            "invalid stored recruitment principal tenant route".to_owned(),
        )
    })
}

/// Identity/retirement tenant IDs only, without evaluating foreign policy.
pub(super) async fn principal_route(
    conn: &mut PgConnection,
    principal: &GrantSubject,
) -> Result<PrincipalRoute, ControlApiError> {
    let GrantSubject::Role(role) = principal else {
        return Ok(PrincipalRoute {
            enrollment: None,
            retirement: None,
        });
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
