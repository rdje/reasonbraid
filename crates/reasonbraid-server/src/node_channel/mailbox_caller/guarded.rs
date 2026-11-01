//! Original guarded callback lifetime, never a serializable admission permit.

use super::{mailbox_route_snapshot, MailboxCallerError, MailboxCallerRoute, NodeChannelState};
use crate::authority::{
    self,
    transaction::{transact_with_error, GuardError, GuardMode, TenantTransaction},
    ProfileAdminError,
};
use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;
use reasonbraid_core::GrantSubject;
use sqlx::{Postgres, Transaction};
use std::time::{Duration, Instant};

/// Borrowed only from the actual complete-guard runner. No constructor accepts
/// cached route DATA; no clone, decode, pool, commit or guard-upgrade method.
pub(crate) struct MailboxCaller<'tx, 'connection> {
    transaction: &'tx mut TenantTransaction<'connection>,
    route: MailboxCallerRoute,
    token: String,
    epoch: i64,
    deadline: Instant,
}

impl<'tx, 'connection> MailboxCaller<'tx, 'connection> {
    /// Original authenticated session metadata, never a renewal/dispatch permit.
    pub(crate) fn lease_epoch(&self) -> i64 {
        self.epoch
    }

    pub(crate) fn route(&self) -> &MailboxCallerRoute {
        &self.route
    }

    /// Same caller-owned transaction, only for the already guarded home tenant.
    /// Callbacks must not issue transaction-control SQL or external work.
    pub(crate) fn transaction(
        &mut self,
    ) -> Result<&mut Transaction<'connection, Postgres>, MailboxCallerError> {
        Ok(self
            .transaction
            .transaction(self.route.tenant_id(), GuardMode::Shared)?)
    }

    /// Lend the SAME guarded context to existing atomic mailbox controllers.
    /// It retains the runner's complete scopes and has no acquisition, commit or
    /// guard-upgrade API. Controllers receive the actual Role derived from this caller.
    pub(crate) fn tenant_transaction(
        &mut self,
    ) -> Result<&mut TenantTransaction<'connection>, MailboxCallerError> {
        self.transaction
            .require_scope(self.route.tenant_id(), GuardMode::Shared)?;
        Ok(&mut *self.transaction)
    }

    /// Fresh DATA after preceding domain waits. Later claim/report services must
    /// compose their final predicates with this clock; this is no cached permit.
    pub(crate) async fn revalidate(&mut self) -> Result<DateTime<Utc>, MailboxCallerError> {
        Ok(self.revalidate_window().await?.0)
    }

    /// Actual SQL (evaluation time, locked lease expiry), restrictive DATA only.
    /// This pair cannot grant action or renew/extend an original command window.
    pub(crate) async fn revalidate_window(
        &mut self,
    ) -> Result<(DateTime<Utc>, DateTime<Utc>), MailboxCallerError> {
        let tenant = self.route.tenant_id();
        let scopes = self.route.coordination_scopes();
        for scope in &scopes {
            self.transaction.require_scope(*scope, GuardMode::Shared)?;
        }
        let conn = self.transaction.connection(tenant, GuardMode::Shared)?;
        match authority::require_live_principal(
            conn,
            &GrantSubject::Role(self.route.role_id()),
            tenant,
            &self.route.principal_route,
            &scopes,
        )
        .await
        {
            Ok(()) => (),
            Err(ProfileAdminError::Transaction(error)) => return Err(error.into()),
            Err(ProfileAdminError::Retired(_) | ProfileAdminError::BindingChanged) => {
                return Err(MailboxCallerError::Ineligible);
            }
        }
        // Lock first, without a time predicate/projection. The following separate
        // statement samples time only after this actual lease-row wait ends.
        let lease: Option<String> = sqlx::query_scalar(
            "SELECT node_id FROM node_leases WHERE node_id=$1 AND fencing_token=$2
             AND lease_epoch=$3 FOR UPDATE",
        )
        .bind(self.route.node_id())
        .bind(&self.token)
        .bind(self.epoch)
        .fetch_optional(&mut *conn)
        .await?;
        if lease.is_none() {
            return Err(MailboxCallerError::Ineligible);
        }
        let snapshot = mailbox_route_snapshot(
            &mut *conn,
            self.route.node_id(),
            &self.token,
            self.epoch,
            self.deadline,
        )
        .await?;
        if snapshot.binding != self.route.binding {
            return Err(MailboxCallerError::Ineligible);
        }
        Ok((snapshot.at, snapshot.lease_expires_at))
    }
}

impl NodeChannelState {
    /// The runner owns pool/guard acquisition and commit/rollback. An error from
    /// either callback or final session validation aborts the entire operation.
    /// E retains domain errors and the original uncertain GuardError variants.
    /// The request closure owns its inputs; only the runner lends a transaction.
    pub(crate) async fn with_mailbox_caller<T, E, F>(
        &self,
        node: &str,
        token: &str,
        epoch: i64,
        body: F,
    ) -> Result<T, E>
    where
        T: Send,
        E: From<MailboxCallerError> + From<GuardError> + Send,
        F: for<'tx, 'connection> FnOnce(
                MailboxCaller<'tx, 'connection>,
            ) -> BoxFuture<'tx, Result<T, E>>
            + Send
            + 'static,
    {
        self.with_mailbox_caller_before(
            node,
            token,
            epoch,
            Instant::now() + Duration::from_secs(15),
            body,
        )
        .await
    }

    /// Reuse one request deadline across confirmed probes. An internal caller
    /// may shorten the normal cap, never renew it after a lower-lock wait.
    pub(crate) async fn with_mailbox_caller_before<T, E, F>(
        &self,
        node: &str,
        token: &str,
        epoch: i64,
        deadline: Instant,
        body: F,
    ) -> Result<T, E>
    where
        T: Send,
        E: From<MailboxCallerError> + From<GuardError> + Send,
        F: for<'tx, 'connection> FnOnce(
                MailboxCaller<'tx, 'connection>,
            ) -> BoxFuture<'tx, Result<T, E>>
            + Send
            + 'static,
    {
        let deadline = deadline.min(Instant::now() + Duration::from_secs(15));
        let route = self
            .discover_mailbox_route_before(node, token, epoch, deadline)
            .await
            .map_err(E::from)?;
        let guards: Vec<_> = route
            .coordination_scopes()
            .into_iter()
            .map(|scope| (scope, GuardMode::Shared))
            .collect();
        let token = token.to_owned();
        transact_with_error(
            &self.pool,
            &guards,
            authority::principal_write_limits(deadline)?,
            move |tx| {
                Box::pin(async move {
                    let mut caller = MailboxCaller {
                        transaction: tx,
                        route,
                        token,
                        epoch,
                        deadline,
                    };
                    caller.revalidate().await.map_err(E::from)?;
                    // Body receives a reborrow. The runner retains the original
                    // context and rechecks after every successful callback returns.
                    let value = body(MailboxCaller {
                        transaction: &mut *caller.transaction,
                        route: caller.route.clone(),
                        token: caller.token.clone(),
                        epoch: caller.epoch,
                        deadline: caller.deadline,
                    })
                    .await?;
                    caller.revalidate().await.map_err(E::from)?;
                    Ok(value)
                })
            },
        )
        .await
    }
}

#[cfg(test)]
mod tests;
