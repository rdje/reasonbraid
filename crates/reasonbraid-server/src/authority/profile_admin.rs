//! Profile and card administration as ONE guarded transaction per verb
//! (`SIGNOFF-REPAIR.3.3.4.11`).
//!
//! The parent's census found this family's tenant predicates already correct —
//! unlike `.10`'s, where four of five mutations addressed targets nobody had
//! shown belonged to the caller. What was missing here is the transaction and the
//! evidence. `.11.1` gave the profile writer an `_in_tx` form and an anchor that
//! serializes its writers; this module puts the two ADMITTED routes on it,
//! starting with the owner's capability attestation.
//!
//! # Why this one takes a SHARED guard
//!
//! Derived, not inherited. `.10.2` took the exclusive guard because it advances
//! the tenant's revocation epoch and is therefore a revocation in the sense the
//! guard contract means. Neither reason holds here:
//!
//! - an attestation writes no authority and advances no revocation epoch, so
//!   nothing caches a decision that it invalidates;
//! - there is no classify-then-write over a row that may not exist. The role's
//!   profile anchor either exists — in which case `FOR UPDATE` makes the
//!   read-modify-write exact at the granularity that actually conflicts — or it
//!   does not, and then there is no profile and no mutation to be exact about.
//!
//! What the guard must do is fence the whole request against an authority
//! change, and shared mode does that, because a revocation takes the guard
//! exclusively.
//!
//! ⚠️ The superseded route admitted through `authorize_guarded`, which also takes
//! the SHARED guard. So the mode does not change in this repair, and — as
//! `docs/knowledge/proving-a-race-is-closed.md` records — no lock-holding fixture
//! discriminates it in either mode. The properties that changed are atomicity and
//! the lost update; those are what the controls assert.
//!
//! Self-declarations also retain Shared caller scopes to order with retirement;
//! identity-only writes need no administrative grant or admission receipt.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration as StdDuration, Instant},
};

use reasonbraid_core::{
    actor_handle_for_subject, AdministrativeEffectRecord, AdministrativeOperation,
    AdministrativeOutcome, AdministrativeRefusal, AdministrativeTargetId, AgentRoleId, GrantAction,
    GrantSubject, ResourceTarget, TenantId,
};

use super::effects::{bounded_detail, record_administrative_effect_in_tx};
use super::principal::{principal_route, PrincipalRoute};
use super::transaction::{
    transact_with_error, transact_with_limits, GuardError, GuardMode, Limits,
};
use super::{authorize_in_tx, role_retired, AuthorityTransactionError, CommandAuthz};

/// Calling-role refusals precede admission and carry no authorization receipt.
#[derive(Debug)]
pub(crate) enum ProfileAdminError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for ProfileAdminError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for ProfileAdminError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

/// Principal routing and the final write share the existing operation ceiling.
pub(crate) fn profile_admin_limits(deadline: Instant) -> Result<Limits, GuardError> {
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

/// Discover only coordination IDs; authorization remains in the final transaction.
pub(crate) async fn profile_principal_route(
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
                profile_admin_limits(deadline)?,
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

/// Recheck the route and liveness under every retained coordination scope.
pub(crate) async fn require_profile_principal(
    conn: &mut sqlx::PgConnection,
    principal: &GrantSubject,
    tenant_id: TenantId,
    initial: &PrincipalRoute,
    scopes: &BTreeSet<TenantId>,
) -> Result<(), ProfileAdminError> {
    let current = principal_route(conn, principal).await?;
    if current.enrollment != initial.enrollment || !current.scopes(tenant_id).is_subset(scopes) {
        return Err(ProfileAdminError::BindingChanged);
    }
    if let GrantSubject::Role(role) = principal {
        if role_retired(conn, &role.to_string()).await? {
            return Err(ProfileAdminError::Retired(*role));
        }
    }
    Ok(())
}

/// What the one transaction decided. Every variant COMMITTED; the caller maps it
/// to a status code and must not infer that a non-`Attested` result rolled the
/// admission back.
#[derive(Debug, Clone)]
pub enum AttestResult {
    Attested(Box<crate::profiles::CurrentProfile>),
    /// No profile for the role, or no capability by that taxonomy id in it. ONE
    /// answer for both, exactly as the superseded route gave — the record below
    /// is where they stop being the same fact.
    NoSuchClaim,
    /// The caller was refused by the authority evaluated inside the guard.
    Denied {
        reason: String,
    },
}

/// One admitted attestation attempt and what it did.
#[derive(Debug, Clone)]
pub struct Attestation {
    /// The admission this request committed; also the effect record's id.
    pub record_id: String,
    pub result: AttestResult,
}

/// Admit, upgrade the claim and record in ONE shared-guard transaction.
///
/// `tenant_id` is the ROLE's tenant, resolved by the caller so the guard set can
/// be declared before the transaction opens; it is re-read inside, under the
/// guard, and a role that no longer resolves to it is the same `NoSuchClaim`
/// answer as a missing profile.
/// Distinct acting-role scopes stay Shared through commit; binding and retirement
/// are rechecked after waits and before admission.
pub(crate) async fn attest_capability_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    role_id: &str,
    taxonomy_id: &str,
    evidence_ref: &str,
) -> Result<Attestation, ProfileAdminError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = profile_principal_route(pool, principal, tenant_id, deadline).await?;
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| (*scope, GuardMode::Shared))
        .collect();
    let principal = principal.clone();
    let role_id = role_id.to_owned();
    let taxonomy_id = taxonomy_id.to_owned();
    let evidence_ref = evidence_ref.to_owned();
    transact_with_error(pool, &guards, profile_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            require_profile_principal(conn, &principal, tenant_id, &initial_principal, &scopes)
                .await?;
            // Database time AFTER the guard wait: authority that ended while this
            // request queued must be evaluated as ended, and the version this
            // writes is stamped with the instant it was actually written rather
            // than one read before the wait.
            let at = tx.database_now().await?;
            let conn = tx.connection(tenant_id, GuardMode::Shared)?;
            let authz = CommandAuthz {
                actor: actor_handle_for_subject(&principal),
                principal: principal.clone(),
                delegation: None,
                action: GrantAction::TenantAdmin,
                target: ResourceTarget::Tenant { tenant_id },
            };
            let record_id = match authorize_in_tx(&mut *conn, &authz, at.into()).await? {
                super::AuthorizationOutcome::Allowed { record_id, .. } => record_id,
                super::AuthorizationOutcome::Denied { record_id, reason } => {
                    // The denial record IS the evidence. No operation existed, so
                    // there is no final effect to describe.
                    return Ok(Attestation {
                        record_id,
                        result: AttestResult::Denied { reason },
                    });
                }
            };

            // The role must still belong to the tenant this request was admitted
            // against. The caller resolved it on the pool to choose the guard
            // key; that read is outside the transaction by necessity, so it is
            // re-taken here, where the answer is the one the mutation will use.
            let still_here: Option<String> =
                sqlx::query_scalar("SELECT tenant_id FROM agent_roles WHERE role_id = $1")
                    .bind(&role_id)
                    .fetch_optional(&mut *conn)
                    .await?;

            // The read-modify-write happens under the role's OWN anchor lock, so
            // two administrators attesting two different capabilities of one role
            // no longer each write a profile carrying only their own upgrade.
            // An absent anchor means no profile at all — `.11.1`'s writer always
            // creates the anchor before any version row — so this decides the
            // `NoSuchClaim` answer without creating anything.
            let anchored = match still_here {
                Some(tenant) if tenant == tenant_id.to_string() => {
                    crate::profiles::lock_existing_profile_anchor_in_tx(&mut *conn, &role_id)
                        .await?
                }
                _ => None,
            };
            let upgraded = match anchored {
                Some(_) => {
                    crate::profiles::attest_capability_in_tx(
                        &mut *conn,
                        &role_id,
                        &actor_handle_for_subject(&principal).to_string(),
                        &taxonomy_id,
                        &evidence_ref,
                        at,
                    )
                    .await?
                }
                None => None,
            };

            let (result, outcome) = match upgraded {
                Some(written) => (
                    AttestResult::Attested(Box::new(written)),
                    AdministrativeOutcome::Applied {},
                ),
                None => (
                    AttestResult::NoSuchClaim,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::NotFound,
                        detail: bounded_detail(
                            "no profile for that role, or no capability by that taxonomy id in it"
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
                    operation: AdministrativeOperation::CapabilityClaimAttest {
                        role_id: role_id.parse::<AgentRoleId>().map_err(|error| {
                            GuardError::Storage(sqlx::Error::Protocol(format!(
                                "the attestation target is not a role id: {error}"
                            )))
                        })?,
                        taxonomy_id: AdministrativeTargetId::new(taxonomy_id.clone()).map_err(
                            |error| {
                                GuardError::Storage(sqlx::Error::Protocol(format!(
                                    "the attested taxonomy id is unusable: {error}"
                                )))
                            },
                        )?,
                    },
                    // The wire body carries no reason, so there is none to record.
                    // Requiring one would be a wire change this leaf was not asked
                    // to invent; the evidence reference rides the claim itself.
                    submitted_reason: None,
                    outcome,
                    effected_at: at.into(),
                },
            )
            .await?;

            Ok(Attestation { record_id, result })
        })
    })
    .await
}

// ── Atomic card import (`SIGNOFF-REPAIR.3.3.4.11.3`) ─────────────────────────
//
// # Why THIS one takes the exclusive guard
//
// Derived, and it lands the other way from the attestation above. The import
// ISSUES a grant, and `SIGNOFF-REPAIR.3.3.4.3.2` established that authority
// issuance takes the exclusive mode — `create_grant_in_guard` asserts that scope
// on the connection it is handed, so an import running under a shared guard
// could not create its grant at all. The parent leaf anticipated this in its own
// Owns line: "Authority selection and exclusive issuance guard belong to the same
// import transaction."
//
// # What the superseded shape left behind
//
// It committed the grant, the `agent_roles` row, the per-principal quota row, the
// enrollment row and the cross-domain receipt as one transaction, and then wrote
// the profile ON THE POOL. A failure there answered `500` with an imported role,
// its grant, its quota and its receipt already durable and NO profile behind
// them — an identity the directory cannot describe, created by a request that
// told the caller it had failed. It also read its admission, its active boundary
// and its effective agreement outside the transaction that used them, so a
// boundary revoked in between produced a grant checked against authority that had
// already ended.
//
// ⭐ What moving the agreement read inside buys, stated exactly because it is
// smaller than it looks: ONE consistent snapshot with the writes that depend on
// it. When this was written it bought NOTHING MORE — the three direction verbs
// took no guard at all, so no guard set here could fence them. `.3.3.4.12` then
// put each verb under its own tenant's EXCLUSIVE guard and `.3.3.4.12.1` made
// this import declare BOTH tenants' keys in one predeclared sorted set, so the
// import IS now fenced by a revocation from either side. ⛔ The superseded
// sentence stood here for two leaves after it stopped being true, and in the
// book as well — `SIGNOFF-REPAIR.3.3.4.12.2` is why it says so rather than
// simply being replaced.

use reasonbraid_core::{AuthorityGrant, HumanPrincipalId};

use super::GrantCreateError;

/// The context the imported role's grant refusal is phrased with. It is an
/// established wire string — `cards.rs` asserts the response starts with it — so
/// it lives in one place and both the response and the effect record use it.
const GRANT_REFUSAL_CONTEXT: &str = "the imported role's grant exceeds the importing boundary";

/// What the one transaction decided. Every variant COMMITTED, so the caller must
/// not infer that a non-`Imported` result rolled the admission back — though it
/// did roll back every row the import had provisionally written.
#[derive(Debug)]
pub enum CardImportResult {
    Imported {
        role_id: String,
        /// The node the identity's work runs on under the `origin` binding;
        /// `None` for `local` (`SIGNOFF-REPAIR.5.3.5.3.1`).
        executes_on: Option<String>,
    },
    /// The `origin` binding was asked for and the origin role has no enrolled
    /// node in this deployment to bind (`SIGNOFF-REPAIR.5.3.5.3.1`).
    NoOriginNode { origin_role: String },
    /// A pure rung refused: the schema version, or a digest that does not
    /// re-derive from the card's own bytes.
    CardRefused(String),
    /// The allowlist rung: no EFFECTIVE recruitment agreement with the origin.
    /// ⚠️ This is the one post-admission refusal in the fourteen administrative
    /// operations that answers `unauthorized` — it refuses an admitted tenant
    /// administrator over a fact about two tenants rather than about their grant
    /// (`SIGNOFF-REPAIR.3.3.4.7.4`).
    NoAgreement { origin_tenant: String },
    /// The importing tenant has no active enrollment boundary to issue under.
    NoActiveBoundary,
    /// The importing tenant already holds an identity under the card's display
    /// label — a card from a DIFFERENT origin that happens to share a label
    /// (`SIGNOFF-REPAIR.3.3.4.11.5`). A repeat of the same origin never reaches
    /// this: it is [`Self::Replayed`], decided before the label is touched
    /// (`SIGNOFF-REPAIR.5.3.2`).
    LabelTaken { label: String },
    /// The origin role is already imported into this tenant: the import is a
    /// REPLAY naming the local role it landed as and the digest of the card on
    /// file (`SIGNOFF-REPAIR.5.3.2`) — the enrolment route's answer to a repeat.
    /// Nothing is written. A card that differs from the one on file does not
    /// refresh the local profile; the digest on file says so.
    Replayed {
        role_id: String,
        digest_on_file: String,
    },
    /// The imported role's grant exceeds the importing boundary, or that boundary
    /// is absent or outside its live window at the guarded evaluation.
    GrantRefused(String),
    /// The caller was refused by the authority evaluated inside the guard.
    Denied { reason: String },
}

/// One admitted import attempt and what it did.
#[derive(Debug)]
pub struct CardImport {
    /// The admission this request committed; also the effect record's id when
    /// this result recorded one.
    pub record_id: String,
    pub result: CardImportResult,
}

/// Admit, verify every rung, create the whole local identity and record — in ONE
/// exclusive-guard transaction.
///
/// `card_digest` is the digest the server RE-DERIVED from the caller's card, not
/// the one the caller presented, and the difference matters on exactly one path:
/// when the digest rung refuses, the presented string is by definition not a
/// digest of this card, while the re-derived one still names the card the request
/// actually carried. It is also always a usable administrative target id, which a
/// caller-supplied string is not.
pub(crate) async fn import_card_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    card: &crate::cards::AgentCard,
    presented_digest: &str,
    card_digest: &str,
    execution: crate::cards::CardExecution,
) -> Result<CardImport, ProfileAdminError> {
    let deadline = Instant::now() + StdDuration::from_secs(15);
    let initial_principal = profile_principal_route(pool, principal, tenant_id, deadline).await?;
    let principal = principal.clone();
    let card = card.clone();
    let presented_digest = presented_digest.to_owned();
    let card_digest = card_digest.to_owned();
    // ⛔ The ORIGIN tenant is declared alongside the importing one
    // (`SIGNOFF-REPAIR.3.3.4.12.1`), because this transaction READS the origin's
    // federation agreement row and the guard contract says to declare every
    // tenant whose domain state is used. The runner sorts the set, which is what
    // prevents lock inversion — a second `acquire_in_tx` call could not, and a
    // later upgrade is not available by design.
    //
    // Shared for the origin: this reads its agreement and mutates nothing of
    // its, and a direction revocation takes that key EXCLUSIVELY
    // (`SIGNOFF-REPAIR.3.3.4.12`), so shared is what gets fenced by it.
    //
    // An origin id that does not parse as a tenant id declares no second key:
    // there is no such tenant, so there is no state to order against, and the
    // allowlist rung refuses inside the transaction exactly as it always has.
    // Parsing happens here, before the transaction, so it must not become a
    // refusal of its own — that would move a card check ahead of the admission.
    let mut modes = BTreeMap::from([(tenant_id, GuardMode::Exclusive)]);
    if let Ok(origin) = card.origin_tenant_id.parse::<TenantId>() {
        modes.entry(origin).or_insert(GuardMode::Shared);
    }
    for scope in initial_principal.scopes(tenant_id) {
        modes.entry(scope).or_insert(GuardMode::Shared);
    }
    let scopes: BTreeSet<_> = modes.keys().copied().collect();
    let guards: Vec<_> = modes.into_iter().collect();
    transact_with_error(pool, &guards, profile_admin_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
            require_profile_principal(conn, &principal, tenant_id, &initial_principal, &scopes)
                .await?;
            let at = tx.database_now().await?;
            let authz = CommandAuthz {
                actor: actor_handle_for_subject(&principal),
                principal: principal.clone(),
                delegation: None,
                action: GrantAction::TenantAdmin,
                target: ResourceTarget::Tenant { tenant_id },
            };
            let record_id = {
                let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
                match authorize_in_tx(&mut *conn, &authz, at.into()).await? {
                    super::AuthorizationOutcome::Allowed { record_id, .. } => record_id,
                    super::AuthorizationOutcome::Denied { record_id, reason } => {
                        return Ok(CardImport {
                            record_id,
                            result: CardImportResult::Denied { reason },
                        });
                    }
                }
            };

            let outcome = import_after_admission(
                tx,
                tenant_id,
                Submitted {
                    card: &card,
                    presented_digest: &presented_digest,
                    execution,
                },
                at,
                &principal,
                &record_id,
            )
            .await?;
            let effect = match &outcome {
                CardImportResult::Imported { .. } => AdministrativeOutcome::Applied {},
                CardImportResult::Replayed { role_id, .. } => AdministrativeOutcome::NoOp {
                    detail: bounded_detail(format!(
                        "the origin role is already imported as `{role_id}`"
                    )),
                },
                CardImportResult::NoAgreement { origin_tenant } => AdministrativeOutcome::Refused {
                    code: AdministrativeRefusal::Unauthorized,
                    detail: bounded_detail(format!(
                        "no effective federation agreement with the origin tenant \
                             `{origin_tenant}`"
                    )),
                },
                CardImportResult::CardRefused(detail) | CardImportResult::GrantRefused(detail) => {
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::InvalidCommand,
                        detail: bounded_detail(detail.clone()),
                    }
                }
                CardImportResult::NoOriginNode { origin_role } => AdministrativeOutcome::Refused {
                    code: AdministrativeRefusal::InvalidCommand,
                    detail: bounded_detail(format!(
                        "the origin role `{origin_role}` has no enrolled node in this deployment"
                    )),
                },
                CardImportResult::NoActiveBoundary => AdministrativeOutcome::Refused {
                    code: AdministrativeRefusal::InvalidCommand,
                    detail: bounded_detail(
                        "the tenant has no active enrollment boundary".to_owned(),
                    ),
                },
                CardImportResult::LabelTaken { label } => AdministrativeOutcome::Refused {
                    code: AdministrativeRefusal::InvalidCommand,
                    detail: bounded_detail(format!(
                        "the importing tenant already holds an identity labelled `{label}`"
                    )),
                },
                CardImportResult::Denied { .. } => unreachable!("the denial returned above"),
            };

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
                    operation: AdministrativeOperation::ProfileCardImport {
                        card_digest: AdministrativeTargetId::new(card_digest.clone()).map_err(
                            |error| {
                                GuardError::Storage(sqlx::Error::Protocol(format!(
                                    "the imported card's digest is unusable as a target: {error}"
                                )))
                            },
                        )?,
                    },
                    // The wire body carries no reason, so there is none to record.
                    submitted_reason: None,
                    outcome: effect,
                    effected_at: at.into(),
                },
            )
            .await?;

            Ok(CardImport {
                record_id,
                result: outcome,
            })
        })
    })
    .await
}

/// What the caller submitted: the card, the digest it presented for it, and
/// where the imported identity's work runs.
struct Submitted<'a> {
    card: &'a crate::cards::AgentCard,
    presented_digest: &'a str,
    execution: crate::cards::CardExecution,
}

/// The four rungs and the whole local identity, on the already-admitted
/// transaction. Every refusal returns a VALUE so the effect record can describe
/// it and commit beside it; only a storage failure returns an error, which rolls
/// the admission and every provisional row back together.
async fn import_after_admission(
    tx: &mut super::TenantTransaction<'_>,
    tenant_id: TenantId,
    submitted: Submitted<'_>,
    at: chrono::DateTime<chrono::Utc>,
    principal: &GrantSubject,
    record_id: &str,
) -> Result<CardImportResult, GuardError> {
    let Submitted {
        card,
        presented_digest,
        execution,
    } = submitted;
    // The pure rungs stay where the superseded route had them — AFTER the
    // admission. Moving them earlier would have been a wire change in the one
    // direction that matters: a caller who is not this tenant's administrator
    // would learn their card is malformed instead of being refused.
    if let Err(error) = crate::cards::verify_pure_rungs(card, presented_digest) {
        return Ok(match error {
            crate::cards::CardError::Storage(error) => return Err(GuardError::Storage(error)),
            other => CardImportResult::CardRefused(other.to_string()),
        });
    }
    // The availability formats are a pure rung too
    // (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2`): a card whose block the wake
    // evaluator could not read is refused here, exactly as the profile write
    // refuses it, so an imported role is never held by a value nobody can
    // rewrite from this tenant.
    if let Some(availability) = &card.profile.availability {
        if let Err(error) = crate::wake::validate(availability) {
            return Ok(CardImportResult::CardRefused(error.to_string()));
        }
    }

    let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
    let importing = tenant_id.to_string();
    if !crate::federation::has_effective_recruitment_agreement_in_tx(
        &mut *conn,
        &importing,
        &card.origin_tenant_id,
    )
    .await?
    {
        return Ok(CardImportResult::NoAgreement {
            origin_tenant: card.origin_tenant_id.clone(),
        });
    }
    // The replay key (`SIGNOFF-REPAIR.5.3.2`): an import is identified by its
    // ORIGIN, never by the card's label. Read under the importing tenant's
    // exclusive guard, which serializes this tenant's imports, so this read and
    // the provenance write below cannot interleave with another import of the
    // same origin; `card_imports`' UNIQUE key is the backstop, not the detector.
    // After the allowlist rung, so a revoked agreement refuses the replay too:
    // no agreement, no cross-domain answer (ADR-026).
    let on_file: Option<(String, String)> = sqlx::query_as(
        "SELECT role_id, card_digest FROM card_imports \
         WHERE tenant_id = $1 AND origin_tenant_id = $2 AND origin_role_id = $3",
    )
    .bind(&importing)
    .bind(&card.origin_tenant_id)
    .bind(&card.origin_role_id)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some((role_id, digest_on_file)) = on_file {
        return Ok(CardImportResult::Replayed {
            role_id,
            digest_on_file,
        });
    }

    // The `origin` binding (`SIGNOFF-REPAIR.5.3.5.3.1`): the node the origin
    // role's LATEST incarnation runs on — the §8.1 binding fact (DOC-0139) —
    // enrolled in the origin tenant. Read under the origin's shared guard, which
    // this transaction already declares. A suspended node binds (suspension is a
    // presence fact every eligibility read refuses); a missing one does not,
    // because a binding to no machine would be an identity that runs nowhere.
    let executes_on = match execution {
        crate::cards::CardExecution::Local => None,
        crate::cards::CardExecution::Origin => {
            let node: Option<String> = sqlx::query_scalar(
                "SELECT i.node_id FROM incarnations i \
                 JOIN nodes n ON n.node_id = i.node_id AND n.tenant_id = i.tenant_id \
                 WHERE i.role_id = $1 AND i.tenant_id = $2 \
                 ORDER BY i.valid_from DESC NULLS LAST LIMIT 1",
            )
            .bind(&card.origin_role_id)
            .bind(&card.origin_tenant_id)
            .fetch_optional(&mut *conn)
            .await?;
            match node {
                Some(node) => Some(node),
                None => {
                    return Ok(CardImportResult::NoOriginNode {
                        origin_role: card.origin_role_id.clone(),
                    })
                }
            }
        }
    };

    let Some(boundary) = super::load_active_boundary_in_guard(tx, tenant_id).await? else {
        return Ok(CardImportResult::NoActiveBoundary);
    };

    let role = GrantSubject::Role(reasonbraid_core::AgentRoleId::new());
    let role_id = role.id_string();
    // The grant's issuer is the administrator whose admission this import runs
    // under (`SIGNOFF-REPAIR.5.3.3`). Until this line the import minted a fresh
    // `HumanPrincipalId` — an id naming no principal — as enrolment does for a
    // role's dev grant; but enrolment is un-admitted by design (DOC-0141) and
    // this import is admitted under `tenant_admin`, so the real issuer is in
    // hand. A role admitted as the tenant's administrator has no human id to
    // give, and there the enrolment limitation stands: a fresh handle, which is
    // not an authenticated issuer identity.
    let issuer = match principal {
        GrantSubject::Human(human) => *human,
        GrantSubject::Role(_) => HumanPrincipalId::new(),
    };
    let grant: AuthorityGrant = crate::api::dev_grant(
        &boundary,
        issuer,
        role.clone(),
        vec![
            GrantAction::ThreadContribute,
            GrantAction::ThreadInvitationRespond,
        ],
        // An imported role's grant carries neither the auto action nor any
        // bound nor any condition (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.3.1`): a
        // card carries a profile, never authority, so there is nothing to carry.
        None,
        None,
        None,
        None,
    );
    if let Err(error) = super::create_grant_in_guard(tx, &grant).await {
        // The refusal's wording comes from the SAME renderer the HTTP surface
        // uses, so the response and the effect record describing it are the same
        // string. A storage or transaction failure is not a refusal of an
        // admitted operation — it rolls the whole import back.
        return match super::grant_refusal_message(&error, GRANT_REFUSAL_CONTEXT) {
            Some(message) => Ok(CardImportResult::GrantRefused(message)),
            None => Err(match error {
                GrantCreateError::Transaction(error) => error,
                GrantCreateError::Storage(error) => GuardError::Storage(error),
                unrendered => GuardError::Storage(sqlx::Error::Protocol(format!(
                    "an unrendered grant refusal reached the import: {unrendered}"
                ))),
            }),
        };
    }

    let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
    // ⛔ `ON CONFLICT … DO NOTHING RETURNING` on BOTH identity inserts, and not as
    // a defensive habit: `agent_roles` carries `UNIQUE (tenant_id, name)` and
    // `enrollments` carries `UNIQUE (tenant_id, kind, name)`, while the import
    // writes the CARD's `display_label` into both. Letting either raise aborts
    // this transaction — which now also carries the admission and the effect
    // record — so the refusal could not be recorded at all
    // (`docs/knowledge/a-raised-constraint-cannot-be-a-recorded-refusal.md`).
    // Zero rows returned IS the refusal, with no abort
    // (`SIGNOFF-REPAIR.3.3.4.11.5`).
    let claimed: Option<String> = sqlx::query_scalar(
        "INSERT INTO agent_roles (role_id, tenant_id, name) VALUES ($1, $2, $3) \
         ON CONFLICT (tenant_id, name) DO NOTHING RETURNING role_id",
    )
    .bind(&role_id)
    .bind(&importing)
    .bind(&card.profile.display_label)
    .fetch_optional(&mut *conn)
    .await?;
    if claimed.is_none() {
        return Ok(CardImportResult::LabelTaken {
            label: card.profile.display_label.clone(),
        });
    }
    // The identity row implies its quota row (the fail-closed write gate, `.3.5.1`).
    crate::quota::insert_principal_default_in_tx(&mut *conn, &importing, &role_id).await?;
    // And its initiation bound (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.1`): an imported
    // role may hold `thread:create:auto` like any other, and that surface checks
    // the `initiator` scope fail-closed.
    crate::quota::insert_initiator_default_in_tx(&mut *conn, &importing, &role_id).await?;
    let enrolled: Option<String> = sqlx::query_scalar(
        "INSERT INTO enrollments (principal_id, tenant_id, kind, name) \
         VALUES ($1, $2, 'role', $3) \
         ON CONFLICT (tenant_id, kind, name) DO NOTHING RETURNING principal_id",
    )
    .bind(&role_id)
    .bind(&importing)
    .bind(&card.profile.display_label)
    .fetch_optional(&mut *conn)
    .await?;
    if enrolled.is_none() {
        // Reachable only if `agent_roles` and `enrollments` have diverged for this
        // tenant and label. The same refusal rather than a second vocabulary: from
        // the caller's side the label is taken either way.
        return Ok(CardImportResult::LabelTaken {
            label: card.profile.display_label.clone(),
        });
    }
    // The provenance record (`SIGNOFF-REPAIR.5.3.2`): the origin pair, the
    // digest that landed, the admission, the time. A conflict here would be a
    // provenance row that appeared under this tenant's exclusive guard, which
    // the guard makes impossible; it is a storage failure that rolls the whole
    // import back, not a second refusal vocabulary.
    let recorded: Option<String> = sqlx::query_scalar(
        "INSERT INTO card_imports \
         (role_id, tenant_id, origin_tenant_id, origin_role_id, card_digest, record_id, \
          imported_at, executes_on) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         ON CONFLICT DO NOTHING RETURNING role_id",
    )
    .bind(&role_id)
    .bind(&importing)
    .bind(&card.origin_tenant_id)
    .bind(&card.origin_role_id)
    .bind(presented_digest)
    .bind(record_id)
    .bind(at)
    .bind(&executes_on)
    .fetch_optional(&mut *conn)
    .await?;
    if recorded.is_none() {
        return Err(GuardError::Storage(sqlx::Error::Protocol(
            "a provenance row for this origin appeared under the importing tenant's exclusive guard"
                .into(),
        )));
    }
    // The cross-domain receipt (`.1.4`, ADR-026): the remote reference is the
    // card's digest as the CALLER presented it, and the local reference is the
    // fresh role. The receipt CROSS-REFERENCES; it never merges the chains.
    // ⚠️ The origin keeps no record of the cards it mints, so the digest names
    // this card and nothing the origin can look up (`SIGNOFF-REPAIR.11.45`).
    crate::receipts::record_in_tx(
        &mut *conn,
        &importing,
        &card.origin_tenant_id,
        crate::receipts::KIND_CARD_IMPORT,
        presented_digest,
        &role_id,
    )
    .await?;
    // 🔴 THE repair: the profile is written in THIS transaction. The superseded
    // route committed everything above and then wrote the profile on the pool, so
    // a failure here left an imported role with a grant, a quota and a receipt and
    // no profile at all.
    //
    // 🔴 `SIGNOFF-REPAIR.11.45`: AN IMPORT CANNOT ATTEST. A role's own profile
    // write may declare only `self_asserted` (§10.1: the provenance is shown,
    // never self-granted), and this wrote the card's claims verbatim. A card is
    // authenticated by nothing but a digest of its own bytes, which whoever
    // assembles it computes, so an administrator under an agreement landed
    // `certified` claims no certifier issued, and `matching` ranks by that level
    // (measured: a forged card's claim read `certified`). Every imported claim
    // lands `self_asserted`; this tenant's owner can attest it here as for any
    // role of its own.
    let mut profile = card.profile.clone();
    for claim in &mut profile.capabilities {
        claim.confidence = crate::profiles::ClaimConfidence::SelfAsserted;
    }
    crate::profiles::write_profile_in_tx(&mut *conn, &role_id, &role_id, &profile, at).await?;

    Ok(CardImportResult::Imported {
        role_id,
        executes_on,
    })
}
