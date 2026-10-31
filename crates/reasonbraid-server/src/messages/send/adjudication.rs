//! Current administrative/send conjunction; saved original composition is separate.

use reasonbraid_core::{
    actor_handle_for_subject, DelegationConstraints, GrantAction, GrantSubject, ResourceTarget,
    TenantId,
};
use sqlx::PgConnection;

use super::{delegation, handling, Draft, Identity, SendError, SendOutcome};
use crate::authority::{CommandAuthz, GuardMode, TenantTransaction};

enum Sender<'a> {
    Role(handling::Checked<'a>),
    Delegated(delegation::Checked<'a>),
}

/// Constructed only after checking the actual retained caller/source scopes.
/// This routing snapshot is neither serializable credentials nor a host permit.
pub(super) struct Checked<'a> {
    principal: &'a GrantSubject,
    sender: Sender<'a>,
}

impl Checked<'_> {
    pub(super) fn sender(&self) -> String {
        match &self.sender {
            Sender::Role(checked) => checked.sender(),
            Sender::Delegated(checked) => checked.sender(),
        }
    }
    pub(super) fn command(&self, tenant: TenantId) -> CommandAuthz {
        match &self.sender {
            Sender::Role(checked) => checked.command(tenant),
            Sender::Delegated(checked) => checked.command(tenant),
        }
    }
    pub(super) fn administrative(&self, tenant: TenantId) -> CommandAuthz {
        CommandAuthz {
            actor: actor_handle_for_subject(self.principal),
            principal: self.principal.clone(),
            delegation: None,
            action: GrantAction::TenantAdmin,
            target: ResourceTarget::Tenant { tenant_id: tenant },
        }
    }
    pub(super) async fn validate(&self, conn: &mut PgConnection) -> Result<(), SendError> {
        match &self.sender {
            Sender::Role(checked) => Ok(checked.validate(conn).await?),
            Sender::Delegated(checked) => Ok(checked.validate(conn).await?),
        }
    }
}

/// Actual independently authenticated principal, optionally with supplied
/// explicit delegation to a local Role. The kernel independently evaluates
/// caller OWN TenantAdmin and caller/source MessageSend at the SAME advancing
/// post-root/quota instant, including before existing-key content lookup.
/// TenantAdmin is never delegated or inferred from a stored audit/role ID.
///
/// Actual final administrative audit metadata is returned alongside Send audit.
/// The caller owns the whole transaction and must bind its final effect. This
/// component alone validates no saved original report/body/source/ACK/answer,
/// node/lease/host premise and creates no correction or execution attempt.
#[allow(dead_code)] // Private component; original correction controller is child6.4.2.
pub(crate) async fn send_in_tx(
    context: &mut TenantTransaction<'_>,
    tenant: TenantId,
    principal: &GrantSubject,
    constraints: Option<&DelegationConstraints>,
    draft: &Draft<'_>,
) -> Result<SendOutcome, SendError> {
    let sender = match constraints {
        Some(constraints) => Sender::Delegated(
            delegation::check_caller(context, tenant, principal, constraints).await?,
        ),
        None => Sender::Role(handling::check_caller(context, tenant, principal).await?),
    };
    let checked = Checked { principal, sender };
    let tx = context.transaction(tenant, GuardMode::Shared)?;
    super::send_with_identity_in_tx(tx, tenant, Identity::Adjudicated(&checked), draft).await
}

#[cfg(test)]
pub(super) mod tests;
