//! Node administration as ONE guarded transaction per verb
//! (`SIGNOFF-REPAIR.3.3.4.10`).
//!
//! The parent's census measured five routes in three different shapes. This
//! module takes them one child at a time: `.10.1` enrollment-token issuance,
//! then `.10.2` certificate revocation and `.10.3` the inbox verbs.
//!
//! # Why this one takes a SHARED guard
//!
//! `SIGNOFF-REPAIR.3.3.4.9` took the exclusive guard and said why; the reasons it
//! gave do not hold here, so this takes the shared one. Deriving the mode rather
//! than inheriting it is the point:
//!
//! - there is no classify-then-write over a possibly-absent row. A single
//!   `INSERT … ON CONFLICT DO NOTHING RETURNING` decides `applied` against
//!   `refused` atomically, so nothing needs tenant-level exclusion to be exact;
//! - concurrent issuance for the SAME node is already serialized by migration
//!   0018's partial unique index, at the granularity that actually conflicts;
//! - issuance touches no state the reservation path reads, so there is no
//!   ordering to buy with exclusion.
//!
//! What the guard must do is order the whole request against an authority
//! change, and shared mode does that: a revocation takes the guard EXCLUSIVELY,
//! so it fences this transaction entirely rather than landing between its
//! admission and its write. Exclusive mode would add no invariant and would
//! block every concurrent thread command in the tenant.
//!
//! Enrollment-token issuance also retains each distinct acting-role identity/
//! retirement scope in Shared mode through commit and rechecks that route and
//! retirement after guard waits, before admission. This does not widen its target
//! mode or change its one-outstanding-token decision.
//!
//! # There is no target row to verify here, and that is measured
//!
//! `node_enrollment_tokens.node_id` has no foreign key to `nodes`, deliberately:
//! a token is issued BEFORE the node it names exists, which is what the token is
//! for. So the tenant-bound target check the parent anticipated has nothing to
//! bind to at issuance — the row is stamped with the ADMITTED tenant, and the
//! question of whether a node may later enroll into that tenant is lineage at
//! REDEMPTION, owned by `SIGNOFF-REPAIR.4.1`. Inventing a refusal here would be
//! a wire change on another leaf's finding.

use std::time::{Duration as StdDuration, Instant};

use reasonbraid_core::{
    actor_handle_for_subject, AdministrativeEffectRecord, AdministrativeOperation,
    AdministrativeOutcome, AdministrativeRefusal, AdministrativeTargetId, AgentRoleId, GrantAction,
    GrantSubject, ResourceTarget, TenantId, UtcTimestamp,
};
use serde_json::Value;

use super::effects::{bounded_detail, record_administrative_effect_in_tx};
use super::principal::{principal_route, PrincipalRoute};
use super::transaction::{
    transact_with_error, transact_with_limits, GuardError, GuardMode, Limits,
};
use super::{authorize_in_tx, role_retired, AuthorityTransactionError, CommandAuthz};

/// What the one transaction decided. Every variant COMMITTED; the caller maps it
/// to a status code and must not infer that a non-`Issued` result rolled the
/// admission back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenIssueResult {
    Issued {
        token_id: String,
        nonce: String,
        expires_at: UtcTimestamp,
    },
    /// An unused token for this node is already outstanding. The established
    /// `409 invalid_command` contract, preserved exactly.
    AlreadyOutstanding,
    /// The node serves a RETIRED role (`PARTICIPATION.3.2.1`): a retired role
    /// does not come back through a new machine, so no token is issued.
    RoleRetired,
    /// The caller was refused by the authority evaluated inside the guard.
    Denied { reason: String },
}

/// One admitted issuance attempt and what it did.
#[derive(Debug, Clone)]
pub struct TokenIssue {
    /// The admission this request committed; also the effect record's id when
    /// this result recorded one.
    pub record_id: String,
    pub result: TokenIssueResult,
}

/// Calling-role refusals precede admission and carry no invented receipt.
#[derive(Debug)]
pub(crate) enum TokenIssueError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for TokenIssueError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for TokenIssueError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

/// Principal routing and the final node action consume one operation budget.
fn node_admin_limits(deadline: Instant) -> Result<Limits, GuardError> {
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

/// Admit, insert and record under complete retained shared guards: the target
/// and each distinct acting-role identity/retirement scope retain Shared mode.
///
/// `node_id` and `host_claim` are the caller's own values, bound as parameters.
/// The token id and nonce stay server-generated and opaque.
pub(crate) async fn issue_enrollment_token_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    node_id: &str,
    host_claim: &str,
    ttl: StdDuration,
) -> Result<TokenIssue, TokenIssueError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = match principal {
        // Preserve a Human's original direct Shared acquisition.
        GrantSubject::Human(_) => PrincipalRoute::default(),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                node_admin_limits(deadline)?,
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
            .await?
        }
    };
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| (*scope, GuardMode::Shared))
        .collect();
    let principal = principal.clone();
    let node_id = node_id.to_owned();
    let host_claim = host_claim.to_owned();
    transact_with_error(pool, &guards, node_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant_id).is_subset(&scopes)
            {
                return Err(TokenIssueError::BindingChanged);
            }
            if let GrantSubject::Role(role) = &principal {
                if role_retired(conn, &role.to_string()).await? {
                    return Err(TokenIssueError::Retired(*role));
                }
            }
            // Database time AFTER the guard wait: authority that ended while
            // this request queued must be evaluated as ended, and the token's
            // lifetime runs from the instant the decision was actually made
            // rather than from a process clock read before it.
            let at = tx.database_now_utc().await?;
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let authz = CommandAuthz {
                actor: actor_handle_for_subject(&principal),
                principal: principal.clone(),
                delegation: None,
                action: GrantAction::TenantAdmin,
                target: ResourceTarget::Tenant { tenant_id },
            };
            let record_id = match authorize_in_tx(&mut *conn, &authz, at).await? {
                super::AuthorizationOutcome::Allowed { record_id, .. } => record_id,
                super::AuthorizationOutcome::Denied { record_id, reason } => {
                    // The denial record IS the evidence. No operation existed,
                    // so there is no final effect to describe.
                    return Ok(TokenIssue {
                        record_id,
                        result: TokenIssueResult::Denied { reason },
                    });
                }
            };

            // `PARTICIPATION.3.2.1` (DOC-0257): a node that serves a RETIRED role
            // gets no token, by the dev rule's own id (a node's id is its
            // role's) or by the role it runs (`role_execution`). Checked after
            // the admission, so the refusal is recorded like any other.
            let serves_retired: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM role_retirements r WHERE r.tenant_id = $2 \
                 AND (r.role_id = $1 OR r.role_id IN \
                      (SELECT e.role_id FROM role_execution e WHERE e.node_id = $1)))",
            )
            .bind(&node_id)
            .bind(tenant_id.to_string())
            .fetch_one(&mut *conn)
            .await?;

            // A token that LAPSED unused is stamped superseded first, in THIS
            // transaction (`SIGNOFF-REPAIR.4.1.1`). 0018's partial index keyed
            // `used_at IS NULL`, and an expired token still satisfies that, so a
            // lapsed token occupied the index for ever and closed the node's only
            // enrollment path — while the `409` told the operator to "expire it",
            // the one recovery that could not work.
            //
            // ⛔ The liveness is evaluated HERE rather than in the index predicate
            // because a partial index predicate must be IMMUTABLE and `now()` is
            // not (migration 0059 says the same). `at` is the same database time
            // the admission was evaluated at, so a token that lapsed while this
            // request queued for the guard is treated as lapsed.
            //
            // ⚠️ Scoped to the ADMITTED tenant. A lapsed token owned by another
            // tenant still blocks, deliberately: superseding it would be a write
            // into another tenant's rows while holding only this tenant's guard,
            // which is a worse thing than the narrow block it would relieve.
            //
            // The stamp is `superseded_at` and never `used_at`: this token was
            // never redeemed, and recording it as used would make the token store
            // lie to anyone reading it. No separate effect record is written — the
            // issuance's own effect already names this node, and the column is the
            // durable evidence that the replacement happened.
            sqlx::query(
                "UPDATE node_enrollment_tokens SET superseded_at = $3 \
                 WHERE node_id = $1 AND tenant_id = $2 \
                   AND used_at IS NULL AND superseded_at IS NULL AND expires_at <= $3",
            )
            .bind(&node_id)
            .bind(tenant_id.to_string())
            .bind(crate::db::encode_utc_timestamp(at)?)
            .execute(&mut *conn)
            .await?;

            // ⛔ `ON CONFLICT DO NOTHING RETURNING` rather than letting the
            // partial unique index raise. A constraint violation ABORTS the
            // transaction, which would take the admission and the effect record
            // down with it — so the established `409` could not be recorded as
            // an outcome at all. Returning zero rows is the same refusal without
            // the abort.
            //
            // `issued_under` is the admission that allowed THIS issuance
            // (`SIGNOFF-REPAIR.4.1.2`). The record was written by `authorize_in_tx`
            // in this same transaction and already carries the `grant_id` and
            // `boundary_id` it selected, so revoking either can later void exactly
            // the tokens that authority issued — never a whole tenant's.
            let issued: Option<(String, String, time::OffsetDateTime)> = if serves_retired {
                None
            } else {
                let expires_at = at.checked_add_duration(ttl).ok_or_else(|| {
                    sqlx::Error::Protocol(
                        "the token expiry is outside the supported UTC calendar".into(),
                    )
                })?;
                sqlx::query_as(
                    "INSERT INTO node_enrollment_tokens \
                 (token_id, tenant_id, node_id, host_claim, nonce, expires_at, issued_under) \
                 VALUES ('ntk_' || gen_random_uuid()::text, $1, $2, $3, \
                         gen_random_uuid()::text, $4, $5) \
                 ON CONFLICT DO NOTHING \
                 RETURNING token_id, nonce, expires_at",
                )
                .bind(tenant_id.to_string())
                .bind(&node_id)
                .bind(&host_claim)
                .bind(crate::db::encode_utc_timestamp(expires_at)?)
                .bind(&record_id)
                .fetch_optional(&mut *conn)
                .await?
            };

            let (result, effect) = match issued {
                Some((token_id, nonce, expires_at)) => (
                    TokenIssueResult::Issued {
                        token_id,
                        nonce,
                        expires_at: crate::db::decode_utc_timestamp(expires_at, "expires_at")?,
                    },
                    AdministrativeOutcome::Applied {},
                ),
                None if serves_retired => (
                    TokenIssueResult::RoleRetired,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidTransition,
                        detail: bounded_detail("the role this node serves is retired".to_owned()),
                    },
                ),
                None => (
                    TokenIssueResult::AlreadyOutstanding,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidCommand,
                        detail: bounded_detail(
                            "an unused enrollment token for that node is already outstanding"
                                .to_owned(),
                        ),
                    },
                ),
            };

            record_administrative_effect_in_tx(
                &mut *conn,
                &AdministrativeEffectRecord {
                    record_id: record_id.parse().map_err(|_| {
                        GuardError::Storage(sqlx::Error::Protocol(
                            "the admission this effect names is not a record id".into(),
                        ))
                    })?,
                    tenant_id,
                    operation: AdministrativeOperation::NodeEnrollTokenIssue {
                        node_id: AdministrativeTargetId::new(node_id.clone()).map_err(|error| {
                            GuardError::Storage(sqlx::Error::Protocol(format!(
                                "the issuance target id is unusable: {error}"
                            )))
                        })?,
                    },
                    // The wire body carries no reason, so there is none to
                    // record. Requiring one would be a wire change this leaf was
                    // told not to invent.
                    submitted_reason: None,
                    outcome: effect,
                    effected_at: at,
                },
            )
            .await?;

            Ok(TokenIssue { record_id, result })
        })
    })
    .await
}

// ── Node certificate revocation (`SIGNOFF-REPAIR.3.3.4.10.2`) ────────────────
//
// # Why THIS one takes the exclusive guard
//
// Derived, and it lands the other way from `.10.1` above. Node revocation bumps
// the tenant's revocation epoch, which is what invalidates every cached node-side
// admission decision — so this IS a revocation in the sense the guard contract
// means, and `SIGNOFF-REPAIR.3.3.4.8` established that a revocation takes the
// EXCLUSIVE mode precisely so that it fences every admission which has not
// already selected its evidence. A shared acquisition here would leave the book's
// stated ordering false for one of the three writers that advance the epoch.
//
// # What the superseded shape got wrong beyond the missing record
//
// The tenant-bound existence probe ran as its OWN pool query, and the mutation
// that followed matched on `node_id` alone — so the check and the act were two
// different reads of two different snapshots. Both now happen inside one
// transaction, and the UPDATE carries its own tenant predicate rather than
// trusting the probe that preceded it.

use reasonbraid_core::AdministrativeReason;

/// What the one transaction decided. Every variant COMMITTED.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeRevokeResult {
    /// Active certificates were revoked and the tenant's epoch advanced once.
    Revoked { certificates: i64 },
    /// The node exists and every certificate it has is already revoked — the
    /// repeated-revocation shape. No epoch change.
    AlreadyRevoked,
    /// The node exists and has never had a certificate to revoke.
    NoCertificate,
    /// No such node in the admitted tenant — missing and foreign are one answer.
    NotFound,
    /// The caller was refused by the authority evaluated inside the guard.
    Denied { reason: String },
    /// The submitted reason is outside its documented bounds.
    InvalidReason(String),
}

/// One admitted node revocation and what it did.
#[derive(Debug, Clone)]
pub struct NodeRevocation {
    pub record_id: String,
    /// Database time sampled inside the transaction, after the guard wait — the
    /// instant the decision, the mutation and the epoch bump actually share.
    pub effected_at: UtcTimestamp,
    pub result: NodeRevokeResult,
}

/// Calling-role refusals precede admission and carry no invented receipt.
#[derive(Debug)]
pub(crate) enum NodeRevokeError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for NodeRevokeError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for NodeRevokeError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

/// Admit, select, revoke and record with the target Exclusive and each distinct
/// acting-role identity/retirement scope Shared, all retained through commit.
pub(crate) async fn revoke_node_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    node_id: &str,
    submitted_reason: &str,
) -> Result<NodeRevocation, NodeRevokeError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = match principal {
        // Preserve a Human's direct Exclusive acquisition: no role routing.
        GrantSubject::Human(_) => PrincipalRoute::default(),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                node_admin_limits(deadline)?,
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
            .await?
        }
    };
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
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
        .collect();
    let principal = principal.clone();
    let node_id = node_id.to_owned();
    let submitted_reason = submitted_reason.to_owned();
    transact_with_error(pool, &guards, node_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant_id).is_subset(&scopes)
            {
                return Err(NodeRevokeError::BindingChanged);
            }
            if let GrantSubject::Role(role) = &principal {
                if role_retired(conn, &role.to_string()).await? {
                    return Err(NodeRevokeError::Retired(*role));
                }
            }
            // Database time AFTER the guard wait: authority that ended while this
            // revocation queued must be evaluated as ended.
            let at = tx.database_now_utc().await?;
            let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
            let authz = CommandAuthz {
                actor: actor_handle_for_subject(&principal),
                principal: principal.clone(),
                delegation: None,
                action: GrantAction::TenantAdmin,
                target: ResourceTarget::Tenant { tenant_id },
            };
            let record_id = match authorize_in_tx(&mut *conn, &authz, at).await? {
                super::AuthorizationOutcome::Allowed { record_id, .. } => record_id,
                super::AuthorizationOutcome::Denied { record_id, reason } => {
                    return Ok(NodeRevocation {
                        record_id,
                        effected_at: at,
                        result: NodeRevokeResult::Denied { reason },
                    });
                }
            };

            // The reason is checked AFTER admission, preserving the established
            // order in which a malformed request still leaves an audit record.
            let reason = match AdministrativeReason::new(submitted_reason.clone()) {
                Ok(reason) => reason,
                Err(error) => {
                    return Ok(NodeRevocation {
                        record_id,
                        effected_at: at,
                        result: NodeRevokeResult::InvalidReason(error.to_string()),
                    })
                }
            };
            let operation = AdministrativeOperation::NodeRevoke {
                node_id: AdministrativeTargetId::new(node_id.clone()).map_err(|error| {
                    GuardError::Storage(sqlx::Error::Protocol(format!(
                        "the revocation target id is unusable: {error}"
                    )))
                })?,
            };

            // Tenant-bound selection inside the guard, locked before the change.
            // This replaces a probe that ran on the pool, outside the transaction
            // whose decision depended on it.
            let node: Option<(String,)> = sqlx::query_as(
                "SELECT node_id FROM nodes WHERE node_id = $1 AND tenant_id = $2 FOR UPDATE",
            )
            .bind(&node_id)
            .bind(tenant_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;

            let (result, effect) = if node.is_none() {
                (
                    NodeRevokeResult::NotFound,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::NotFound,
                        detail: bounded_detail(
                            "no enrolled node with that id in this tenant".to_owned(),
                        ),
                    },
                )
            } else {
                // The UPDATE carries its own tenant predicate rather than
                // trusting the select above: the binding is then visible in the
                // statement that actually writes.
                let revoked = sqlx::query(
                    "UPDATE node_certificates c SET revoked_at = $3 \
                     WHERE c.node_id = $1 AND c.revoked_at IS NULL \
                       AND EXISTS (SELECT 1 FROM nodes n \
                                   WHERE n.node_id = c.node_id AND n.tenant_id = $2)",
                )
                .bind(&node_id)
                .bind(tenant_id.to_string())
                .bind(crate::db::encode_utc_timestamp(at)?)
                .execute(&mut *conn)
                .await?
                .rows_affected() as i64;

                if revoked > 0 {
                    super::bump_revocation_epoch(&mut *conn, &tenant_id.to_string()).await?;
                    (
                        NodeRevokeResult::Revoked {
                            certificates: revoked,
                        },
                        AdministrativeOutcome::Applied {},
                    )
                } else {
                    // The wire answers one 409 either way. The record is where a
                    // repeat stops being the same fact as a node that never had
                    // a certificate at all — one extra query, on the refusal
                    // path only.
                    let had: i64 = sqlx::query_scalar(
                        "SELECT COUNT(*) FROM node_certificates WHERE node_id = $1",
                    )
                    .bind(&node_id)
                    .fetch_one(&mut *conn)
                    .await?;
                    if had > 0 {
                        (
                            NodeRevokeResult::AlreadyRevoked,
                            AdministrativeOutcome::NoOp {
                                detail: bounded_detail(
                                    "every certificate this node has was already revoked"
                                        .to_owned(),
                                ),
                            },
                        )
                    } else {
                        (
                            NodeRevokeResult::NoCertificate,
                            AdministrativeOutcome::Refused {
                                code: AdministrativeRefusal::InvalidTransition,
                                detail: bounded_detail(
                                    "the node has never had a certificate to revoke".to_owned(),
                                ),
                            },
                        )
                    }
                }
            };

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
                    submitted_reason: Some(reason),
                    outcome: effect,
                    effected_at: at,
                },
            )
            .await?;

            Ok(NodeRevocation {
                record_id,
                effected_at: at,
                result,
            })
        })
    })
    .await
}

// ── Node inbox administration (`SIGNOFF-REPAIR.3.3.4.10.3`) ──────────────────
//
// Three operator verbs over one table, and three DISTINCT transaction bodies:
// their state machines differ, and forcing them into a shared body would be the
// mistake `SIGNOFF-REPAIR.3.3.4.8` avoided only because its two revocation
// targets genuinely were the same machine.
//
// # The defect these close is cross-tenant, and it was measured rather than read
//
// `node_inbox` has carried a `tenant_id` column since migration 0003, and none of
// the three verbs used it. A probe run before this repair, with an administrator
// of tenant A acting on a node whose inbox rows belong to tenant B:
//
//   quarantine a foreign row  -> 200
//   replay a foreign row      -> 200
//   prune a foreign inbox     -> 200  {"deleted":2,"before":2,"after":0}
//
// The prune DESTROYED both of the other tenant's rows. Each verb now selects
// bound to the admitted tenant, so a foreign target is indistinguishable from an
// absent one — `SIGNOFF-REPAIR.3.1`'s rule — and mutates nothing.
//
// # Why these three take the SHARED guard
//
// None of them writes authority and none advances the revocation epoch, so none
// is a revocation in the sense `.10.2` is. What they need is to be fenced BY a
// revocation, and shared mode gives that. Exactness against a concurrent
// administrator comes from `FOR UPDATE` on the inbox row, which is the
// granularity that actually conflicts.

/// What a quarantine decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuarantineResult {
    Quarantined {
        at: UtcTimestamp,
    },
    /// The command is already quarantined — the request is already satisfied.
    AlreadyQuarantined {
        at: UtcTimestamp,
    },
    /// No such command in this node's inbox IN THIS TENANT. Missing and foreign
    /// are one answer.
    NotInInbox,
    Denied {
        reason: String,
    },
    InvalidReason(String),
}

/// What a replay decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayResult {
    Replayed,
    /// A risky retry has its own command; this parent must not run again.
    Superseded,
    /// An earlier incarnation of this node may have run the command
    /// (`SIGNOFF-REPAIR.11.52`): only the possible-duplicate replay may re-run it.
    PossibleDuplicate,
    /// The command exists and is not dead-lettered, so there is no quarantine to
    /// reverse.
    NotDeadLettered,
    NotInInbox,
    Denied {
        reason: String,
    },
}

/// What a possible-duplicate replay decided (`SIGNOFF-REPAIR.4.4.7.2.2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DuplicateReplayResult {
    /// A new command carries the authorization and its own fresh reservation.
    Replayed {
        command_id: String,
        reservation_id: String,
    },
    /// The command exists and is not quarantined for want of this authorization:
    /// the flag attaches to nothing else.
    NotAwaitingAuthorization,
    NotInInbox,
    /// The thread's ceiling has no room for the possible duplicate; the denial
    /// is recorded in the ledger like any other.
    BudgetDenied {
        detail: String,
    },
    InvalidReason(String),
    Denied {
        reason: String,
    },
}

/// What a prune decided. The counts are the operator's receipt and are measured
/// inside the same transaction as the delete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PruneResult {
    Pruned {
        /// Every row this call removed — the three classes below, summed.
        deleted: i64,
        /// Rows the node acknowledged holding, aged by `acknowledged_at`.
        deleted_delivered: i64,
        /// Unacknowledged rows that reached §10.6's `expired`,
        /// aged by the admitting grant's own `expires_at`
        /// (`SIGNOFF-REPAIR.11.24.1.1.2.1.1`).
        deleted_expired: i64,
        /// Unacknowledged rows that reached §10.6's `revoked`, aged by
        /// the instant of the revocation itself
        /// (`SIGNOFF-REPAIR.11.24.1.1.2.1.1.1`). A revocation with no recoverable
        /// instant leaves its rows retained.
        deleted_revoked: i64,
        before: i64,
        after: i64,
        cutoff: UtcTimestamp,
    },
    /// Nothing was old enough, or the node has no rows in this tenant at all.
    /// The counts are still the caller's answer, and so is the cutoff.
    NothingToPrune {
        before: i64,
        after: i64,
        cutoff: UtcTimestamp,
    },
    Denied {
        reason: String,
    },
    InvalidWindow(String),
}

/// One admitted inbox administration and what it did.
#[derive(Debug, Clone)]
pub struct InboxAdministration<T> {
    pub record_id: String,
    /// Database time sampled inside the transaction, after the guard wait.
    pub effected_at: UtcTimestamp,
    pub result: T,
}

/// The admission every inbox verb shares: shared guard, database time after the
/// wait, and the admission written on the same connection.
///
/// Returning the record id rather than a closure keeps each verb's body its own,
/// which is the point — they differ below this line.
macro_rules! admit_or_return {
    ($conn:expr, $principal:expr, $tenant_id:expr, $at:expr, $denied:expr) => {{
        let evaluated_at: UtcTimestamp = $at;
        let authz = CommandAuthz {
            actor: actor_handle_for_subject($principal),
            principal: $principal.clone(),
            delegation: None,
            action: GrantAction::TenantAdmin,
            target: ResourceTarget::Tenant {
                tenant_id: $tenant_id,
            },
        };
        match authorize_in_tx(&mut *$conn, &authz, evaluated_at).await? {
            super::AuthorizationOutcome::Allowed { record_id, .. } => record_id,
            super::AuthorizationOutcome::Denied { record_id, reason } => {
                // The denial record IS the evidence; no operation existed.
                return Ok(InboxAdministration {
                    record_id,
                    effected_at: evaluated_at,
                    result: $denied(reason),
                });
            }
        }
    }};
}

/// Calling-role refusals precede admission and carry no invented receipt.
#[derive(Debug)]
pub(crate) enum QuarantineError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for QuarantineError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for QuarantineError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

/// Quarantine one inbox command while retaining the target and each distinct
/// acting-role identity/retirement scope Shared through the final commit.
pub(crate) async fn quarantine_command_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    node_id: &str,
    command_id: &str,
    submitted_reason: &str,
) -> Result<InboxAdministration<QuarantineResult>, QuarantineError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = match principal {
        // Preserve a Human's original direct Shared acquisition.
        GrantSubject::Human(_) => PrincipalRoute::default(),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                node_admin_limits(deadline)?,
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
            .await?
        }
    };
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| (*scope, GuardMode::Shared))
        .collect();
    let principal = principal.clone();
    let node_id = node_id.to_owned();
    let command_id = command_id.to_owned();
    let submitted_reason = submitted_reason.to_owned();
    transact_with_error(pool, &guards, node_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant_id).is_subset(&scopes)
            {
                return Err(QuarantineError::BindingChanged);
            }
            if let GrantSubject::Role(role) = &principal {
                if role_retired(conn, &role.to_string()).await? {
                    return Err(QuarantineError::Retired(*role));
                }
            }
            let at = tx.database_now_utc().await?;
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let record_id = admit_or_return!(conn, &principal, tenant_id, at, |reason| {
                QuarantineResult::Denied { reason }
            });

            let reason = match AdministrativeReason::new(submitted_reason.clone()) {
                Ok(reason) => reason,
                Err(error) => {
                    return Ok(InboxAdministration {
                        record_id,
                        effected_at: at,
                        result: QuarantineResult::InvalidReason(error.to_string()),
                    })
                }
            };
            let operation = inbox_operation(&node_id, &command_id, true)?;

            // Tenant-bound selection inside the guard, locked before the change.
            // The tenant predicate is the repair: without it this verb mutated
            // another tenant's row and answered 200.
            let row: Option<(Option<time::OffsetDateTime>,)> = sqlx::query_as(
                "SELECT quarantined_at FROM node_inbox \
                 WHERE node_id = $1 AND command_id = $2 AND tenant_id = $3 FOR UPDATE",
            )
            .bind(&node_id)
            .bind(&command_id)
            .bind(tenant_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;

            let (result, effect) = match row {
                None => (
                    QuarantineResult::NotInInbox,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidCommand,
                        detail: bounded_detail(
                            "no such command in that node's inbox in this tenant".to_owned(),
                        ),
                    },
                ),
                Some((Some(already),)) => (
                    QuarantineResult::AlreadyQuarantined {
                        at: crate::db::decode_utc_timestamp(already, "quarantined_at")?,
                    },
                    AdministrativeOutcome::NoOp {
                        detail: bounded_detail("the command was already quarantined".to_owned()),
                    },
                ),
                Some((None,)) => {
                    sqlx::query(
                        "UPDATE node_inbox SET quarantined_at = $4, quarantine_reason = $5 \
                         WHERE node_id = $1 AND command_id = $2 AND tenant_id = $3",
                    )
                    .bind(&node_id)
                    .bind(&command_id)
                    .bind(tenant_id.to_string())
                    .bind(crate::db::encode_utc_timestamp(at)?)
                    .bind(reason.as_str())
                    .execute(&mut *conn)
                    .await?;
                    (
                        QuarantineResult::Quarantined { at },
                        AdministrativeOutcome::Applied {},
                    )
                }
            };

            record_inbox_effect(
                &mut *conn,
                &record_id,
                tenant_id,
                operation,
                Some(reason),
                effect,
                at,
            )
            .await?;
            Ok(InboxAdministration {
                record_id,
                effected_at: at,
                result,
            })
        })
    })
    .await
}

/// What an operator's adjudication of an ambiguous attempt did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdjudicationResult {
    /// The verdict is on the row; the node applies it at its next handshake.
    Adjudicated {
        at: UtcTimestamp,
    },
    /// A verdict was already on the row (the node has not applied it yet).
    AlreadyAdjudicated {
        verdict: String,
        at: UtcTimestamp,
    },
    /// No OPEN ambiguous attempt with that id on a node of this tenant.
    NotOpen,
    Denied {
        reason: String,
    },
    InvalidReason(String),
    InvalidVerdict(String),
}

/// The two verdicts an operator may give (§11.3): the provider call happened
/// (`completed` — the charge stands, the result is lost, the thread's human
/// decides what next) or it did not (`failed_known` — nothing was charged, so a
/// re-ask carries no duplicate risk; the re-ask is the thread human's, the node
/// re-runs nothing by itself — `SIGNOFF-REPAIR.4.4.1`). The node lands the
/// attempt on the verdict with the admission as its evidence.
pub const ADJUDICATION_VERDICTS: [&str; 2] = ["completed", "failed_known"];

/// Calling-role refusals precede admission and carry no receipt.
#[derive(Debug)]
pub(crate) enum AdjudicationError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for AdjudicationError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for AdjudicationError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

/// Adjudicate one OPEN ambiguous attempt in ONE shared-guard transaction
/// (`SIGNOFF-REPAIR.11.4.7.2.1.5.5`): the §11.3 fourth option, which had no
/// path — `journal.reconcile` ran only on a server receipt.
///
/// The verdict is RECORDED on the row and not applied here: the node owns its
/// journal, and applies the verdict at its next handshake as a `Directive::
/// Adjudicated` naming this admission as the evidence, which is when the row
/// closes `adjudicated`. Until then the row stays open and lists its verdict,
/// so an operator can see a decision the node has not yet taken. The shared
/// guard is enough: nothing here changes authority or the revocation epoch.
/// Target and distinct caller scopes remain Shared through commit. Binding and
/// retirement are rechecked after waits before admission, within one total budget.
pub(crate) async fn adjudicate_ambiguous_attempt_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    node_id: &str,
    attempt_id: &str,
    verdict: &str,
    submitted_reason: &str,
) -> Result<InboxAdministration<AdjudicationResult>, AdjudicationError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = match principal {
        // Preserve a Human's original direct Shared acquisition.
        GrantSubject::Human(_) => PrincipalRoute::default(),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                node_admin_limits(deadline)?,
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
            .await?
        }
    };
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| (*scope, GuardMode::Shared))
        .collect();
    let principal = principal.clone();
    let node_id = node_id.to_owned();
    let attempt_id = attempt_id.to_owned();
    let verdict = verdict.to_owned();
    let submitted_reason = submitted_reason.to_owned();
    transact_with_error(pool, &guards, node_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant_id).is_subset(&scopes)
            {
                return Err(AdjudicationError::BindingChanged);
            }
            if let GrantSubject::Role(role) = &principal {
                if role_retired(conn, &role.to_string()).await? {
                    return Err(AdjudicationError::Retired(*role));
                }
            }
            let at = tx.database_now_utc().await?;
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let record_id = admit_or_return!(conn, &principal, tenant_id, at, |reason| {
                AdjudicationResult::Denied { reason }
            });
            if !ADJUDICATION_VERDICTS.contains(&verdict.as_str()) {
                return Ok(InboxAdministration {
                    record_id,
                    effected_at: at,
                    result: AdjudicationResult::InvalidVerdict(format!(
                        "`{verdict}` is not a verdict: one of {}",
                        ADJUDICATION_VERDICTS.join(", ")
                    )),
                });
            }
            let reason = match AdministrativeReason::new(submitted_reason.clone()) {
                Ok(reason) => reason,
                Err(error) => {
                    return Ok(InboxAdministration {
                        record_id,
                        effected_at: at,
                        result: AdjudicationResult::InvalidReason(error.to_string()),
                    })
                }
            };
            let unusable = |error: reasonbraid_core::AdministrativeTextError| {
                GuardError::Storage(sqlx::Error::Protocol(format!(
                    "the adjudication target id is unusable: {error}"
                )))
            };
            let operation = AdministrativeOperation::NodeAttemptAdjudicate {
                node_id: AdministrativeTargetId::new(node_id.as_str()).map_err(unusable)?,
                attempt_id: AdministrativeTargetId::new(attempt_id.as_str()).map_err(unusable)?,
            };

            // Tenant-bound selection inside the guard: the attempt's node must
            // belong to the admitted tenant, and the row must be OPEN.
            let row: Option<(Option<String>, Option<time::OffsetDateTime>)> = sqlx::query_as(
                "SELECT a.operator_verdict, a.adjudicated_at \
                 FROM node_ambiguous_attempts a JOIN nodes n ON n.node_id = a.node_id \
                 WHERE a.node_id = $1 AND a.attempt_id = $2 AND n.tenant_id = $3 \
                   AND a.closed_at IS NULL \
                 FOR UPDATE OF a",
            )
            .bind(&node_id)
            .bind(&attempt_id)
            .bind(tenant_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;
            let row = row
                .map(|(verdict, at)| {
                    let at = at
                        .map(|at| crate::db::decode_utc_timestamp(at, "adjudicated_at"))
                        .transpose()?;
                    Ok::<_, sqlx::Error>((verdict, at))
                })
                .transpose()?;

            let (result, effect) = match row {
                None => (
                    AdjudicationResult::NotOpen,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidCommand,
                        detail: bounded_detail(
                            "no open ambiguous attempt with that id on a node of this tenant"
                                .to_owned(),
                        ),
                    },
                ),
                Some((Some(existing), Some(when))) => (
                    AdjudicationResult::AlreadyAdjudicated {
                        verdict: existing,
                        at: when,
                    },
                    AdministrativeOutcome::NoOp {
                        detail: bounded_detail(
                            "the attempt already carries a verdict the node has not applied yet"
                                .to_owned(),
                        ),
                    },
                ),
                Some(_) => {
                    sqlx::query(
                        "UPDATE node_ambiguous_attempts \
                         SET operator_verdict = $3, operator_reason = $4, operator_record = $5, \
                             adjudicated_at = $6 \
                         WHERE node_id = $1 AND attempt_id = $2",
                    )
                    .bind(&node_id)
                    .bind(&attempt_id)
                    .bind(&verdict)
                    .bind(reason.as_str())
                    .bind(&record_id)
                    .bind(crate::db::encode_utc_timestamp(at)?)
                    .execute(&mut *conn)
                    .await?;
                    (
                        AdjudicationResult::Adjudicated { at },
                        AdministrativeOutcome::Applied {},
                    )
                }
            };

            record_inbox_effect(
                &mut *conn,
                &record_id,
                tenant_id,
                operation,
                Some(reason),
                effect,
                at,
            )
            .await?;
            Ok(InboxAdministration {
                record_id,
                effected_at: at,
                result,
            })
        })
    })
    .await
}

/// Possible-duplicate replay calling-role refusals precede admission and carry no receipt.
#[derive(Debug)]
pub(crate) enum DuplicateReplayError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for DuplicateReplayError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for DuplicateReplayError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

#[derive(sqlx::FromRow)]
struct DuplicateReplayTarget {
    quarantine_reason: Option<String>,
    thread_id: String,
    reservation_id: Option<String>,
    work_root_command_id: Option<String>,
    superseded_by_command_id: Option<String>,
    payload: Value,
    authz_ref: Option<String>,
    policy_digest: Option<String>,
}

/// Replay one dead-lettered command WITH the possible-duplicate authorization,
/// in one retained Shared-guard decision transaction (`SIGNOFF-REPAIR.4.4.7.2.2`; ROADMAP §11.3's
/// third policy, §14.6's only sanctioned retry of an `outcome_unknown`).
/// Target and distinct caller scopes remain Shared through commit; binding and
/// retirement are rechecked after waits, before admission, within one total budget.
///
/// Only a row the node dead-lettered for want of exactly this authorization
/// takes it: the node lost a provider response, recorded `outcome_unknown`, and
/// its retry gate refused `retry_requires_authorization`. A new command carries
/// `allow_possible_duplicate: true` and a FRESH reservation, reserved here
/// against the thread's ceiling on the dispatch's own path. The original stays
/// held, because the lost attempt may have consumed it (§14.6: *cancellation
/// releases only amounts not potentially consumed*), so the possible duplicate
/// is paid from its own bounded allowance, and a ceiling with no room refuses
/// the re-run. The parent stays quarantined with its original payload; the
/// successor receives a new cursor/decision and a server-owned logical root.
/// The effect is its own operation kind,
/// with the operator's reason, so the audit cannot mistake it for a replay.
pub(crate) async fn replay_command_with_possible_duplicate_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    node_id: &str,
    command_id: &str,
    submitted_reason: &str,
) -> Result<InboxAdministration<DuplicateReplayResult>, DuplicateReplayError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = match principal {
        // Preserve a Human's original direct Shared acquisition.
        GrantSubject::Human(_) => PrincipalRoute::default(),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                node_admin_limits(deadline)?,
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
            .await?
        }
    };
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| (*scope, GuardMode::Shared))
        .collect();
    let principal = principal.clone();
    let node_id = node_id.to_owned();
    let command_id = command_id.to_owned();
    let submitted_reason = submitted_reason.to_owned();
    transact_with_error(pool, &guards, node_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant_id).is_subset(&scopes)
            {
                return Err(DuplicateReplayError::BindingChanged);
            }
            if let GrantSubject::Role(role) = &principal {
                if role_retired(conn, &role.to_string()).await? {
                    return Err(DuplicateReplayError::Retired(*role));
                }
            }
            let at = tx.database_now_utc().await?;
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let record_id = admit_or_return!(conn, &principal, tenant_id, at, |reason| {
                DuplicateReplayResult::Denied { reason }
            });
            let reason = match AdministrativeReason::new(submitted_reason.clone()) {
                Ok(reason) => reason,
                Err(error) => {
                    return Ok(InboxAdministration {
                        record_id,
                        effected_at: at,
                        result: DuplicateReplayResult::InvalidReason(error.to_string()),
                    })
                }
            };
            let unusable = |error: reasonbraid_core::AdministrativeTextError| {
                GuardError::Storage(sqlx::Error::Protocol(format!(
                    "the inbox target id is unusable: {error}"
                )))
            };
            let operation = AdministrativeOperation::NodeCommandReplayPossibleDuplicate {
                node_id: AdministrativeTargetId::new(node_id.as_str()).map_err(unusable)?,
                command_id: AdministrativeTargetId::new(command_id.as_str()).map_err(unusable)?,
            };

            let row: Option<DuplicateReplayTarget> = sqlx::query_as(
                "SELECT quarantine_reason, thread_id, \
                        payload->'reservation'->>'reservation_id' AS reservation_id, \
                        work_root_command_id, superseded_by_command_id, \
                        payload, authz_ref, policy_digest \
                 FROM node_inbox \
                 WHERE node_id = $1 AND command_id = $2 AND tenant_id = $3 FOR UPDATE",
            )
            .bind(&node_id)
            .bind(&command_id)
            .bind(tenant_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;
            let awaiting = format!(
                "dead-lettered: {}",
                reasonbraid_core::RETRY_REQUIRES_AUTHORIZATION
            );
            // Include old physical outcomes: a result committed before this
            // migration did not write the new logical-outcome slot.
            let resolved = if let Some(target) = &row {
                crate::rls::set_tenant_claim(&mut *conn, &tenant_id.to_string()).await?;
                let root = target
                    .work_root_command_id
                    .as_deref()
                    .unwrap_or(&command_id);
                sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS (SELECT 1 FROM idempotency \
                     WHERE tenant_id = $1 AND idempotency_key = ANY($2) \
                       AND response_result <> 'null'::jsonb)",
                )
                .bind(tenant_id.to_string())
                .bind(vec![
                    crate::api::node_result_fold_key(&node_id, root),
                    crate::api::node_work_outcome_key(&node_id, root),
                ])
                .fetch_one(&mut *conn)
                .await?
            } else {
                false
            };
            // `SIGNOFF-REPAIR.11.52`: a quarantined row an EARLIER incarnation
            // may have run takes this authorization too. Its node's report never
            // came (the journal was lost with the machine), so the original
            // reservation is held here for the unknown outcome, as the report
            // would have held it.
            let lost_incarnation = match &row {
                Some(target)
                    if target
                        .quarantine_reason
                        .as_ref()
                        .is_some_and(|reason| reason != &awaiting)
                        && target.superseded_by_command_id.is_none()
                        && !resolved =>
                {
                    possibly_run_by_an_earlier_incarnation_in_tx(
                        &mut *conn,
                        &node_id,
                        &command_id,
                        tenant_id,
                    )
                    .await?
                }
                _ => false,
            };

            let (result, effect) = match row {
                None => (
                    DuplicateReplayResult::NotInInbox,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::NotFound,
                        detail: bounded_detail(
                            "no such command in that node's inbox in this tenant".to_owned(),
                        ),
                    },
                ),
                Some(target)
                    if target.superseded_by_command_id.is_some()
                        || resolved
                        || (target.quarantine_reason.as_deref() != Some(awaiting.as_str())
                            && !lost_incarnation) =>
                {
                    (
                        DuplicateReplayResult::NotAwaitingAuthorization,
                        AdministrativeOutcome::Refused {
                            code: AdministrativeRefusal::InvalidTransition,
                            detail: bounded_detail(
                                "the command is not dead-lettered for want of the \
                             possible-duplicate authorization"
                                    .to_owned(),
                            ),
                        },
                    )
                }
                Some(DuplicateReplayTarget {
                    thread_id,
                    reservation_id: original,
                    work_root_command_id: root,
                    mut payload,
                    authz_ref,
                    policy_digest,
                    ..
                }) => {
                    let root = root.as_deref().unwrap_or(&command_id);
                    if lost_incarnation {
                        if let Some(original) = original.as_deref() {
                            crate::budget::hold_for_unknown_outcome_in_tx(
                                &mut *conn,
                                original,
                                &tenant_id.to_string(),
                                None,
                                at,
                            )
                            .await?;
                        }
                    }
                    let ceiling_id: String = sqlx::query_scalar(
                        "SELECT ceiling_id FROM budget_ceilings \
                         WHERE thread_id = $1 AND tenant_id = $2",
                    )
                    .bind(&thread_id)
                    .bind(tenant_id.to_string())
                    .fetch_one(&mut *conn)
                    .await?;
                    match crate::budget::create_reservation_in_tx(
                        &mut *conn,
                        &ceiling_id,
                        &tenant_id.to_string(),
                        &thread_id,
                        &crate::threads::WORK_RESERVATION,
                        time::Duration::minutes(10),
                        at,
                    )
                    .await
                    {
                        Err(error) => {
                            let detail = error.to_string();
                            (
                                DuplicateReplayResult::BudgetDenied {
                                    detail: detail.clone(),
                                },
                                AdministrativeOutcome::Refused {
                                    code: AdministrativeRefusal::InvalidTransition,
                                    detail: bounded_detail(format!(
                                        "the ceiling has no room for the possible duplicate: \
                                         {detail}"
                                    )),
                                },
                            )
                        }
                        Ok(reservation) => {
                            let epoch: i64 = sqlx::query_scalar(
                                "SELECT revocation_epoch FROM tenants WHERE tenant_id = $1",
                            )
                            .bind(tenant_id.to_string())
                            .fetch_one(&mut *conn)
                            .await?;
                            let cursor =
                                crate::node_channel::next_cursor_in_tx(&mut *conn, &node_id)
                                    .await?;
                            let reference = serde_json::to_value(&reservation.reference)
                                .expect("a reservation reference serializes");
                            let retry_id: String = sqlx::query_scalar(
                                "SELECT 'work_retry_' || gen_random_uuid()::text",
                            )
                            .fetch_one(&mut *conn)
                            .await?;
                            // Leave the parent's payload unchanged: a delayed
                            // receipt naming it still settles its original hold.
                            // A new physical identity also works for old nodes
                            // without adding fields to their strict work format.
                            let fields = payload.as_object_mut().ok_or_else(|| {
                                GuardError::Storage(sqlx::Error::Protocol(
                                    "the stored work payload is not an object".to_owned(),
                                ))
                            })?;
                            fields.insert("allow_possible_duplicate".to_owned(), Value::Bool(true));
                            fields.insert("reservation".to_owned(), reference);
                            sqlx::query(
                                "INSERT INTO node_inbox \
                                   (node_id, cursor, command_id, tenant_id, thread_id, payload, \
                                    authz_ref, policy_digest, decided_at, revocation_epoch, \
                                    work_root_command_id) \
                                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
                            )
                            .bind(&node_id)
                            .bind(cursor)
                            .bind(&retry_id)
                            .bind(tenant_id.to_string())
                            .bind(&thread_id)
                            .bind(payload)
                            .bind(authz_ref)
                            .bind(policy_digest)
                            .bind(crate::db::encode_utc_timestamp(at)?)
                            .bind(epoch)
                            .bind(root)
                            .execute(&mut *conn)
                            .await?;
                            sqlx::query(
                                "UPDATE node_inbox SET superseded_by_command_id = $4 \
                                 WHERE node_id = $1 AND command_id = $2 AND tenant_id = $3",
                            )
                            .bind(&node_id)
                            .bind(&command_id)
                            .bind(tenant_id.to_string())
                            .bind(&retry_id)
                            .execute(&mut *conn)
                            .await?;
                            (
                                DuplicateReplayResult::Replayed {
                                    command_id: retry_id,
                                    reservation_id: reservation.reference.reservation_id,
                                },
                                AdministrativeOutcome::Applied {},
                            )
                        }
                    }
                }
            };

            record_inbox_effect(
                &mut *conn,
                &record_id,
                tenant_id,
                operation,
                Some(reason),
                effect,
                at,
            )
            .await?;
            Ok(InboxAdministration {
                record_id,
                effected_at: at,
                result,
            })
        })
    })
    .await
}

/// Could an EARLIER incarnation of this node have run this command?
///
/// 🔴 `SIGNOFF-REPAIR.11.52`. After a total machine loss the `outcome_unknown`
/// fact dies with the lost journal, so the node's own report, the one route to
/// the possible-duplicate replay, never arrives, and a plain replay re-ran the
/// lost machine's work as if it had never run (measured in the replacement
/// drill: the provider was invoked on both machines). The server cannot read the
/// lost journal, but it holds the fact that matters: the command was first
/// offered BEFORE the node's current incarnation began. Then an earlier
/// incarnation received it and may have run it, and only an authorized possible
/// duplicate may run it again. It is conservative on purpose: an earlier
/// incarnation that never dispatched looks the same from here, and the cost of
/// that is a reason and a reservation.
///
/// ⛔ An earlier draft also required that no result had come back. A mutant
/// dropping that clause survived every control, and reading why settled it: a
/// result that DID come back means the work certainly ran, so replaying it is a
/// certain re-run, the case a plain replay should allow least. The clause let a
/// plain replay through exactly there, so it is gone.
async fn possibly_run_by_an_earlier_incarnation_in_tx(
    conn: &mut sqlx::PgConnection,
    node_id: &str,
    command_id: &str,
    tenant_id: TenantId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM node_inbox i \
           WHERE i.node_id = $1 AND i.command_id = $2 AND i.tenant_id = $3 \
             AND i.offered_at IS NOT NULL \
             AND i.offered_at < (SELECT max(c.valid_from) FROM incarnations c \
                                  WHERE c.node_id = $1 AND c.valid_to IS NULL))",
    )
    .bind(node_id)
    .bind(command_id)
    .bind(tenant_id.to_string())
    .fetch_one(&mut *conn)
    .await
}

/// Plain replay calling-role refusals precede admission and carry no receipt.
#[derive(Debug)]
pub(crate) enum PlainReplayError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for PlainReplayError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for PlainReplayError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

/// Replay one dead-lettered inbox command while retaining the target and each
/// distinct acting-role identity/retirement scope Shared through final commit.
///
/// ⛔ Which decision facts a replay refreshes is NOT this leaf's to change —
/// `SIGNOFF-REPAIR.3.4` owns the cached-decision rebinding. The same two fields
/// are refreshed as before; only the transaction they are refreshed in, the
/// tenant binding, and the clock they read have changed.
pub(crate) async fn replay_command_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    node_id: &str,
    command_id: &str,
) -> Result<InboxAdministration<ReplayResult>, PlainReplayError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = match principal {
        // Preserve a Human's original direct Shared acquisition.
        GrantSubject::Human(_) => PrincipalRoute::default(),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                node_admin_limits(deadline)?,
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
            .await?
        }
    };
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| (*scope, GuardMode::Shared))
        .collect();
    let principal = principal.clone();
    let node_id = node_id.to_owned();
    let command_id = command_id.to_owned();
    transact_with_error(pool, &guards, node_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant_id).is_subset(&scopes)
            {
                return Err(PlainReplayError::BindingChanged);
            }
            if let GrantSubject::Role(role) = &principal {
                if role_retired(conn, &role.to_string()).await? {
                    return Err(PlainReplayError::Retired(*role));
                }
            }
            let at = tx.database_now_utc().await?;
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let record_id = admit_or_return!(conn, &principal, tenant_id, at, |reason| {
                ReplayResult::Denied { reason }
            });
            let operation = inbox_operation(&node_id, &command_id, false)?;

            let row: Option<(Option<time::OffsetDateTime>, Option<String>)> = sqlx::query_as(
                "SELECT quarantined_at, superseded_by_command_id FROM node_inbox \
                 WHERE node_id = $1 AND command_id = $2 AND tenant_id = $3 FOR UPDATE",
            )
            .bind(&node_id)
            .bind(&command_id)
            .bind(tenant_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;
            let row = row
                .map(|(quarantined_at, successor)| {
                    let quarantined_at = quarantined_at
                        .map(|at| crate::db::decode_utc_timestamp(at, "quarantined_at"))
                        .transpose()?;
                    Ok::<_, sqlx::Error>((quarantined_at, successor))
                })
                .transpose()?;

            let (result, effect) = match row {
                None => (
                    ReplayResult::NotInInbox,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::NotFound,
                        detail: bounded_detail(
                            "no such command in that node's inbox in this tenant".to_owned(),
                        ),
                    },
                ),
                // Only a DEAD-LETTERED command replays: quarantine is the
                // terminal the replay reverses, and a live command re-delivered
                // twice would double-dispatch.
                Some((_, Some(_))) => (
                    ReplayResult::Superseded,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidTransition,
                        detail: bounded_detail(
                            "a possible-duplicate retry superseded this command; use its new command id"
                                .to_owned(),
                        ),
                    },
                ),
                Some((None, None)) => (
                    ReplayResult::NotDeadLettered,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidTransition,
                        detail: bounded_detail(
                            "the command is not dead-lettered, so there is no quarantine to reverse"
                                .to_owned(),
                        ),
                    },
                ),
                Some((Some(_), None))
                    if possibly_run_by_an_earlier_incarnation_in_tx(
                        &mut *conn,
                        &node_id,
                        &command_id,
                        tenant_id,
                    )
                    .await? =>
                {
                    (
                        ReplayResult::PossibleDuplicate,
                        AdministrativeOutcome::Refused {
                            code: AdministrativeRefusal::InvalidTransition,
                            detail: bounded_detail(
                                "an earlier incarnation of this node received the command, so \
                                 it may already have run: only the possible-duplicate replay \
                                 re-runs it"
                                    .to_owned(),
                            ),
                        },
                    )
                }
                Some((Some(_), None)) => {
                    // The fresh admission decision (`.1.5.2` shape): the CURRENT
                    // revocation epoch, the decision clock restarted. Read under
                    // the same guard that fences the writer which advances it.
                    let epoch: i64 = sqlx::query_scalar(
                        "SELECT revocation_epoch FROM tenants WHERE tenant_id = $1",
                    )
                    .bind(tenant_id.to_string())
                    .fetch_one(&mut *conn)
                    .await?;
                    // The replayed row is numbered from the node's DURABLE
                    // high-water mark (`SIGNOFF-REPAIR.4.3.2`), above everything
                    // the node has acknowledged — pruned rows included — so the
                    // node's `cursor > N` replay offers it.
                    let cursor =
                        crate::node_channel::next_cursor_in_tx(&mut *conn, &node_id).await?;
                    sqlx::query(
                        "UPDATE node_inbox SET \
                           quarantined_at = NULL, \
                           quarantine_reason = NULL, \
                           decided_at = $4, \
                           revocation_epoch = $5, \
                           cursor = $6 \
                         WHERE node_id = $1 AND command_id = $2 AND tenant_id = $3",
                    )
                    .bind(&node_id)
                    .bind(&command_id)
                    .bind(tenant_id.to_string())
                    .bind(crate::db::encode_utc_timestamp(at)?)
                    .bind(epoch)
                    .bind(cursor)
                    .execute(&mut *conn)
                    .await?;
                    (ReplayResult::Replayed, AdministrativeOutcome::Applied {})
                }
            };

            record_inbox_effect(
                &mut *conn, &record_id, tenant_id, operation, None, effect, at,
            )
            .await?;
            Ok(InboxAdministration {
                record_id,
                effected_at: at,
                result,
            })
        })
    })
    .await
}

/// Prune calling-role refusals precede admission and carry no receipt.
#[derive(Debug)]
pub(crate) enum PruneError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for PruneError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for PruneError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

// PostgreSQL's finite timestamp floor is Julian day 0 at midnight UTC,
// Gregorian 4714-11-24 BC (astronomical year -4713). Compare UTC instants,
// independently of the session timezone. Native controls bind this boundary
// and the preceding microsecond through the public PostgreSQL driver.
const MIN_PRUNE_CUTOFF_UNIX_SECONDS: i64 = -210_866_803_200;
const UNSUPPORTED_PRUNE_WINDOW: &str = "min_age_seconds exceeds the supported retention window";

fn checked_prune_cutoff(
    at: UtcTimestamp,
    min_age_seconds: i64,
) -> Result<UtcTimestamp, &'static str> {
    let age = u64::try_from(min_age_seconds).map_err(|_| "min_age_seconds must be >= 0")?;
    at.checked_sub_duration(StdDuration::from_secs(age))
        .filter(|cutoff| cutoff.unix_seconds() >= MIN_PRUNE_CUTOFF_UNIX_SECONDS)
        .ok_or(UNSUPPORTED_PRUNE_WINDOW)
}

/// Prune eligible inbox rows older than a window, in ONE shared-guard
/// transaction.
///
/// Target and distinct caller scopes remain Shared through commit. Binding and
/// retirement are rechecked after waits before admission, within one total budget.
///
/// The §16.11 preservation rule is unchanged: a QUARANTINED row is never
/// deleted, because a dead-lettered row is acknowledged by definition and an
/// age-based sweep would otherwise destroy the quarantine evidence.
pub(crate) async fn prune_node_inbox_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    node_id: &str,
    min_age_seconds: i64,
) -> Result<InboxAdministration<PruneResult>, PruneError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = match principal {
        // Preserve a Human's original direct Shared acquisition.
        GrantSubject::Human(_) => PrincipalRoute::default(),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                node_admin_limits(deadline)?,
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
            .await?
        }
    };
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| (*scope, GuardMode::Shared))
        .collect();
    let principal = principal.clone();
    let node_id = node_id.to_owned();
    transact_with_error(pool, &guards, node_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant_id).is_subset(&scopes)
            {
                return Err(PruneError::BindingChanged);
            }
            if let GrantSubject::Role(role) = &principal {
                if role_retired(conn, &role.to_string()).await? {
                    return Err(PruneError::Retired(*role));
                }
            }
            let at = tx.database_now_utc().await?;
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let record_id = admit_or_return!(conn, &principal, tenant_id, at, |reason| {
                PruneResult::Denied { reason }
            });

            let cutoff = match checked_prune_cutoff(at, min_age_seconds) {
                Ok(cutoff) => cutoff,
                Err(detail) => {
                    return Ok(InboxAdministration {
                        record_id,
                        effected_at: at,
                        result: PruneResult::InvalidWindow(detail.to_owned()),
                    });
                }
            };
            let cutoff_sql = crate::db::encode_utc_timestamp(cutoff)?;
            let operation = AdministrativeOperation::NodeInboxPrune {
                node_id: AdministrativeTargetId::new(node_id.clone()).map_err(|error| {
                    GuardError::Storage(sqlx::Error::Protocol(format!(
                        "the prune target id is unusable: {error}"
                    )))
                })?,
            };

            // Every count is tenant-bound too: an operator's before/after receipt
            // must describe the inbox it is allowed to see, not the node's rows
            // in some other tenant.
            let before: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM node_inbox WHERE node_id = $1 AND tenant_id = $2",
            )
            .bind(&node_id)
            .bind(tenant_id.to_string())
            .fetch_one(&mut *conn)
            .await?;
            let deleted_delivered = sqlx::query(
                "DELETE FROM node_inbox \
                 WHERE node_id = $1 AND tenant_id = $2 \
                   AND acknowledged_at IS NOT NULL AND acknowledged_at <= $3 \
                   AND quarantined_at IS NULL",
            )
            .bind(&node_id)
            .bind(tenant_id.to_string())
            .bind(cutoff_sql)
            .execute(&mut *conn)
            .await?
            .rows_affected() as i64;

            // The SECOND class, and the reason it is a second statement rather
            // than an `OR` (`SIGNOFF-REPAIR.11.24.1.1.2.1.1`): it is aged by a
            // DIFFERENT clock, and the operator's receipt reports it separately.
            //
            // A row that reached §10.6's `expired` was never delivered, so it
            // carries no `acknowledged_at` and the delivered statement above can
            // never reach it — which is what left it permanently unprunable once
            // `.11.24.1.1.2.1` stopped the cursor ack writing a receipt it had
            // not earned. Its window is the ADMITTING GRANT'S OWN `expires_at`:
            // the exact instant the row entered the terminal, so `min_age_seconds`
            // measures time IN that state, which is what a retention window means.
            //
            // ⭐ `revoked` gained its own clock at `.11.24.1.1.2.1.1.1`
            // (`migrations/0077`) and is the third statement below. It is NOT
            // folded into this one: the two terminals are aged by two different
            // columns, and one statement measuring two clocks could not report
            // which class it removed.
            let deleted_expired = sqlx::query(
                "DELETE FROM node_inbox \
                 WHERE node_id = $1 AND tenant_id = $2 \
                   AND acknowledged_at IS NULL \
                   AND quarantined_at IS NULL \
                   AND EXISTS (SELECT 1 FROM authorization_records r \
                                 JOIN authority_grants g ON g.grant_id = r.grant_id \
                                WHERE r.record_id = node_inbox.authz_ref \
                                  AND g.status = 'active' \
                                  AND g.expires_at <= $3)",
            )
            .bind(&node_id)
            .bind(tenant_id.to_string())
            .bind(cutoff_sql)
            .execute(&mut *conn)
            .await?
            .rows_affected() as i64;

            // The THIRD class (`SIGNOFF-REPAIR.11.24.1.1.2.1.1.1`): a row whose
            // admitting grant was REVOKED, aged by the instant of that act.
            //
            // ⚠️ `g.revoked_at IS NOT NULL` is REDUNDANT today and is written out
            // on purpose, which is worth stating rather than leaving a reader to
            // wonder: `NULL <= $3` is already UNKNOWN, so three-valued logic
            // alone retains a row whose grant has no recoverable instant — a
            // revocation applied before `migrations/0058` existed to date it.
            // Measured, by deleting the clause and watching every arm stay green.
            // It stays because the guarantee is a RETENTION one, and a retention
            // guarantee that depends on the next editor remembering NULL
            // semantics is one clause away from deleting work nobody meant to.
            // The rule it states is the one that kept EVERY revoked row retained
            // before `migrations/0077`, now narrowed to the rows that genuinely
            // have no clock instead of applied to all of them.
            let deleted_revoked = sqlx::query(
                "DELETE FROM node_inbox \
                 WHERE node_id = $1 AND tenant_id = $2 \
                   AND acknowledged_at IS NULL \
                   AND quarantined_at IS NULL \
                   AND EXISTS (SELECT 1 FROM authorization_records r \
                                 JOIN authority_grants g ON g.grant_id = r.grant_id \
                                WHERE r.record_id = node_inbox.authz_ref \
                                  AND g.status <> 'active' \
                                  AND g.revoked_at IS NOT NULL \
                                  AND g.revoked_at <= $3)",
            )
            .bind(&node_id)
            .bind(tenant_id.to_string())
            .bind(cutoff_sql)
            .execute(&mut *conn)
            .await?
            .rows_affected() as i64;
            let deleted = deleted_delivered + deleted_expired + deleted_revoked;
            let after: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM node_inbox WHERE node_id = $1 AND tenant_id = $2",
            )
            .bind(&node_id)
            .bind(tenant_id.to_string())
            .fetch_one(&mut *conn)
            .await?;

            let (result, effect) = if deleted > 0 {
                (
                    PruneResult::Pruned {
                        deleted,
                        deleted_delivered,
                        deleted_expired,
                        deleted_revoked,
                        before,
                        after,
                        cutoff,
                    },
                    AdministrativeOutcome::Applied {},
                )
            } else {
                (
                    PruneResult::NothingToPrune {
                        before,
                        after,
                        cutoff,
                    },
                    AdministrativeOutcome::NoOp {
                        detail: bounded_detail(
                            "no delivered row, and no row whose authority expired or was \
                             revoked, was older than the window in this tenant"
                                .to_owned(),
                        ),
                    },
                )
            };

            record_inbox_effect(
                &mut *conn, &record_id, tenant_id, operation, None, effect, at,
            )
            .await?;
            Ok(InboxAdministration {
                record_id,
                effected_at: at,
                result,
            })
        })
    })
    .await
}

/// The per-command operation both quarantine and replay name.
fn inbox_operation(
    node_id: &str,
    command_id: &str,
    quarantine: bool,
) -> Result<AdministrativeOperation, GuardError> {
    let unusable = |error: reasonbraid_core::AdministrativeTextError| {
        GuardError::Storage(sqlx::Error::Protocol(format!(
            "the inbox target id is unusable: {error}"
        )))
    };
    let node_id = AdministrativeTargetId::new(node_id).map_err(unusable)?;
    let command_id = AdministrativeTargetId::new(command_id).map_err(unusable)?;
    Ok(if quarantine {
        AdministrativeOperation::NodeCommandQuarantine {
            node_id,
            command_id,
        }
    } else {
        AdministrativeOperation::NodeCommandReplay {
            node_id,
            command_id,
        }
    })
}

/// Write the administrative effect on the caller's guarded connection.
#[allow(clippy::too_many_arguments)]
async fn record_inbox_effect(
    conn: &mut sqlx::PgConnection,
    record_id: &str,
    tenant_id: TenantId,
    operation: AdministrativeOperation,
    submitted_reason: Option<AdministrativeReason>,
    outcome: AdministrativeOutcome,
    at: UtcTimestamp,
) -> Result<(), GuardError> {
    record_administrative_effect_in_tx(
        conn,
        &AdministrativeEffectRecord {
            record_id: record_id.parse().map_err(|_| {
                GuardError::Storage(sqlx::Error::Protocol(
                    "the admission this effect names is not a record id".into(),
                ))
            })?,
            tenant_id,
            operation,
            submitted_reason,
            outcome,
            effected_at: at,
        },
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod prune_window_tests {
    use super::*;

    #[test]
    fn cutoff_checks_ranges_and_preserves_the_finite_timestamp_edges() {
        let at = UtcTimestamp::from_unix_parts(0, 0).unwrap();
        let floor = UtcTimestamp::from_unix_parts(MIN_PRUNE_CUTOFF_UNIX_SECONDS, 0).unwrap();
        let age_to_floor = -MIN_PRUNE_CUTOFF_UNIX_SECONDS;
        assert_eq!(checked_prune_cutoff(at, 0), Ok(at));
        let one_minute_earlier = UtcTimestamp::from_unix_parts(-60, 0).unwrap();
        assert_eq!(checked_prune_cutoff(at, 60), Ok(one_minute_earlier));
        assert_eq!(checked_prune_cutoff(at, age_to_floor), Ok(floor));
        let microsecond = StdDuration::from_micros(1);
        assert_eq!(
            checked_prune_cutoff(at.checked_add_duration(microsecond).unwrap(), age_to_floor),
            Ok(floor.checked_add_duration(microsecond).unwrap())
        );
        for (instant, age) in [
            (at.checked_sub_duration(microsecond).unwrap(), age_to_floor),
            (at, age_to_floor + 1),
            (at, i64::MAX / 1_000),
            (at, i64::MAX),
        ] {
            assert_eq!(
                checked_prune_cutoff(instant, age),
                Err(UNSUPPORTED_PRUNE_WINDOW)
            );
        }
        assert_eq!(
            checked_prune_cutoff(at, -1),
            Err("min_age_seconds must be >= 0")
        );
        // The HTTP handler uses this formatter after committing the prune.
        let formatted = floor.to_rfc3339();
        assert_eq!(formatted, "-4713-11-24T00:00:00+00:00");
        assert_eq!(formatted.parse::<UtcTimestamp>(), Ok(floor));
    }
}
