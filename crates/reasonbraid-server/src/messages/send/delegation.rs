//! Explicit on-behalf-of ROLE sending on an actual guarded transaction.

use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, DelegationConstraints, GrantAction, GrantSubject,
    ResourceTarget, TenantId,
};
use sqlx::PgConnection;

use super::{Draft, Identity, SendError, SendOutcome};
use crate::authority::{
    self,
    principal::{principal_route, PrincipalRoute},
    transaction::GuardError,
    CommandAuthz, Delegation, GuardMode, TenantTransaction,
};

#[derive(Debug)]
pub(crate) enum Error {
    Guard(GuardError),
    SourceNotLocalRole,
    BindingChanged,
    Retired(AgentRoleId),
}

impl From<GuardError> for Error {
    fn from(error: GuardError) -> Self {
        Self::Guard(error)
    }
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Guard(GuardError::Storage(error))
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Guard(error) => write!(f, "{error}"),
            Self::SourceNotLocalRole => {
                f.write_str("delegated sender is not a role of this tenant")
            }
            Self::BindingChanged => f.write_str("delegated caller or source routing changed"),
            Self::Retired(role) => write!(f, "delegated caller or source role {role} is retired"),
        }
    }
}

/// Private routing snapshot. Only the entry below constructs it after checking
/// the actual context's complete scope set; this is not serialized caller proof.
pub(super) struct Checked<'a> {
    principal: &'a GrantSubject,
    constraints: &'a DelegationConstraints,
    role: AgentRoleId,
    caller_route: PrincipalRoute,
    source_route: PrincipalRoute,
}

impl Checked<'_> {
    pub(super) fn sender(&self) -> String {
        self.role.to_string()
    }

    pub(super) fn command(&self, tenant: TenantId) -> CommandAuthz {
        CommandAuthz {
            actor: actor_handle_for_subject(self.principal),
            principal: self.principal.clone(),
            delegation: Some(Delegation {
                subject: self.constraints.on_behalf_of.clone(),
                scope: self.constraints.scope.clone(),
            }),
            action: GrantAction::MessageSend,
            target: ResourceTarget::Tenant { tenant_id: tenant },
        }
    }

    pub(super) async fn validate(&self, conn: &mut PgConnection) -> Result<(), Error> {
        let caller = principal_route(conn, self.principal).await?;
        let source = principal_route(conn, &self.constraints.on_behalf_of).await?;
        if caller != self.caller_route || source != self.source_route {
            return Err(Error::BindingChanged);
        }
        for principal in [self.principal, &self.constraints.on_behalf_of] {
            if let GrantSubject::Role(role) = principal {
                if authority::role_retired(conn, &role.to_string()).await? {
                    return Err(Error::Retired(*role));
                }
            }
        }
        Ok(())
    }
}

/// The caller authenticates its real principal independently. Constraint and
/// principal values alone are DATA. The authority engine checks caller OWN and
/// delegated source permissions, each with its real grant/boundary/selector.
/// Source role owns sender/quota; actual caller remains actor in both audits.
///
/// Every caller/source routing and retirement scope must already be retained by
/// this context. No guard expansion, pool, commit or original execution proof.
/// New delegated sends check before key lookup and again after root/quota waits;
/// exact existing-key payload comparison and collision rollback remain caller duties.
#[allow(dead_code)] // Private composition foundation; activation is PEER-COLLAB.4.4.3.4.6.4.
pub(crate) async fn send_in_tx(
    context: &mut TenantTransaction<'_>,
    tenant: TenantId,
    principal: &GrantSubject,
    constraints: &DelegationConstraints,
    draft: &Draft<'_>,
) -> Result<SendOutcome, SendError> {
    let checked = check_caller(context, tenant, principal, constraints).await?;
    let tx = context
        .transaction(tenant, GuardMode::Shared)
        .map_err(Error::from)?;
    super::send_with_identity_in_tx(tx, tenant, Identity::Delegated(&checked), draft).await
}

/// Routing validation shared with actual administrative/send conjunction.
pub(super) async fn check_caller<'a>(
    context: &mut TenantTransaction<'_>,
    tenant: TenantId,
    principal: &'a GrantSubject,
    constraints: &'a DelegationConstraints,
) -> Result<Checked<'a>, SendError> {
    let GrantSubject::Role(role) = constraints.on_behalf_of else {
        return Err(Error::SourceNotLocalRole.into());
    };
    let conn = context
        .connection(tenant, GuardMode::Shared)
        .map_err(Error::from)?;
    let caller_route = principal_route(conn, principal)
        .await
        .map_err(Error::from)?;
    let source_route = principal_route(conn, &constraints.on_behalf_of)
        .await
        .map_err(Error::from)?;
    for scope in caller_route
        .scopes(tenant)
        .union(&source_route.scopes(tenant))
    {
        context
            .require_scope(*scope, GuardMode::Shared)
            .map_err(Error::from)?;
    }
    if source_route.enrollment != Some(tenant) {
        return Err(Error::SourceNotLocalRole.into());
    }
    Ok(Checked {
        principal,
        constraints,
        role,
        caller_route,
        source_route,
    })
}

#[cfg(test)]
pub(super) mod tests;
