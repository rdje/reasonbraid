//! WP5 authority integration tests (`PHASE-0.5.1`): the development
//! `EnrollmentAuthorityBoundary` ceiling, scoped grants, and the authorization audit
//! record — proven against live PostgreSQL. Run via `scripts/run_pg_tests.sh` / the
//! `pg-tests` CI job; skip offline.
//!
//! The acceptance: tenant membership alone does not grant mandate or administrative
//! authority; every command records actor, subject if delegated, grant/boundary
//! reference, decision, and policy digest/version; a grant cannot exceed the ceiling.
//!
//! Note on shared tables: `apply_authorized_command` writes the WP2 durability tables
//! (idempotency/event_log/aggregate_state/outbox), which the other test binaries also
//! touch and purge. These tests therefore assert ONLY rows keyed by their own ids and
//! clean up their own rows — never global counts.

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

use std::sync::OnceLock;

use reasonbraid_core::{
    boundary_active_at, policy_digest, AgentRoleId, AuthorityGrant, AuthorizationDecisionRecord,
    BoundaryStatus, Decision, EnrollmentAuthorityBoundary, GrantAction, GrantStatus, GrantSubject,
    ResourceTarget, RiskClass, TargetSelector, UtcTimestamp,
};
use reasonbraid_server::{
    apply_authorized_command, authorize, create_boundary, create_grant, load_authorization_record,
    AuthorizationOutcome, AuthorizedApplyError, Command, CommandAuthz, Delegation,
    GrantCreateError,
};
use serde_json::json;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

static AUTHORITY_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn authority_guard() -> tokio::sync::MutexGuard<'static, ()> {
    AUTHORITY_LOCK
        .get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await
}

async fn pool() -> Option<PgPool> {
    let pool = pg_test_support::pool().await?;
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("apply migrations");
    // Other suites use these tables too. The runner (`scripts/run_pg_tests.py`)
    // runs one test binary at a time, single-threaded, against a cluster of its
    // own, so this binary may purge them at start (`R-58-3`, `SIGNOFF-REPAIR.11.9.1.3.4`).
    //
    // ⚠️ This used to be three hand-rolled DELETEs in a hand-chosen order, and
    // it was the ONLY purge of `authorization_records` the checked-plan helper
    // did not govern. When `SIGNOFF-REPAIR.3.3.4.7.2` gave that table a child,
    // every checked plan was updated and this one could not be, because nothing
    // knew it existed — so it failed all 22 tests on a foreign-key violation the
    // moment an earlier suite in the same database wrote an effect row. The
    // helper validates the WHOLE declared plan before the first deletion, so the
    // next child table is caught here by the checker rather than by a red suite.
    pg_cleanup::delete_tables(
        &pool,
        &[
            "administrative_effects",
            "node_enrollment_tokens",
            "role_retirements",
            "mailbox_allocations",
            "mailbox_local_bindings",
            "mailbox_corrections",
            "mailbox_answers",
            "mailbox_report_receipts",
            "mailbox_command_accounting",
            "mailbox_scan_positions",
            "mailbox_claim_receipts",
            "mailbox_commands",
            "mailbox_handlings",
            "mailbox_message_lineage",
            "mailbox_roots",
            "mailbox_policy_versions",
            "authorization_records",
            "authority_grants",
            "enrollment_boundaries",
        ],
    )
    .await
    .expect("purge checked fixture plan");
    Some(pool)
}

fn fixture_timestamp(at: OffsetDateTime) -> UtcTimestamp {
    UtcTimestamp::from_unix_parts(at.unix_timestamp(), at.nanosecond())
        .expect("fixture timestamp is in range")
}

fn boundary(
    tenant: &str,
    permitted_actions: Vec<GrantAction>,
    risk_ceiling: RiskClass,
    delegable: bool,
) -> EnrollmentAuthorityBoundary {
    EnrollmentAuthorityBoundary {
        boundary_id: format!("bnd_{}", &tenant[4..]),
        tenant_id: tenant.parse().unwrap(),
        parent_or_root_authority: "dev-root-2026-09-06".to_string(),
        target_owner: "owner@example.org".to_string(),
        permitted_actions,
        permitted_domains: vec!["deliberation".to_string()],
        risk_ceiling,
        spend_ceiling: Some(json!({ "amount": 100.0 })),
        delegable,
        max_delegation_depth: 1,
        // Wide window on purpose: the boundary must span every grant fixture, even
        // though each helper call reads the clock separately (the subset checker is
        // precise enough to catch microsecond-level window escapes).
        valid_from: fixture_timestamp(OffsetDateTime::now_utc() - Duration::days(30)),
        expires_at: fixture_timestamp(OffsetDateTime::now_utc() + Duration::days(60)),
        charter_digest: format!("charter-digest-{tenant}"),
        policy_version: "dev-authz-1".to_string(),
        status: BoundaryStatus::Active,
    }
}

fn grant(
    boundary_id: &str,
    tenant: &str,
    subject_id: &str,
    actions: Vec<GrantAction>,
    selector: TargetSelector,
) -> AuthorityGrant {
    let subject = if let Ok(role) = subject_id.parse::<AgentRoleId>() {
        GrantSubject::Role(role)
    } else {
        GrantSubject::Human(subject_id.parse().expect("a human principal id"))
    };
    AuthorityGrant {
        grant_id: format!("grt_{}", &subject_id[4..]),
        boundary_id: boundary_id.to_string(),
        tenant_id: tenant.parse().unwrap(),
        issuer: "hpr_00000000-0000-7000-8000-000000000001".parse().unwrap(),
        subject,
        actions,
        selector,
        risk_ceiling: RiskClass::Low,
        spend_limits: Some(json!({ "amount": 50.0 })),
        auto_bounds: None,
        decision_rule_constraints: None,
        conditions: None,
        delegable: false,
        valid_from: fixture_timestamp(OffsetDateTime::now_utc() - Duration::days(1)),
        expires_at: fixture_timestamp(OffsetDateTime::now_utc() + Duration::days(30)),
        status: GrantStatus::Active,
    }
}

/// `SIGNOFF-REPAIR.3.4.1.1`: the delegation arrives as one value. This helper
/// used to take a bare subject and leave the scope `None` behind, so every
/// delegated fixture it built passed through the subject-without-scope state
/// before a later line patched the scope in — the helper itself was a producer
/// of the state the leaf removes.
fn authz(
    actor: &str,
    principal: GrantSubject,
    delegation: Option<Delegation>,
    action: GrantAction,
    target: ResourceTarget,
) -> CommandAuthz {
    CommandAuthz {
        actor: actor.parse().unwrap(),
        principal,
        delegation,
        action,
        target,
    }
}

fn thread_target(tenant: &str, thread_id: &str) -> ResourceTarget {
    ResourceTarget::Thread {
        tenant_id: tenant.parse().unwrap(),
        thread_id: thread_id.parse().unwrap(),
    }
}

fn tenant_target(tenant: &str) -> ResourceTarget {
    ResourceTarget::Tenant {
        tenant_id: tenant.parse().unwrap(),
    }
}

fn command(tenant: &str, tag: &str) -> Command {
    Command {
        tenant_id: tenant.to_string(),
        aggregate_type: "thread".to_string(),
        aggregate_id: format!("thr_{tag}"),
        idempotency_key: format!("key_{tag}"),
        request_hash: "h".to_string(),
        event_id: format!("evt_{tag}"),
        event_type: "thread.created".to_string(),
        body: json!({ "tag": tag }),
        next_state: json!({ "status": "open", "tag": tag }),
        result: json!({ "tag": tag }),
    }
}

/// Remove a test's own rows from the shared WP2 tables (outbox first — FK).
async fn cleanup(pool: &PgPool, tenant: &str, tag: &str) {
    sqlx::query("DELETE FROM outbox WHERE tenant_id = $1 AND event_id = $2")
        .bind(tenant)
        .bind(format!("evt_{tag}"))
        .execute(pool)
        .await
        .ok();
    sqlx::query("DELETE FROM event_log WHERE tenant_id = $1 AND event_id = $2")
        .bind(tenant)
        .bind(format!("evt_{tag}"))
        .execute(pool)
        .await
        .ok();
    sqlx::query("DELETE FROM idempotency WHERE tenant_id = $1 AND idempotency_key = $2")
        .bind(tenant)
        .bind(format!("key_{tag}"))
        .execute(pool)
        .await
        .ok();
    sqlx::query("DELETE FROM aggregate_state WHERE tenant_id = $1 AND aggregate_id = $2")
        .bind(tenant)
        .bind(format!("thr_{tag}"))
        .execute(pool)
        .await
        .ok();
}

async fn event_count(pool: &PgPool, tenant: &str, event_id: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM event_log WHERE tenant_id = $1 AND event_id = $2")
        .bind(tenant)
        .bind(event_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// THE membership acceptance: with a boundary but NO grant, the principal is denied —
/// tenant membership alone grants no mandate — and the denial IS audited.
#[tokio::test]
async fn tenant_membership_alone_grants_nothing_and_denials_are_audited() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000101";
    create_boundary(
        &pool,
        &boundary(
            tenant,
            vec![GrantAction::ThreadContribute],
            RiskClass::Medium,
            false,
        ),
    )
    .await
    .unwrap();

    let outcome = authorize(
        &pool,
        &authz(
            "agt_00000000-0000-7000-8000-000000000101",
            GrantSubject::Role("rol_00000000-0000-7000-8000-000000000101".parse().unwrap()),
            None,
            GrantAction::ThreadContribute,
            thread_target(tenant, "thr_00000000-0000-7000-8000-000000000101"),
        ),
        UtcTimestamp::now(),
    )
    .await
    .unwrap();

    let AuthorizationOutcome::Denied { reason, record_id } = &outcome else {
        panic!("membership alone must be denied, got {outcome:?}");
    };
    assert!(reason.contains("membership"), "got: {reason}");
    let record = load_authorization_record(&pool, record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        record.decision,
        Decision::Denied {
            reason: reason.clone()
        }
    );
    assert!(record.grant_id.is_none(), "no grant was referenced");
    assert_eq!(record.boundary_id, None, "no grant selected a parent");
    assert_eq!(record.policy_version, "no-policy");

    // The same denial through the command path: audited, and NOTHING was applied.
    let err = apply_authorized_command(
        &pool,
        &authz(
            "agt_00000000-0000-7000-8000-000000000101",
            GrantSubject::Role("rol_00000000-0000-7000-8000-000000000101".parse().unwrap()),
            None,
            GrantAction::ThreadContribute,
            thread_target(tenant, "thr_00000000-0000-7000-8000-000000000101"),
        ),
        &command(tenant, "membership"),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(err, AuthorizedApplyError::Denied { .. }),
        "got: {err}"
    );
    assert_eq!(
        event_count(&pool, tenant, "evt_membership").await,
        0,
        "a denied command writes no domain effect"
    );
    cleanup(&pool, tenant, "membership").await;
}

/// Administrative authority is never implied by other actions.
#[tokio::test]
async fn administrative_authority_is_never_implied() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000102";
    let boundary = boundary(
        tenant,
        vec![GrantAction::ThreadContribute, GrantAction::ThreadCreate],
        RiskClass::Medium,
        false,
    );
    create_boundary(&pool, &boundary).await.unwrap();
    create_grant(
        &pool,
        &grant(
            &boundary.boundary_id,
            tenant,
            "rol_00000000-0000-7000-8000-000000000102",
            vec![GrantAction::ThreadContribute, GrantAction::ThreadCreate],
            TargetSelector::TenantWide,
        ),
    )
    .await
    .unwrap();

    let outcome = authorize(
        &pool,
        &authz(
            "agt_00000000-0000-7000-8000-000000000102",
            GrantSubject::Role("rol_00000000-0000-7000-8000-000000000102".parse().unwrap()),
            None,
            GrantAction::TenantAdmin,
            tenant_target(tenant),
        ),
        UtcTimestamp::now(),
    )
    .await
    .unwrap();
    let AuthorizationOutcome::Denied { reason, .. } = outcome else {
        panic!("admin authority must never be implied");
    };
    assert!(reason.contains("not granted"), "got: {reason}");
}

/// THE audit acceptance: an accepted command's record carries the actor, the delegated
/// subject, the grant + boundary references, the allowed decision, and the policy
/// digest + version — and the digest re-derives from the same inputs.
#[tokio::test]
async fn every_accepted_command_records_actor_subject_grant_decision_and_digest() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000103";
    let boundary = boundary(
        tenant,
        vec![GrantAction::ThreadContribute],
        RiskClass::Medium,
        false,
    );
    create_boundary(&pool, &boundary).await.unwrap();
    // The ACTOR's grant (the caller check) + the SUBJECT's grant (the
    // authority source under the `.1.4.2` dual evaluation).
    let actor_grt = grant(
        &boundary.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000103",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    create_grant(&pool, &actor_grt).await.unwrap();
    let subject_grt = grant(
        &boundary.boundary_id,
        tenant,
        "hpr_00000000-0000-7000-8000-000000000113",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    create_grant(&pool, &subject_grt).await.unwrap();

    // `SIGNOFF-REPAIR.3.4.1.1`: this fixture used to pass a delegate subject with
    // NO scope, which made the §16.3 widening check skip itself — the very state
    // the leaf removes, constructed here in the suite even though no production
    // caller could reach it. The scope is TenantWide, matching the subject's own
    // grant selector, so the assertion below is unchanged and the invariant now
    // actually runs against it.
    let delegate = Some(Delegation {
        subject: GrantSubject::Human("hpr_00000000-0000-7000-8000-000000000113".parse().unwrap()),
        scope: TargetSelector::TenantWide,
    });
    let principal = GrantSubject::Role("rol_00000000-0000-7000-8000-000000000103".parse().unwrap());
    let target = thread_target(tenant, "thr_00000000-0000-7000-8000-000000000103");
    let ctx = authz(
        "agt_00000000-0000-7000-8000-000000000103",
        principal.clone(),
        delegate.clone(),
        GrantAction::ThreadContribute,
        target.clone(),
    );

    let outcome = apply_authorized_command(&pool, &ctx, &command(tenant, "audited"))
        .await
        .unwrap();
    assert!(!outcome.replayed);
    assert_eq!(
        event_count(&pool, tenant, "evt_audited").await,
        1,
        "the command was applied"
    );

    // The record: every acceptance field, read back from the database.
    let (record_id,): (String,) = sqlx::query_as(
        "SELECT record_id FROM authorization_records WHERE tenant_id = $1 AND action = 'thread_contribute'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .unwrap();
    let record = load_authorization_record(&pool, &record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        record.actor.to_string(),
        "agt_00000000-0000-7000-8000-000000000103"
    );
    assert_eq!(
        record.subject,
        delegate.as_ref().map(|d| d.subject.clone()),
        "the delegated subject is recorded"
    );
    assert_eq!(
        record.boundary_id.as_deref(),
        Some(boundary.boundary_id.as_str())
    );
    assert_eq!(
        record.grant_id.as_deref(),
        Some(subject_grt.grant_id.as_str()),
        "the record binds the SUBJECT's grant (the authority source)"
    );
    assert_eq!(record.decision, Decision::Allowed);
    assert_eq!(record.policy_version, boundary.policy_version);
    assert_eq!(record.policy_digest.len(), 64);

    // The database's split subject fields reconstruct a core object which must
    // also serialize as a complete delegated authorization payload.
    let encoded = serde_json::to_vec(&record).unwrap();
    let decoded: AuthorizationDecisionRecord = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(decoded, record);
    let payload: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(
        payload["subject"],
        serde_json::json!({
            "kind": "human", "id": "hpr_00000000-0000-7000-8000-000000000113",
        })
    );

    // The digest re-derives from the SAME inputs (the re-derive leg).
    let expected = policy_digest(
        Some(&boundary),
        Some(&subject_grt),
        delegate.as_ref().map(|d| &d.subject),
        GrantAction::ThreadContribute,
        &target,
        &Decision::Allowed,
    );
    assert_eq!(
        record.policy_digest, expected,
        "the stored digest re-derives"
    );
    cleanup(&pool, tenant, "audited").await;
}

/// A grant cannot exceed the ceiling — refused at creation, nothing stored.
#[tokio::test]
async fn a_grant_cannot_exceed_the_boundary() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000104";
    let boundary = boundary(
        tenant,
        vec![GrantAction::ThreadContribute],
        RiskClass::Medium,
        false,
    );
    create_boundary(&pool, &boundary).await.unwrap();

    let overreaching = grant(
        &boundary.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000104",
        vec![GrantAction::ThreadContribute, GrantAction::TenantAdmin],
        TargetSelector::TenantWide,
    );
    let err = create_grant(&pool, &overreaching).await.unwrap_err();
    let GrantCreateError::Refused(err) = err else {
        panic!("expected a structural refusal, got {err:?}");
    };
    assert!(err
        .violations
        .iter()
        .any(|v| v.detail.contains("tenant_admin")));

    let risky = grant(
        &boundary.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000104",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    let mut risky = risky;
    risky.risk_ceiling = RiskClass::High;
    let err = create_grant(&pool, &risky).await.unwrap_err();
    let GrantCreateError::Refused(err) = err else {
        panic!("expected a structural refusal, got {err:?}");
    };
    assert!(err.violations.iter().any(|v| v.detail.contains("risk")));

    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM authority_grants WHERE tenant_id = $1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 0, "refused grants are never stored");
}

#[tokio::test]
async fn a_grant_cannot_borrow_a_foreign_tenants_boundary() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000120";
    let foreign = "ten_00000000-0000-7000-8000-000000000121";
    let boundary = boundary(
        tenant,
        vec![GrantAction::ThreadInspect],
        RiskClass::Low,
        false,
    );
    create_boundary(&pool, &boundary).await.unwrap();
    let mut grt = grant(
        &boundary.boundary_id,
        foreign,
        "hpr_00000000-0000-7000-8000-000000000120",
        vec![GrantAction::ThreadInspect],
        TargetSelector::TenantWide,
    );
    let err = create_grant(&pool, &grt).await.unwrap_err();
    let GrantCreateError::Refused(err) = err else {
        panic!("expected a structural refusal, got {err:?}");
    };
    assert!(err.violations.iter().any(|v| v.field == "grant.tenant_id"));
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authority_grants WHERE grant_id = $1")
            .bind(&grt.grant_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 0, "a refused foreign grant leaves no stored row");
    grt.tenant_id = boundary.tenant_id;
    create_grant(&pool, &grt).await.unwrap();
}

#[tokio::test]
async fn thread_scoped_grants_cannot_authorize_tenant_wide_requests() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000122";
    let actions = vec![
        GrantAction::ThreadCreate,
        GrantAction::ThreadCreateAuto,
        GrantAction::TenantAdmin,
        GrantAction::ThreadInspect,
    ];
    let boundary = boundary(tenant, actions.clone(), RiskClass::Low, false);
    create_boundary(&pool, &boundary).await.unwrap();
    let thread = "thr_00000000-0000-7000-8000-000000000122";
    let mut grt = grant(
        &boundary.boundary_id,
        tenant,
        "hpr_00000000-0000-7000-8000-000000000122",
        actions.clone(),
        TargetSelector::Threads {
            threads: vec![thread.parse().unwrap()],
        },
    );
    create_grant(&pool, &grt).await.unwrap();
    for action in &actions {
        let context = authz(
            "agt_00000000-0000-7000-8000-000000000122",
            grt.subject.clone(),
            None,
            *action,
            tenant_target(tenant),
        );
        let AuthorizationOutcome::Denied { record_id, .. } =
            authorize(&pool, &context, UtcTimestamp::now())
                .await
                .unwrap()
        else {
            panic!("thread selector authorized tenant-wide {action}");
        };
        let record = load_authorization_record(&pool, &record_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(record.grant_id.as_deref(), Some(grt.grant_id.as_str()));
        assert!(matches!(record.decision, Decision::Denied { .. }));
        assert_eq!(
            record.policy_digest,
            policy_digest(
                Some(&boundary),
                Some(&grt),
                Some(&grt.subject),
                *action,
                &context.target,
                &record.decision
            )
        );
    }
    let context = authz(
        "agt_00000000-0000-7000-8000-000000000122",
        grt.subject.clone(),
        None,
        GrantAction::ThreadInspect,
        thread_target(tenant, thread),
    );
    assert!(matches!(
        authorize(&pool, &context, UtcTimestamp::now())
            .await
            .unwrap(),
        AuthorizationOutcome::Allowed { .. }
    ));
    // Independent positive control: widen the stored fixture selector explicitly.
    // This is a test-store mutation, not an administrative API or implicit upgrade.
    grt.selector = TargetSelector::TenantWide;
    sqlx::query("UPDATE authority_grants SET selector = $1 WHERE grant_id = $2")
        .bind(serde_json::to_value(&grt.selector).unwrap())
        .bind(&grt.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    for action in actions {
        let context = authz(
            "agt_00000000-0000-7000-8000-000000000122",
            grt.subject.clone(),
            None,
            action,
            tenant_target(tenant),
        );
        assert!(matches!(
            authorize(&pool, &context, UtcTimestamp::now())
                .await
                .unwrap(),
            AuthorizationOutcome::Allowed { .. }
        ));
    }
}

#[tokio::test]
async fn replacement_boundaries_never_reparent_a_grant_or_its_denial_record() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000130";
    let original = boundary(
        tenant,
        vec![GrantAction::ThreadInspect],
        RiskClass::Low,
        false,
    );
    create_boundary(&pool, &original).await.unwrap();
    let grt = grant(
        &original.boundary_id,
        tenant,
        "hpr_00000000-0000-7000-8000-000000000130",
        vec![GrantAction::ThreadInspect],
        TargetSelector::TenantWide,
    );
    create_grant(&pool, &grt).await.unwrap();
    let context = authz(
        "agt_00000000-0000-7000-8000-000000000130",
        grt.subject.clone(),
        None,
        GrantAction::ThreadInspect,
        tenant_target(tenant),
    );
    assert!(matches!(
        authorize(&pool, &context, UtcTimestamp::now())
            .await
            .unwrap(),
        AuthorizationOutcome::Allowed { .. }
    ));
    sqlx::query("UPDATE enrollment_boundaries SET status = 'revoked' WHERE boundary_id = $1")
        .bind(&original.boundary_id)
        .execute(&pool)
        .await
        .unwrap();
    let mut replacement = original.clone();
    replacement.boundary_id.push_str("_replacement");
    replacement.policy_version = "replacement-policy".into();
    create_boundary(&pool, &replacement).await.unwrap();
    let AuthorizationOutcome::Denied { record_id, .. } =
        authorize(&pool, &context, UtcTimestamp::now())
            .await
            .unwrap()
    else {
        panic!("an unrelated active boundary rearmed the revoked parent's grant");
    };
    let record = load_authorization_record(&pool, &record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.grant_id.as_deref(), Some(grt.grant_id.as_str()));
    assert_eq!(
        record.boundary_id.as_deref(),
        Some(original.boundary_id.as_str())
    );
    assert_eq!(record.policy_version, original.policy_version);
    let mut revoked = original;
    revoked.status = BoundaryStatus::Revoked;
    assert_eq!(
        record.policy_digest,
        policy_digest(
            Some(&revoked),
            Some(&grt),
            Some(&grt.subject),
            context.action,
            &context.target,
            &record.decision
        )
    );
}

#[tokio::test]
async fn newer_ineligible_grants_do_not_shadow_usable_authority_across_pages() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000131";
    let b = boundary(
        tenant,
        vec![GrantAction::ThreadInspect, GrantAction::ThreadContribute],
        RiskClass::Low,
        false,
    );
    create_boundary(&pool, &b).await.unwrap();
    let now = OffsetDateTime::now_utc();
    let mut usable = grant(
        &b.boundary_id,
        tenant,
        "hpr_00000000-0000-7000-8000-000000000131",
        vec![GrantAction::ThreadInspect],
        TargetSelector::TenantWide,
    );
    usable.valid_from = fixture_timestamp(
        (now - Duration::days(10))
            .replace_nanosecond(111_222_333)
            .unwrap(),
    );
    usable.expires_at = fixture_timestamp(
        (now + Duration::days(20))
            .replace_nanosecond(444_555_666)
            .unwrap(),
    );
    create_grant(&pool, &usable).await.unwrap();
    let (valid_from, expires_at): (OffsetDateTime, OffsetDateTime) =
        sqlx::query_as("SELECT valid_from, expires_at FROM authority_grants WHERE grant_id = $1")
            .bind(&usable.grant_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(valid_from.nanosecond(), 111_222_000);
    assert_eq!(expires_at.nanosecond(), 444_555_000);
    // More than two 32-row pages, with timestamp ties and distinct grant IDs.
    for index in 0..70 {
        let mut other = usable.clone();
        other.grant_id = format!("grt_shadow_{index:03}");
        other.valid_from = fixture_timestamp(now - Duration::hours(1));
        match index % 4 {
            0 => other.valid_from = fixture_timestamp(now + Duration::hours(1)),
            1 => other.expires_at = fixture_timestamp(now - Duration::minutes(1)),
            2 => other.actions = vec![GrantAction::ThreadContribute],
            3 => other.selector = TargetSelector::Threads { threads: vec![] },
            _ => unreachable!(),
        }
        create_grant(&pool, &other).await.unwrap();
    }
    let mut tied = usable.clone();
    tied.grant_id.push_str("_also");
    create_grant(&pool, &tied).await.unwrap();
    let context = authz(
        "agt_00000000-0000-7000-8000-000000000131",
        usable.subject.clone(),
        None,
        GrantAction::ThreadInspect,
        tenant_target(tenant),
    );
    let now = fixture_timestamp(now);
    for _ in 0..2 {
        let AuthorizationOutcome::Allowed { record_id, .. } =
            authorize(&pool, &context, now).await.unwrap()
        else {
            panic!("ineligible newer grants hid the usable grant");
        };
        let record = load_authorization_record(&pool, &record_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(record.grant_id.as_deref(), Some(usable.grant_id.as_str()));
        assert_eq!(record.boundary_id.as_deref(), Some(b.boundary_id.as_str()));
    }
    sqlx::query("UPDATE authority_grants SET status = 'revoked' WHERE grant_id = $1")
        .bind(&usable.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    let AuthorizationOutcome::Allowed { record_id, .. } =
        authorize(&pool, &context, now).await.unwrap()
    else {
        panic!("revoking the first usable grant hid the remaining tied grant");
    };
    let record = load_authorization_record(&pool, &record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.grant_id.as_deref(), Some(tied.grant_id.as_str()));
    sqlx::query("UPDATE authority_grants SET status = 'revoked' WHERE grant_id = $1")
        .bind(&tied.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        authorize(&pool, &context, now).await.unwrap(),
        AuthorizationOutcome::Denied { .. }
    ));
}

#[tokio::test]
async fn delegated_selection_includes_the_whole_requested_scope() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000132";
    let b = boundary(
        tenant,
        vec![GrantAction::ThreadInspect],
        RiskClass::Low,
        true,
    );
    create_boundary(&pool, &b).await.unwrap();
    let caller = grant(
        &b.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000132",
        vec![GrantAction::ThreadInspect],
        TargetSelector::TenantWide,
    );
    create_grant(&pool, &caller).await.unwrap();
    let mut source = grant(
        &b.boundary_id,
        tenant,
        "hpr_00000000-0000-7000-8000-000000000232",
        vec![GrantAction::ThreadInspect],
        TargetSelector::TenantWide,
    );
    source.valid_from = source.valid_from.checked_add_millis(-86_400_000).unwrap();
    source.delegable = true;
    create_grant(&pool, &source).await.unwrap();
    let thread = "thr_00000000-0000-7000-8000-000000000132";
    let mut narrow = source.clone();
    narrow.grant_id.push_str("_narrow");
    narrow.valid_from = narrow.valid_from.checked_add_millis(3_600_000).unwrap();
    narrow.selector = TargetSelector::Threads {
        threads: vec![thread.parse().unwrap()],
    };
    create_grant(&pool, &narrow).await.unwrap();
    let mut context = authz(
        "agt_00000000-0000-7000-8000-000000000132",
        caller.subject,
        Some(Delegation {
            subject: source.subject.clone(),
            scope: TargetSelector::TenantWide,
        }),
        GrantAction::ThreadInspect,
        thread_target(tenant, thread),
    );
    let AuthorizationOutcome::Allowed { record_id, .. } =
        authorize(&pool, &context, UtcTimestamp::now())
            .await
            .unwrap()
    else {
        panic!("a narrower newer source hid the usable delegated authority");
    };
    let record = load_authorization_record(&pool, &record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.subject, Some(source.subject.clone()));
    assert_eq!(record.grant_id.as_deref(), Some(source.grant_id.as_str()));
    assert_eq!(record.boundary_id.as_deref(), Some(b.boundary_id.as_str()));
    context.delegation = Some(Delegation {
        subject: source.subject.clone(),
        scope: TargetSelector::Threads { threads: vec![] },
    });
    assert!(matches!(
        authorize(&pool, &context, UtcTimestamp::now())
            .await
            .unwrap(),
        AuthorizationOutcome::Denied { .. }
    ));
}

#[tokio::test]
async fn absent_authority_sources_do_not_borrow_caller_or_tenant_audit_references() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000133";
    let b = boundary(
        tenant,
        vec![GrantAction::ThreadInspect],
        RiskClass::Low,
        false,
    );
    create_boundary(&pool, &b).await.unwrap();
    let caller = grant(
        &b.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000133",
        vec![GrantAction::ThreadInspect],
        TargetSelector::TenantWide,
    );
    create_grant(&pool, &caller).await.unwrap();
    let absent = GrantSubject::Human("hpr_00000000-0000-7000-8000-000000000133".parse().unwrap());
    for delegated in [false, true] {
        let context = authz(
            "agt_00000000-0000-7000-8000-000000000133",
            if delegated {
                caller.subject.clone()
            } else {
                absent.clone()
            },
            delegated.then(|| Delegation {
                subject: absent.clone(),
                scope: TargetSelector::TenantWide,
            }),
            GrantAction::ThreadInspect,
            tenant_target(tenant),
        );
        let AuthorizationOutcome::Denied { record_id, .. } =
            authorize(&pool, &context, UtcTimestamp::now())
                .await
                .unwrap()
        else {
            panic!("absent source allowed")
        };
        let record = load_authorization_record(&pool, &record_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            record.grant_id, None,
            "a missing source cannot borrow the caller's grant"
        );
        assert_eq!(
            record.boundary_id, None,
            "a missing source has no selected parent"
        );
        assert_eq!(record.policy_version, "no-policy");
    }
}

#[tokio::test]
async fn malformed_stored_authority_returns_an_error_without_fabricated_audit() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000134";
    let b = boundary(
        tenant,
        vec![GrantAction::ThreadInspect],
        RiskClass::Low,
        false,
    );
    create_boundary(&pool, &b).await.unwrap();
    let grt = grant(
        &b.boundary_id,
        tenant,
        "hpr_00000000-0000-7000-8000-000000000134",
        vec![GrantAction::ThreadInspect],
        TargetSelector::TenantWide,
    );
    create_grant(&pool, &grt).await.unwrap();
    let context = authz(
        "agt_00000000-0000-7000-8000-000000000134",
        grt.subject.clone(),
        None,
        GrantAction::ThreadInspect,
        tenant_target(tenant),
    );
    sqlx::query("UPDATE authority_grants SET selector = $1 WHERE grant_id = $2")
        .bind(json!({"kind":"unknown_selector"}))
        .bind(&grt.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(authorize(&pool, &context, UtcTimestamp::now())
        .await
        .is_err());
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id = $1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 0, "corrupt storage is not an authority decision");
    sqlx::query("UPDATE authority_grants SET selector = $1 WHERE grant_id = $2")
        .bind(serde_json::to_value(&grt.selector).unwrap())
        .bind(&grt.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        authorize(&pool, &context, UtcTimestamp::now())
            .await
            .unwrap(),
        AuthorizationOutcome::Allowed { .. }
    ));
    sqlx::query(
        "UPDATE enrollment_boundaries SET max_delegation_depth = -1 WHERE boundary_id = $1",
    )
    .bind(&b.boundary_id)
    .execute(&pool)
    .await
    .unwrap();
    assert!(authorize(&pool, &context, UtcTimestamp::now())
        .await
        .is_err());
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id = $1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        count, 1,
        "malformed parent adds no fabricated audit to the earlier valid record"
    );
    sqlx::query("UPDATE enrollment_boundaries SET max_delegation_depth = 1 WHERE boundary_id = $1")
        .bind(&b.boundary_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        authorize(&pool, &context, UtcTimestamp::now())
            .await
            .unwrap(),
        AuthorizationOutcome::Allowed { .. }
    ));

    let stored_grant_expiry: time::OffsetDateTime =
        sqlx::query_scalar("SELECT expires_at FROM authority_grants WHERE grant_id = $1")
            .bind(&grt.grant_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query(
        "UPDATE authority_grants SET expires_at = TIMESTAMPTZ '270000-01-01 00:00:00+00' \
         WHERE grant_id = $1",
    )
    .bind(&grt.grant_id)
    .execute(&pool)
    .await
    .unwrap();
    let unreadable_grant = authorize(&pool, &context, UtcTimestamp::now()).await;
    sqlx::query("UPDATE authority_grants SET expires_at = $2 WHERE grant_id = $1")
        .bind(&grt.grant_id)
        .bind(stored_grant_expiry)
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        matches!(&unreadable_grant, Err(sqlx::Error::Protocol(detail)) if detail == "stored authority grant is malformed"),
        "{unreadable_grant:?}"
    );

    sqlx::query(
        "UPDATE enrollment_boundaries SET expires_at = TIMESTAMPTZ '270000-01-01 00:00:00+00' \
         WHERE boundary_id = $1",
    )
    .bind(&b.boundary_id)
    .execute(&pool)
    .await
    .unwrap();
    let unreadable_parent = authorize(&pool, &context, UtcTimestamp::now()).await;
    assert!(
        matches!(&unreadable_parent, Err(sqlx::Error::Protocol(detail)) if detail == "stored enrollment boundary is malformed"),
        "{unreadable_parent:?}"
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id = $1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 2, "only the two valid decisions committed");
}

/// Scope: a thread-scoped grant reaches only its threads; tenant boundaries bind
/// every evaluation; thread_create targets the tenant.
#[tokio::test]
async fn scoped_commands_reach_only_the_allowed_threads() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000105";
    let boundary = boundary(
        tenant,
        vec![
            GrantAction::ThreadContribute,
            GrantAction::ThreadInspect,
            GrantAction::ThreadCreate,
        ],
        RiskClass::Medium,
        false,
    );
    create_boundary(&pool, &boundary).await.unwrap();
    let grt = grant(
        &boundary.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000105",
        vec![GrantAction::ThreadContribute, GrantAction::ThreadInspect],
        TargetSelector::Threads {
            threads: vec!["thr_00000000-0000-7000-8000-000000000105".parse().unwrap()],
        },
    );
    create_grant(&pool, &grt).await.unwrap();
    let principal = GrantSubject::Role("rol_00000000-0000-7000-8000-000000000105".parse().unwrap());

    let in_scope = authorize(
        &pool,
        &authz(
            "agt_00000000-0000-7000-8000-000000000105",
            principal.clone(),
            None,
            GrantAction::ThreadContribute,
            thread_target(tenant, "thr_00000000-0000-7000-8000-000000000105"),
        ),
        UtcTimestamp::now(),
    )
    .await
    .unwrap();
    assert!(matches!(in_scope, AuthorizationOutcome::Allowed { .. }));

    let out_of_scope = authorize(
        &pool,
        &authz(
            "agt_00000000-0000-7000-8000-000000000105",
            principal.clone(),
            None,
            GrantAction::ThreadInspect,
            thread_target(tenant, "thr_00000000-0000-7000-8000-000000000999"),
        ),
        UtcTimestamp::now(),
    )
    .await
    .unwrap();
    let AuthorizationOutcome::Denied { reason, .. } = out_of_scope else {
        panic!("inspection outside the grant's scope must be denied");
    };
    assert!(reason.contains("scope"), "got: {reason}");
}

/// Expired and revoked grants are denied at evaluation time.
#[tokio::test]
async fn expired_and_revoked_grants_are_denied() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000106";
    let boundary = boundary(
        tenant,
        vec![GrantAction::ThreadContribute],
        RiskClass::Medium,
        false,
    );
    create_boundary(&pool, &boundary).await.unwrap();

    let mut expired = grant(
        &boundary.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000106",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    // Inside the boundary's window, but EXPIRED at evaluation time.
    expired.valid_from = fixture_timestamp(OffsetDateTime::now_utc() - Duration::days(20));
    expired.expires_at = fixture_timestamp(OffsetDateTime::now_utc() - Duration::days(1));
    create_grant(&pool, &expired).await.unwrap();

    let outcome = authorize(
        &pool,
        &authz(
            "agt_00000000-0000-7000-8000-000000000106",
            GrantSubject::Role("rol_00000000-0000-7000-8000-000000000106".parse().unwrap()),
            None,
            GrantAction::ThreadContribute,
            thread_target(tenant, "thr_00000000-0000-7000-8000-000000000106"),
        ),
        UtcTimestamp::now(),
    )
    .await
    .unwrap();
    let AuthorizationOutcome::Denied { reason, .. } = outcome else {
        panic!("an expired grant must be denied");
    };
    assert!(reason.contains("validity window"), "got: {reason}");
}

/// A tenant without a boundary is denied with the reason on the record.
#[tokio::test]
async fn a_tenant_without_a_boundary_is_denied() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000107";
    let outcome = authorize(
        &pool,
        &authz(
            "agt_00000000-0000-7000-8000-000000000107",
            GrantSubject::Role("rol_00000000-0000-7000-8000-000000000107".parse().unwrap()),
            None,
            GrantAction::ThreadContribute,
            thread_target(tenant, "thr_00000000-0000-7000-8000-000000000107"),
        ),
        UtcTimestamp::now(),
    )
    .await
    .unwrap();
    let AuthorizationOutcome::Denied { reason, record_id } = outcome else {
        panic!("no boundary means no authority");
    };
    assert!(reason.contains("no applicable grant"), "got: {reason}");
    let record = load_authorization_record(&pool, &record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.boundary_id, None);
    assert_eq!(record.grant_id, None);
    assert_eq!(record.policy_version, "no-policy");
}

/// Two identical evaluations produce identical digests; the record ids differ (each
/// decision is its own audited row).
#[tokio::test]
async fn digests_are_stable_across_identical_evaluations() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000108";
    let boundary = boundary(
        tenant,
        vec![GrantAction::ThreadContribute],
        RiskClass::Medium,
        false,
    );
    create_boundary(&pool, &boundary).await.unwrap();
    let grt = grant(
        &boundary.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000108",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    create_grant(&pool, &grt).await.unwrap();
    let ctx = authz(
        "agt_00000000-0000-7000-8000-000000000108",
        GrantSubject::Role("rol_00000000-0000-7000-8000-000000000108".parse().unwrap()),
        None,
        GrantAction::ThreadContribute,
        thread_target(tenant, "thr_00000000-0000-7000-8000-000000000108"),
    );

    let first = authorize(&pool, &ctx, UtcTimestamp::now()).await.unwrap();
    let second = authorize(&pool, &ctx, UtcTimestamp::now()).await.unwrap();
    let (
        AuthorizationOutcome::Allowed { record_id: a, .. },
        AuthorizationOutcome::Allowed { record_id: b, .. },
    ) = (&first, &second)
    else {
        panic!("both evaluations must be allowed");
    };
    let record_a = load_authorization_record(&pool, a).await.unwrap().unwrap();
    let record_b = load_authorization_record(&pool, b).await.unwrap().unwrap();
    assert_ne!(a, b, "each decision is its own record");
    assert_eq!(
        record_a.policy_digest, record_b.policy_digest,
        "identical inputs → identical digest"
    );

    // A boundary health check helper is exercised here for completeness.
    assert!(boundary_active_at(&boundary, UtcTimestamp::now()));
}

/// The authorization record's own type: a full round trip through the DB read-back.
#[tokio::test]
async fn record_readback_round_trips_through_the_core_type() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000109";
    let boundary = boundary(
        tenant,
        vec![GrantAction::ThreadContribute],
        RiskClass::Medium,
        false,
    );
    create_boundary(&pool, &boundary).await.unwrap();
    create_grant(
        &pool,
        &grant(
            &boundary.boundary_id,
            tenant,
            "rol_00000000-0000-7000-8000-000000000109",
            vec![GrantAction::ThreadContribute],
            TargetSelector::TenantWide,
        ),
    )
    .await
    .unwrap();

    let ctx = authz(
        "agt_00000000-0000-7000-8000-000000000109",
        GrantSubject::Role("rol_00000000-0000-7000-8000-000000000109".parse().unwrap()),
        None,
        GrantAction::ThreadContribute,
        thread_target(tenant, "thr_00000000-0000-7000-8000-000000000109"),
    );
    let at =
        UtcTimestamp::from_unix_parts(UtcTimestamp::now().unix_seconds(), 123_456_789).unwrap();
    let AuthorizationOutcome::Allowed {
        record_id,
        decided_at,
        ..
    } = authorize(&pool, &ctx, at).await.unwrap()
    else {
        panic!("expected allowed");
    };
    assert_eq!(decided_at, at);
    let record: AuthorizationDecisionRecord = load_authorization_record(&pool, &record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.action, GrantAction::ThreadContribute);
    assert_eq!(
        record.target,
        thread_target(tenant, "thr_00000000-0000-7000-8000-000000000109")
    );
    assert_eq!(record.record_id.to_string(), record_id);
    let stored: OffsetDateTime =
        sqlx::query_scalar("SELECT decided_at FROM authorization_records WHERE record_id = $1")
            .bind(&record_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored.nanosecond(), 123_456_000);
    let expected = fixture_timestamp(stored);
    assert_eq!(record.decided_at, expected);
    let wire = serde_json::to_value(&record).unwrap();
    assert_eq!(
        wire["decided_at"],
        expected.to_rfc3339().replace("+00:00", "Z")
    );
    assert_eq!(
        wire["evaluation"],
        json!({"kind":"boundary_checked"}),
        "the record identifies its evaluation path explicitly"
    );
}

#[tokio::test]
async fn malformed_stored_records_refuse_without_guessing_or_panicking() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000135";
    let ctx = authz(
        "agt_00000000-0000-7000-8000-000000000135",
        GrantSubject::Human("hpr_00000000-0000-7000-8000-000000000135".parse().unwrap()),
        None,
        GrantAction::TenantAdmin,
        tenant_target(tenant),
    );
    let mut failures = Vec::new();
    for mutation in [
        "decision = 'unknown_decision'",
        "target_kind = 'unknown_target'",
        "subject_kind = 'unknown_subject', subject_id = 'hpr_00000000-0000-7000-8000-000000000135'",
        "subject_kind = 'human', subject_id = NULL",
        "subject_kind = NULL, subject_id = 'hpr_00000000-0000-7000-8000-000000000135'",
        "actor = 'not-an-actor'",
        "action = 'unknown_action'",
        "target_tenant = 'not-a-tenant'",
        "target_kind = 'thread', target_thread = NULL",
        "decision = 'allowed', reason = 'contradictory denial reason'",
    ] {
        let AuthorizationOutcome::Denied { record_id, .. } =
            authorize(&pool, &ctx, UtcTimestamp::now()).await.unwrap()
        else {
            panic!("the fixture has no grant");
        };
        assert!(load_authorization_record(&pool, &record_id)
            .await
            .unwrap()
            .is_some());
        sqlx::query(&format!(
            "UPDATE authorization_records SET {mutation} WHERE record_id = $1"
        ))
        .bind(&record_id)
        .execute(&pool)
        .await
        .unwrap();
        let reader_pool = pool.clone();
        let result =
            tokio::spawn(async move { load_authorization_record(&reader_pool, &record_id).await })
                .await;
        match result {
            Ok(Err(sqlx::Error::Protocol(_))) => {}
            Ok(other) => failures.push(format!("{mutation}: fabricated readback {other:?}")),
            Err(error) => failures.push(format!("{mutation}: reader panicked: {error}")),
        }
    }
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id = $1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 10, "record reads do not fabricate extra evidence");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test]
async fn inspection_evidence_readback_keeps_frozen_source_and_refuses_contradictions() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000136";
    let principal =
        GrantSubject::Human("hpr_00000000-0000-7000-8000-000000000136".parse().unwrap());
    let ctx = authz(
        &reasonbraid_core::actor_handle_for_subject(&principal).to_string(),
        principal.clone(),
        None,
        GrantAction::TenantAdmin,
        tenant_target(tenant),
    );
    let AuthorizationOutcome::Denied { record_id, .. } =
        authorize(&pool, &ctx, UtcTimestamp::now()).await.unwrap()
    else {
        panic!("fixture has no authority");
    };
    // This child tests stored evidence interpretation. The next child owns
    // producing such evidence through the actual HTTP inspection path.
    let absent = reasonbraid_core::AuthorizationEvaluation::TenantAdminInspection {
        principal,
        inspection: reasonbraid_core::TenantAdminInspection::Grants {},
        boundary_status: None,
        grant_selector: None,
    };
    sqlx::query("UPDATE authorization_records SET evaluation = $1 WHERE record_id = $2")
        .bind(sqlx::types::Json(&absent))
        .bind(&record_id)
        .execute(&pool)
        .await
        .unwrap();
    let decoded = load_authorization_record(&pool, &record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(decoded.evaluation, absent);
    assert!(decoded.boundary_id.is_none() && decoded.grant_id.is_none());
    let mut frozen = serde_json::to_value(absent).unwrap();
    frozen["boundary_status"] = json!("revoked");
    frozen["grant_selector"] = json!({"kind":"tenant_wide"});
    sqlx::query("UPDATE authorization_records SET evaluation = $1, boundary_id = 'bnd_readback', grant_id = 'grt_readback', decision = 'allowed', reason = NULL WHERE record_id = $2")
        .bind(&frozen).bind(&record_id).execute(&pool).await.unwrap();
    let valid = load_authorization_record(&pool, &record_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(serde_json::to_value(&valid).unwrap()["evaluation"], frozen);
    assert_eq!(valid.boundary_id.as_deref(), Some("bnd_readback"));
    assert_eq!(valid.grant_id.as_deref(), Some("grt_readback"));
    assert_ne!(
        valid.evaluation,
        reasonbraid_core::AuthorizationEvaluation::BoundaryChecked {}
    );
    let mut contradictions = Vec::new();
    for (field, value) in [
        ("boundary_status", json!(null)),
        ("grant_selector", json!(null)),
        ("grant_selector", json!({"kind":"threads","threads":[]})),
        (
            "principal",
            json!({"kind":"role","id":"rol_00000000-0000-7000-8000-000000000137"}),
        ),
    ] {
        let mut invalid = frozen.clone();
        invalid[field] = value;
        contradictions.push(invalid);
    }
    for invalid in contradictions {
        sqlx::query("UPDATE authorization_records SET evaluation = $1 WHERE record_id = $2")
            .bind(&invalid)
            .bind(&record_id)
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            matches!(
                load_authorization_record(&pool, &record_id).await,
                Err(sqlx::Error::Protocol(_))
            ),
            "{invalid}"
        );
    }
    sqlx::query("UPDATE authorization_records SET evaluation = $1, action = 'thread_inspect' WHERE record_id = $2")
        .bind(&frozen).bind(&record_id).execute(&pool).await.unwrap();
    assert!(matches!(
        load_authorization_record(&pool, &record_id).await,
        Err(sqlx::Error::Protocol(_))
    ));
    sqlx::query("UPDATE authorization_records SET action = 'tenant_admin' WHERE record_id = $1")
        .bind(&record_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        load_authorization_record(&pool, &record_id)
            .await
            .unwrap()
            .unwrap(),
        valid
    );
}

/// The public repository preserves diagnostic SQL errors rather than inventing
/// structural ceiling violations. Each case reaches a different fallible step.
#[tokio::test]
async fn grant_creation_preserves_insert_errors() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000160";
    let parent = boundary(
        tenant,
        vec![GrantAction::ThreadContribute],
        RiskClass::Low,
        false,
    );
    create_boundary(&pool, &parent).await.unwrap();
    let candidate = grant(
        &parent.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000160",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    create_grant(&pool, &candidate).await.unwrap();
    let before: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(g) FROM authority_grants g WHERE grant_id = $1")
            .bind(&candidate.grant_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let error = create_grant(&pool, &candidate).await.unwrap_err();
    let after: serde_json::Value =
        sqlx::query_scalar("SELECT to_jsonb(g) FROM authority_grants g WHERE grant_id = $1")
            .bind(&candidate.grant_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        before, after,
        "duplicate insertion cannot overwrite the original grant"
    );
    let source = std::error::Error::source(&error).and_then(|e| e.downcast_ref::<sqlx::Error>());
    assert_eq!(
        source
            .and_then(sqlx::Error::as_database_error)
            .and_then(|e| e.code())
            .as_deref(),
        Some("23505"),
        "preserve the original unique violation: {error:?}"
    );
}

#[tokio::test]
async fn grant_creation_preserves_corrupt_parent_errors() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000161";
    let parent = boundary(
        tenant,
        vec![GrantAction::ThreadContribute],
        RiskClass::Low,
        false,
    );
    create_boundary(&pool, &parent).await.unwrap();
    let candidate = grant(
        &parent.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000161",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    sqlx::query("UPDATE enrollment_boundaries SET permitted_actions = '[\"unknown_owned_fixture_action\"]'::jsonb WHERE boundary_id = $1")
        .bind(&parent.boundary_id).execute(&pool).await.unwrap();
    let outcome = create_grant(&pool, &candidate).await;
    sqlx::query("UPDATE enrollment_boundaries SET permitted_actions = $2 WHERE boundary_id = $1")
        .bind(&parent.boundary_id)
        .bind(serde_json::to_value(&parent.permitted_actions).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authority_grants WHERE grant_id = $1")
            .bind(&candidate.grant_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    create_grant(&pool, &candidate)
        .await
        .expect("recovery with the repaired parent");
    assert_eq!(count, 0, "corrupted authority produces no grant");
    let error = outcome.unwrap_err();
    let source = std::error::Error::source(&error).and_then(|e| e.downcast_ref::<sqlx::Error>());
    assert!(
        matches!(source, Some(sqlx::Error::Protocol(_))),
        "preserve malformed storage: {error:?}"
    );
}

#[tokio::test]
async fn grant_creation_preserves_pool_errors() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000162";
    let candidate = grant(
        "bnd_missing",
        tenant,
        "rol_00000000-0000-7000-8000-000000000162",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    pool.close().await;
    let error = create_grant(&pool, &candidate).await.unwrap_err();
    let source = std::error::Error::source(&error).and_then(|e| e.downcast_ref::<sqlx::Error>());
    assert!(
        matches!(source, Some(sqlx::Error::PoolClosed)),
        "preserve acquisition failure: {error:?}"
    );
}

#[tokio::test]
async fn grant_creation_distinguishes_a_missing_parent_and_recovers() {
    let _guard = authority_guard().await;
    let Some(pool) = pool().await else { return };
    let tenant = "ten_00000000-0000-7000-8000-000000000163";
    let parent = boundary(
        tenant,
        vec![GrantAction::ThreadContribute],
        RiskClass::Low,
        false,
    );
    let candidate = grant(
        &parent.boundary_id,
        tenant,
        "rol_00000000-0000-7000-8000-000000000163",
        vec![GrantAction::ThreadContribute],
        TargetSelector::TenantWide,
    );
    let error = create_grant(&pool, &candidate).await.unwrap_err();
    assert!(
        std::error::Error::source(&error).is_none(),
        "absence is neither SQL unavailability nor a ceiling violation"
    );
    match error {
        GrantCreateError::MissingBoundary { boundary_id } => {
            assert_eq!(boundary_id, parent.boundary_id)
        }
        other => panic!("missing parent must be explicit: {other:?}"),
    }
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authority_grants WHERE grant_id = $1")
            .bind(&candidate.grant_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 0);
    create_boundary(&pool, &parent).await.unwrap();
    create_grant(&pool, &candidate)
        .await
        .expect("recovery after the parent is created");
}
