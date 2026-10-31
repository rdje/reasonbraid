//! Current role Handle/Send conjunction, not original completion admission.

use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, GrantAction, GrantSubject, ResourceTarget, TenantId,
};
use sqlx::PgConnection;

use super::{Draft, Identity, SendError, SendOutcome};
use crate::authority::{
    self,
    principal::{principal_route, PrincipalRoute},
    transaction::GuardError,
    CommandAuthz, GuardMode, TenantTransaction,
};

#[derive(Debug)]
pub(crate) enum Error {
    Guard(GuardError),
    NotLocalRole,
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
            Self::NotLocalRole => f.write_str("mailbox sender is not a role of this tenant"),
            Self::BindingChanged => f.write_str("mailbox caller routing changed"),
            Self::Retired(role) => write!(f, "mailbox caller role {role} is retired"),
        }
    }
}

/// Private actual-context routing check, not serializable caller or host proof.
pub(crate) struct Checked<'a> {
    principal: &'a GrantSubject,
    role: AgentRoleId,
    route: PrincipalRoute,
}

impl Checked<'_> {
    pub(super) fn sender(&self) -> String {
        self.role.to_string()
    }
    pub(super) fn command(&self, tenant: TenantId) -> CommandAuthz {
        CommandAuthz {
            actor: actor_handle_for_subject(self.principal),
            principal: self.principal.clone(),
            delegation: None,
            action: GrantAction::MessageSend,
            target: ResourceTarget::Tenant { tenant_id: tenant },
        }
    }
    pub(super) async fn validate(&self, conn: &mut PgConnection) -> Result<(), Error> {
        if principal_route(conn, self.principal).await? != self.route {
            return Err(Error::BindingChanged);
        }
        if authority::role_retired(conn, &self.role.to_string()).await? {
            return Err(Error::Retired(self.role));
        }
        Ok(())
    }
}

/// Caller independently authenticates this ACTUAL principal, never constructs
/// it from a stored command's role ID. Actual retained scopes/liveness and BOTH
/// own MessageHandle/MessageSend permissions are checked before cached lookup
/// and at one fresh post-root/quota instant. No caller boolean or cached permit.
///
/// This composes send only: original source/policy/depth/ACK/once/host/lease gates
/// and atomic accounting/receipt/answer remain PEER-COLLAB.4.4.3.4.6.3.2/4/6.
#[allow(dead_code)] // Private completion foundation; no endpoint calls it yet.
pub(crate) async fn send_in_tx(
    context: &mut TenantTransaction<'_>,
    tenant: TenantId,
    principal: &GrantSubject,
    draft: &Draft<'_>,
) -> Result<SendOutcome, SendError> {
    let checked = check_caller(context, tenant, principal).await?;
    let tx = context
        .transaction(tenant, GuardMode::Shared)
        .map_err(Error::from)?;
    super::send_with_identity_in_tx(tx, tenant, Identity::Handling(&checked), draft).await
}

/// Routing DATA checked against the actual retained context, never caller proof.
pub(crate) async fn check_caller<'a>(
    context: &mut TenantTransaction<'_>,
    tenant: TenantId,
    principal: &'a GrantSubject,
) -> Result<Checked<'a>, SendError> {
    let GrantSubject::Role(role) = principal else {
        return Err(Error::NotLocalRole.into());
    };
    let route = principal_route(
        context
            .connection(tenant, GuardMode::Shared)
            .map_err(Error::from)?,
        principal,
    )
    .await
    .map_err(Error::from)?;
    for scope in route.scopes(tenant) {
        context
            .require_scope(scope, GuardMode::Shared)
            .map_err(Error::from)?;
    }
    if route.enrollment != Some(tenant) {
        return Err(Error::NotLocalRole.into());
    }
    Ok(Checked {
        principal,
        role: *role,
        route,
    })
}

pub(crate) async fn send_original_in_tx(
    context: &mut TenantTransaction<'_>,
    tenant: TenantId,
    principal: &GrantSubject,
    source: &crate::mailbox::settlement::report::publication::Original,
    draft: &Draft<'_>,
) -> Result<SendOutcome, SendError> {
    if source.tenant() != tenant || !source.matches_caller(principal) {
        return Err(Error::Guard(GuardError::ScopeMismatch).into());
    }
    let checked = check_caller(context, tenant, principal).await?;
    let tx = context
        .transaction(tenant, GuardMode::Shared)
        .map_err(Error::from)?;
    super::send_with_identity_in_tx(
        tx,
        tenant,
        Identity::Original {
            caller: &checked,
            source,
        },
        draft,
    )
    .await
}

#[cfg(test)]
pub(super) mod tests;
