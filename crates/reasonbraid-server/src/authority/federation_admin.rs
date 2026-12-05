//! Federation direction administration as ONE guarded transaction per verb
//! (`SIGNOFF-REPAIR.3.3.4.12`).
//!
//! Three verbs over one table, so one module — but three DISTINCT transaction
//! bodies, because their state machines differ: a proposal is an upsert, an
//! acceptance is a conditional update that must tell two idle states apart, and a
//! revocation is a conditional update whose idle state is a no-op the caller is
//! told about in its own response field.
//!
//! # Why these take the EXCLUSIVE guard
//!
//! Derived, and it is `SIGNOFF-REPAIR.3.3.4.9`'s first reason rather than its
//! second. None of these advances the tenant's revocation epoch, so none is a
//! revocation in the sense `.10.2` is. What they all are is a **classify-then-write
//! over a row that may not exist**: each decides `applied` against `no_op` or a
//! refusal from how many rows its statement touched, and a row lock cannot cover
//! an absent row. Under READ COMMITTED a concurrent proposal can insert the
//! direction between another verb's look and its write, so the exactness has to
//! come from tenant-level exclusion.
//!
//! # One application-state tenant, plus caller coordination
//!
//! Each verb writes only the LOCAL tenant's own direction row — the pairing is
//! both-sides precisely so that neither side mutates the other's — and the
//! acceptance's cross-domain receipt is a local row naming a remote reference. A
//! proposal additionally READS `tenants` to check its counterparty exists, which
//! is the minimal foreign-ID existence probe the guard contract permits: it
//! decodes no foreign policy and mutates no foreign state.
//! Distinct acting-role enrollment/retirement scopes are retained Shared through
//! commit. They identify the caller and need not identify either counterparty.
//!
//! Card import declares both keys in one sorted set: the importing tenant
//! Exclusive and the origin Shared (`SIGNOFF-REPAIR.3.3.4.12.1`). Either
//! direction writer is therefore ordered against its allowlist read and the
//! dependent import writes. Call transitions integrate that same coordination
//! under `PEER-COLLAB.4.3.2.2.2.3.9.2.2`.

use std::{
    collections::BTreeSet,
    time::{Duration as StdDuration, Instant},
};

use reasonbraid_core::{
    actor_handle_for_subject, AdministrativeEffectRecord, AdministrativeOperation,
    AdministrativeOutcome, AdministrativeRefusal, AgentRoleId, GrantAction, GrantSubject,
    ResourceTarget, TenantId, UtcTimestamp,
};

use super::effects::{bounded_detail, record_administrative_effect_in_tx};
use super::principal::{principal_route, PrincipalRoute};
use super::transaction::{
    transact_with_error, transact_with_limits, GuardError, GuardMode, Limits, TenantTransaction,
};
use super::{authorize_in_tx, role_retired, AuthorityTransactionError, CommandAuthz};

/// Calling-role refusals precede admission and carry no authorization receipt.
#[derive(Debug)]
pub(crate) enum DirectionAdminError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for DirectionAdminError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for DirectionAdminError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

/// Routing and the final transaction consume one existing operation ceiling.
fn direction_limits(deadline: Instant) -> Result<Limits, GuardError> {
    let millis = deadline
        .saturating_duration_since(Instant::now())
        .as_millis();
    if millis == 0 {
        return Err(GuardError::Deadline);
    }
    let total = StdDuration::from_millis(millis.min(15_000) as u64);
    Limits::shortened(
        total.min(StdDuration::from_secs(5)),
        total.min(StdDuration::from_secs(10)),
        total,
    )
}

/// Discover only coordination IDs; admission remains in the final transaction.
async fn direction_principal_route(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    deadline: Instant,
) -> Result<PrincipalRoute, GuardError> {
    match principal {
        GrantSubject::Human(_) => Ok(PrincipalRoute::default()),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                direction_limits(deadline)?,
                move |tx| {
                    Box::pin(async move {
                        principal_route(
                            tx.connection(tenant_id, GuardMode::Shared)?,
                            &routing_principal,
                        )
                        .await
                    })
                },
            )
            .await
        }
    }
}

async fn require_direction_principal(
    conn: &mut sqlx::PgConnection,
    principal: &GrantSubject,
    tenant_id: TenantId,
    initial: &PrincipalRoute,
    scopes: &BTreeSet<TenantId>,
) -> Result<(), DirectionAdminError> {
    let current = principal_route(conn, principal).await?;
    if current.enrollment != initial.enrollment || !current.scopes(tenant_id).is_subset(scopes) {
        return Err(DirectionAdminError::BindingChanged);
    }
    if let GrantSubject::Role(role) = principal {
        if role_retired(conn, &role.to_string()).await? {
            return Err(DirectionAdminError::Retired(*role));
        }
    }
    Ok(())
}

fn direction_guards(
    scopes: &BTreeSet<TenantId>,
    tenant_id: TenantId,
) -> Vec<(TenantId, GuardMode)> {
    scopes
        .iter()
        .map(|scope| {
            (
                *scope,
                if *scope == tenant_id {
                    GuardMode::Exclusive
                } else {
                    GuardMode::Shared
                },
            )
        })
        .collect()
}

/// What a proposal decided. Every variant COMMITTED.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposeResult {
    /// The direction was created, or its terms changed.
    Proposed {
        agreement_id: String,
    },
    /// The direction already stood on exactly these terms. The response is
    /// identical to `Proposed`'s; the record is where they differ.
    Unchanged {
        agreement_id: String,
    },
    /// The named counterparty is not a tenant of this deployment.
    ///
    /// ⛔ Before `SIGNOFF-REPAIR.3.3.4.12` this was a RAISED foreign-key
    /// violation and a `500`. A proposal must name a real counterparty, so the
    /// answer distinguishing a real tenant from an absent one is intrinsic to the
    /// operation rather than an incidental leak — and tenant ids are unguessable,
    /// so it is an existence check on an id the caller already holds.
    UnknownRemote,
    Denied {
        reason: String,
    },
}

/// What an acceptance decided. Every variant COMMITTED.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptResult {
    Accepted,
    /// This side's row is proposed, but the counterparty has no live direction
    /// toward this tenant (`SIGNOFF-REPAIR.5.3.1`). An acceptance pins the
    /// counterparty's terms — the receipt's `remote_ref` and the row's
    /// `accepted_against` are its digest — so there must be terms to pin.
    /// Before this variant the wire message already said *the remote side
    /// must propose first*, and the code did not require it.
    NoCounterparty {
        remote_tenant_id: TenantId,
    },
    /// This side already accepted. The request is already satisfied.
    AlreadyAccepted,
    /// There is no proposed direction here to accept — none was ever made, or
    /// this side revoked. ONE wire answer with [`Self::AlreadyAccepted`], as
    /// `.9` and `.10.2` established; the record tells them apart.
    NothingProposed,
    Denied {
        reason: String,
    },
}

/// What a revocation decided. Every variant COMMITTED.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevokeDirectionResult {
    Revoked,
    /// Nothing to revoke: already revoked, or no direction was ever recorded.
    /// The caller is told so by the existing `revoked: 0` response field.
    NothingToRevoke,
    Denied {
        reason: String,
    },
}

/// One admitted direction request and what it did.
#[derive(Debug, Clone)]
pub struct DirectionOutcome<T> {
    /// The admission this request committed; also the effect record's id when
    /// this result recorded one.
    pub record_id: String,
    pub result: T,
}

/// The deterministic direction id. It is derived rather than stored-and-read, so
/// a caller receives the same id whether the proposal changed anything or not.
fn agreement_id(tenant: TenantId, remote: TenantId) -> String {
    format!("fed_{tenant}_{remote}")
}

/// The admission shared by all three verbs: the local tenant's `tenant_admin`,
/// evaluated on the guarded connection at `at`.
///
/// A direction is the LOCAL tenant's own record of a relationship, so the local
/// administrator is the right and only authority for it. Accepting is not a
/// permission the remote side grants; it is this side's own statement.
async fn admit(
    tx: &mut TenantTransaction<'_>,
    principal: &GrantSubject,
    tenant_id: TenantId,
    at: UtcTimestamp,
) -> Result<Result<String, (String, String)>, GuardError> {
    let authz = CommandAuthz {
        actor: actor_handle_for_subject(principal),
        principal: principal.clone(),
        delegation: None,
        action: GrantAction::TenantAdmin,
        target: ResourceTarget::Tenant { tenant_id },
    };
    let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
    Ok(match authorize_in_tx(&mut *conn, &authz, at).await? {
        super::AuthorizationOutcome::Allowed { record_id, .. } => Ok(record_id),
        super::AuthorizationOutcome::Denied { record_id, reason } => Err((record_id, reason)),
    })
}

/// Record one direction verb's final outcome on the caller's transaction.
async fn record(
    tx: &mut TenantTransaction<'_>,
    tenant_id: TenantId,
    record_id: &str,
    operation: AdministrativeOperation,
    outcome: AdministrativeOutcome,
    at: UtcTimestamp,
) -> Result<(), GuardError> {
    let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
    record_administrative_effect_in_tx(
        &mut *conn,
        &AdministrativeEffectRecord {
            record_id: record_id.parse().map_err(|_| {
                GuardError::Storage(sqlx::Error::Protocol(
                    "the admission this effect names is not a record id".into(),
                ))
            })?,
            tenant_id,
            operation,
            // None of the three verbs takes a reason on the wire, so none is
            // recorded. Requiring one would be a wire change this leaf was not
            // asked to invent.
            submitted_reason: None,
            outcome,
            effected_at: at,
        },
    )
    .await?;
    Ok(())
}

/// Propose (or re-propose) one direction, in ONE exclusive-guard transaction.
pub(crate) async fn propose_direction_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    remote_tenant_id: TenantId,
    directory_visibility: bool,
    recruitment: bool,
    expires_at: Option<UtcTimestamp>,
) -> Result<DirectionOutcome<ProposeResult>, DirectionAdminError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = direction_principal_route(pool, principal, tenant_id, deadline).await?;
    let scopes = initial_principal.scopes(tenant_id);
    let guards = direction_guards(&scopes, tenant_id);
    let principal = principal.clone();
    transact_with_error(pool, &guards, direction_limits(deadline)?, move |tx| {
        Box::pin(async move {
            require_direction_principal(
                tx.connection(tenant_id, GuardMode::Exclusive)?,
                &principal,
                tenant_id,
                &initial_principal,
                &scopes,
            )
            .await?;
            let at = tx.database_now_utc().await?;
            let record_id = match admit(tx, &principal, tenant_id, at).await? {
                Ok(id) => id,
                Err((record_id, reason)) => {
                    return Ok(DirectionOutcome {
                        record_id,
                        result: ProposeResult::Denied { reason },
                    })
                }
            };
            let id = agreement_id(tenant_id, remote_tenant_id);

            // ⛔ The counterparty check runs BEFORE the insert, and it is not
            // defensive habit: `federation_agreements.remote_tenant_id` references
            // `tenants`, so an absent counterparty RAISES a foreign-key violation
            // — which would abort the transaction now carrying the admission and
            // this effect record, making the refusal unrecordable
            // (`docs/knowledge/a-raised-constraint-cannot-be-a-recorded-refusal.md`).
            let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
            let remote_exists: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM tenants WHERE tenant_id = $1)")
                    .bind(remote_tenant_id.to_string())
                    .fetch_one(&mut *conn)
                    .await?;
            let (result, outcome) = if !remote_exists {
                (
                    ProposeResult::UnknownRemote,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::NotFound,
                        detail: bounded_detail(
                            "no such tenant to federate with in this deployment".to_owned(),
                        ),
                    },
                )
            } else {
                // The `WHERE` on the conflict arm is what separates `applied` from
                // `no_op`: re-proposing the SAME terms touches no column, returns
                // no row, and records a no-op — the shape `.9` established for a
                // breaker re-arm. The response is identical either way.
                // The terms digest rides every proposal (`SIGNOFF-REPAIR.5.3.1`),
                // and a re-proposal that changes the terms clears the acceptance
                // it had — `accepted_against` with it, since that acceptance was
                // against the old terms.
                let terms_digest = crate::federation::terms_digest(
                    &tenant_id.to_string(),
                    &remote_tenant_id.to_string(),
                    directory_visibility,
                    recruitment,
                );
                // The lifetime (`SIGNOFF-REPAIR.5.3.4`) is not a term — it does
                // not enter the digest — but moving it is a change to the
                // direction, so it resets the row like any other change.
                let changed: Option<String> = sqlx::query_scalar(
                    "INSERT INTO federation_agreements \
                     (agreement_id, tenant_id, remote_tenant_id, directory_visibility, \
                      recruitment, status, terms_digest, expires_at) \
                     VALUES ($1, $2, $3, $4, $5, 'proposed', $6, $7) \
                     ON CONFLICT (tenant_id, remote_tenant_id) DO UPDATE SET \
                         directory_visibility = EXCLUDED.directory_visibility, \
                         recruitment = EXCLUDED.recruitment, \
                         terms_digest = EXCLUDED.terms_digest, \
                         expires_at = EXCLUDED.expires_at, \
                         status = 'proposed', accepted_at = NULL, accepted_against = NULL \
                     WHERE federation_agreements.directory_visibility \
                               IS DISTINCT FROM EXCLUDED.directory_visibility \
                        OR federation_agreements.recruitment \
                               IS DISTINCT FROM EXCLUDED.recruitment \
                        OR federation_agreements.expires_at \
                               IS DISTINCT FROM EXCLUDED.expires_at \
                        OR federation_agreements.status IS DISTINCT FROM 'proposed' \
                     RETURNING agreement_id",
                )
                .bind(&id)
                .bind(tenant_id.to_string())
                .bind(remote_tenant_id.to_string())
                .bind(directory_visibility)
                .bind(recruitment)
                .bind(&terms_digest)
                .bind(
                    expires_at
                        .map(crate::db::encode_utc_timestamp)
                        .transpose()?,
                )
                .fetch_optional(&mut *conn)
                .await?;
                match changed {
                    Some(agreement_id) => (
                        ProposeResult::Proposed { agreement_id },
                        AdministrativeOutcome::Applied {},
                    ),
                    None => (
                        ProposeResult::Unchanged {
                            agreement_id: id.clone(),
                        },
                        AdministrativeOutcome::NoOp {
                            detail: bounded_detail(
                                "the direction already stood on exactly these terms".to_owned(),
                            ),
                        },
                    ),
                }
            };

            record(
                tx,
                tenant_id,
                &record_id,
                AdministrativeOperation::FederationDirectionPropose { remote_tenant_id },
                outcome,
                at,
            )
            .await?;
            Ok(DirectionOutcome { record_id, result })
        })
    })
    .await
}

/// Accept the remote side's proposal — this tenant's OWN row — in ONE
/// exclusive-guard transaction, with its cross-domain receipt.
pub(crate) async fn accept_direction_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    remote_tenant_id: TenantId,
) -> Result<DirectionOutcome<AcceptResult>, DirectionAdminError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = direction_principal_route(pool, principal, tenant_id, deadline).await?;
    let scopes = initial_principal.scopes(tenant_id);
    let guards = direction_guards(&scopes, tenant_id);
    let principal = principal.clone();
    transact_with_error(pool, &guards, direction_limits(deadline)?, move |tx| {
        Box::pin(async move {
            require_direction_principal(
                tx.connection(tenant_id, GuardMode::Exclusive)?,
                &principal,
                tenant_id,
                &initial_principal,
                &scopes,
            )
            .await?;
            let at = tx.database_now_utc().await?;
            let record_id = match admit(tx, &principal, tenant_id, at).await? {
                Ok(id) => id,
                Err((record_id, reason)) => {
                    return Ok(DirectionOutcome {
                        record_id,
                        result: AcceptResult::Denied { reason },
                    })
                }
            };
            let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
            // This side's own row first, so the two idle answers keep their
            // precedence and their ONE wire message.
            let own_status: Option<String> = sqlx::query_scalar(
                "SELECT status FROM federation_agreements \
                 WHERE tenant_id = $1 AND remote_tenant_id = $2",
            )
            .bind(tenant_id.to_string())
            .bind(remote_tenant_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;
            // The COUNTERPARTY'S live direction toward this tenant, and its terms
            // digest (`SIGNOFF-REPAIR.5.3.1`): the thing an acceptance pins. A
            // foreign-row READ under this tenant's guard is the same minimal
            // probe a proposal makes of `tenants` — it decodes no foreign policy
            // and mutates nothing of the counterparty's; a revoked row is not a
            // direction. Until this read the acceptance wrote the counterparty's
            // tenant id into a receipt column declared to hold a digest.
            // Expiry is judged at this lookup's statement start, after guard and
            // admission waits. `at` remains the earlier authority evaluation time.
            let counterparty_terms: Option<String> = sqlx::query_scalar(
                "SELECT terms_digest FROM federation_agreements \
                 WHERE tenant_id = $2 AND remote_tenant_id = $1 AND status <> 'revoked' \
                   AND (expires_at IS NULL OR expires_at > statement_timestamp())",
            )
            .bind(tenant_id.to_string())
            .bind(remote_tenant_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;

            let (result, outcome) = match (own_status.as_deref(), counterparty_terms) {
                (Some("proposed"), Some(against)) => {
                    // Keep the post-guard authority evaluation time for this row.
                    sqlx::query(
                        "UPDATE federation_agreements \
                         SET status = 'accepted', accepted_at = $3, accepted_against = $4 \
                         WHERE tenant_id = $1 AND remote_tenant_id = $2 AND status = 'proposed'",
                    )
                    .bind(tenant_id.to_string())
                    .bind(remote_tenant_id.to_string())
                    .bind(crate::db::encode_utc_timestamp(at)?)
                    .bind(&against)
                    .execute(&mut *conn)
                    .await?;
                    // The cross-domain receipt (`.1.4`, ADR-026), in the SAME
                    // transaction as the status change it describes — and its
                    // remote reference is now the digest the column promises:
                    // the counterparty's terms as this side accepted them.
                    crate::receipts::record_in_tx(
                        &mut *conn,
                        &tenant_id.to_string(),
                        &remote_tenant_id.to_string(),
                        crate::receipts::KIND_AGREEMENT,
                        &against,
                        &agreement_id(tenant_id, remote_tenant_id),
                    )
                    .await?;
                    (AcceptResult::Accepted, AdministrativeOutcome::Applied {})
                }
                (Some("proposed"), None) => (
                    AcceptResult::NoCounterparty { remote_tenant_id },
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidTransition,
                        detail: bounded_detail(
                            "the counterparty has no live direction toward this tenant to accept against"
                                .to_owned(),
                        ),
                    },
                ),
                (Some("accepted"), _) => (
                    AcceptResult::AlreadyAccepted,
                    AdministrativeOutcome::NoOp {
                        detail: bounded_detail(
                            "this side had already accepted the direction".to_owned(),
                        ),
                    },
                ),
                _ => (
                    AcceptResult::NothingProposed,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidTransition,
                        detail: bounded_detail("no proposed direction here to accept".to_owned()),
                    },
                ),
            };

            record(
                tx,
                tenant_id,
                &record_id,
                AdministrativeOperation::FederationDirectionAccept { remote_tenant_id },
                outcome,
                at,
            )
            .await?;
            Ok(DirectionOutcome { record_id, result })
        })
    })
    .await
}

/// Revoke this tenant's direction, in ONE exclusive-guard transaction.
pub(crate) async fn revoke_direction_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    remote_tenant_id: TenantId,
) -> Result<DirectionOutcome<RevokeDirectionResult>, DirectionAdminError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = direction_principal_route(pool, principal, tenant_id, deadline).await?;
    let scopes = initial_principal.scopes(tenant_id);
    let guards = direction_guards(&scopes, tenant_id);
    let principal = principal.clone();
    transact_with_error(pool, &guards, direction_limits(deadline)?, move |tx| {
        Box::pin(async move {
            require_direction_principal(
                tx.connection(tenant_id, GuardMode::Exclusive)?,
                &principal,
                tenant_id,
                &initial_principal,
                &scopes,
            )
            .await?;
            let at = tx.database_now_utc().await?;
            let record_id = match admit(tx, &principal, tenant_id, at).await? {
                Ok(id) => id,
                Err((record_id, reason)) => {
                    return Ok(DirectionOutcome {
                        record_id,
                        result: RevokeDirectionResult::Denied { reason },
                    })
                }
            };
            let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
            let revoked = sqlx::query(
                "UPDATE federation_agreements SET status = 'revoked' \
                 WHERE tenant_id = $1 AND remote_tenant_id = $2 AND status != 'revoked'",
            )
            .bind(tenant_id.to_string())
            .bind(remote_tenant_id.to_string())
            .execute(&mut *conn)
            .await?
            .rows_affected();

            let (result, outcome) = if revoked > 0 {
                (
                    RevokeDirectionResult::Revoked,
                    AdministrativeOutcome::Applied {},
                )
            } else {
                (
                    RevokeDirectionResult::NothingToRevoke,
                    AdministrativeOutcome::NoOp {
                        detail: bounded_detail(
                            "no live direction here to revoke — already revoked, or never recorded"
                                .to_owned(),
                        ),
                    },
                )
            };

            record(
                tx,
                tenant_id,
                &record_id,
                AdministrativeOperation::FederationDirectionRevoke { remote_tenant_id },
                outcome,
                at,
            )
            .await?;
            Ok(DirectionOutcome { record_id, result })
        })
    })
    .await
}
