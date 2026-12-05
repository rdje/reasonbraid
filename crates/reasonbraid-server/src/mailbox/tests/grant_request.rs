//! Prepared request/once-receipt DATA, never an actual Handle grant writer.

use crate::authority::{
    self,
    transaction::{acquire_in_tx, database_now_utc_in_tx},
    CommandAuthz, GuardMode,
};
use crate::site_authority::{self as site, Action, Scope};
use reasonbraid_core::{
    actor_handle_for_subject, AdministrativeEffectRecord, AdministrativeOperation,
    AdministrativeOutcome, AdministrativeReason, AgentRoleId, EventId, GrantAction, GrantSubject,
    ResourceTarget, TenantId,
};
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Transaction};
use time::{Duration, OffsetDateTime};

async fn simulated_effect(
    tx: &mut Transaction<'_, Postgres>,
    tenant: TenantId,
    caller: &GrantSubject,
    operation: &AdministrativeOperation,
    outcome: AdministrativeOutcome,
) -> Result<String, sqlx::Error> {
    let at = database_now_utc_in_tx(tx).await?;
    let admitted = authority::authorize_in_tx(
        &mut **tx,
        &CommandAuthz {
            actor: actor_handle_for_subject(caller),
            principal: caller.clone(),
            delegation: None,
            action: GrantAction::TenantAdmin,
            target: ResourceTarget::Tenant { tenant_id: tenant },
        },
        at,
    )
    .await?;
    let authority::AuthorizationOutcome::Allowed {
        record_id,
        decided_at,
        ..
    } = admitted
    else {
        panic!("actual fixture admin is live")
    };
    // Simulated receipt storage only, on an always-rolled-back owned fixture.
    // No Handle grant, root/tenant issuance admission or execution is asserted.
    authority::record_administrative_effect_in_tx(
        tx,
        &AdministrativeEffectRecord {
            record_id: record_id.parse().unwrap(),
            tenant_id: tenant,
            operation: operation.clone(),
            submitted_reason: Some(
                AdministrativeReason::new("Simulated receipt DATA only; no Handle grant issued")
                    .unwrap(),
            ),
            outcome,
            effected_at: decided_at,
        },
    )
    .await?;
    Ok(record_id)
}

pub(crate) async fn prepared_request_receipts(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
    transport: (&reqwest::Client, &str),
) {
    let before: Value = sqlx::query_scalar(
        "SELECT to_jsonb(b) FROM enrollment_boundaries b WHERE tenant_id=$1 AND status='active'",
    )
    .bind(tenant.to_string())
    .fetch_one(pool)
    .await
    .unwrap();
    let at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let expires_at =
        crate::db::decode_utc_timestamp(at + Duration::hours(1), "expires_at").unwrap();
    let scope = Scope {
        actions: vec![Action::MailboxHandleGrantIssue],
        valid_from: crate::db::decode_utc_timestamp(at - Duration::seconds(1), "valid_from")
            .unwrap(),
        expires_at,
    };
    let reason = site::Reason::new(
        "Prepare explicitly rooted Handle issuer capability; no role grant issued",
    )
    .unwrap();
    let boundary = site::issue_boundary(pool, &scope, &reason).await.unwrap();
    let issued = site::issue_grant(
        pool,
        boundary.result["boundary_id"].as_str().unwrap(),
        administrator,
        &scope,
        &reason,
    )
    .await
    .unwrap();
    assert_eq!(
        issued.result["scope"]["actions"],
        json!(["mailbox_handle_grant_issue"]),
        "actual protected operator APIs can store the exact new capability"
    );
    let response = transport
        .0
        .post(format!("{}/v1/enrollments", transport.1))
        .json(&json!({"kind":"human","name":"grant-request-foreign-tenant"}))
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success());
    let human: Value = response.json().await.unwrap();
    let foreign: TenantId = human["tenant_id"].as_str().unwrap().parse().unwrap();
    let foreign_admin =
        GrantSubject::Human(human["principal_id"].as_str().unwrap().parse().unwrap());
    let response = transport
        .0
        .post(format!("{}/v1/enrollments", transport.1))
        .json(&json!({"kind":"role","name":"grant-request-foreign-role","tenant_id":foreign}))
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success());
    let foreign_role: Value = response.json().await.unwrap();
    let foreign_role: AgentRoleId = foreign_role["principal_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let grants: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authority_grants WHERE tenant_id=ANY($1)")
            .bind(vec![tenant.to_string(), foreign.to_string()])
            .fetch_one(pool)
            .await
            .unwrap();
    let event = EventId::new();
    let operation = AdministrativeOperation::MailboxHandleGrantIssue {
        recipient_role: role.id_string().parse().unwrap(),
        request_id: event,
        requested_expires_at: expires_at,
    };
    let mut a = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut a, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let id = simulated_effect(
        &mut a,
        tenant,
        administrator,
        &operation,
        AdministrativeOutcome::Applied {},
    )
    .await
    .unwrap();
    let saved: Value = sqlx::query_scalar(
        "SELECT operation FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2",
    )
    .bind(tenant.to_string())
    .bind(id)
    .fetch_one(&mut *a)
    .await
    .unwrap();
    assert_eq!(
        serde_json::from_value::<AdministrativeOperation>(saved).unwrap(),
        operation
    );
    sqlx::query("SAVEPOINT duplicate_grant_request")
        .execute(&mut *a)
        .await
        .unwrap();
    let duplicate = simulated_effect(
        &mut a,
        tenant,
        administrator,
        &operation,
        AdministrativeOutcome::Applied {},
    )
    .await
    .expect_err("one tenant/request must never have a second Applied grant receipt");
    assert_eq!(
        duplicate.as_database_error().unwrap().code().as_deref(),
        Some("23505")
    );
    assert_eq!(
        duplicate.as_database_error().unwrap().constraint(),
        Some("administrative_effects_mailbox_grant_request_applied")
    );
    sqlx::query("ROLLBACK TO SAVEPOINT duplicate_grant_request")
        .execute(&mut *a)
        .await
        .unwrap();
    sqlx::query("RELEASE SAVEPOINT duplicate_grant_request")
        .execute(&mut *a)
        .await
        .unwrap();
    for _ in 0..2 {
        simulated_effect(
            &mut a,
            tenant,
            administrator,
            &operation,
            AdministrativeOutcome::NoOp {
                detail: AdministrativeReason::new(
                    "Simulated reconciliation receipt, no grant created",
                )
                .unwrap(),
            },
        )
        .await
        .unwrap();
    }
    let counts:(i64,i64)=sqlx::query_as("SELECT count(*) FILTER(WHERE outcome->>'kind'='applied'),count(*) FILTER(WHERE outcome->>'kind'='no_op') FROM administrative_effects WHERE tenant_id=$1 AND operation->>'kind'='mailbox_handle_grant_issue' AND operation->>'request_id'=$2")
        .bind(tenant.to_string()).bind(event.to_string()).fetch_one(&mut *a).await.unwrap();
    assert_eq!(
        counts,
        (1, 2),
        "NoOp attempts never replace or duplicate original Applied history"
    );
    let another = AdministrativeOperation::MailboxHandleGrantIssue {
        recipient_role: role.id_string().parse().unwrap(),
        request_id: EventId::new(),
        requested_expires_at: expires_at,
    };
    simulated_effect(
        &mut a,
        tenant,
        administrator,
        &another,
        AdministrativeOutcome::Applied {},
    )
    .await
    .unwrap();
    // Keep A's receipt uncommitted while B uses the SAME request id, so an
    // accidentally global unique index would block/fail rather than pass.
    let mut b = crate::db::begin(pool).await.unwrap();
    sqlx::query("SET LOCAL lock_timeout='2s'")
        .execute(&mut *b)
        .await
        .unwrap();
    acquire_in_tx(&mut b, foreign, GuardMode::Exclusive)
        .await
        .unwrap();
    let foreign_operation = AdministrativeOperation::MailboxHandleGrantIssue {
        recipient_role: foreign_role,
        request_id: event,
        requested_expires_at: expires_at,
    };
    simulated_effect(
        &mut b,
        foreign,
        &foreign_admin,
        &foreign_operation,
        AdministrativeOutcome::Applied {},
    )
    .await
    .unwrap();
    b.rollback().await.unwrap();
    a.rollback().await.unwrap();
    let after: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authority_grants WHERE tenant_id=ANY($1)")
            .bind(vec![tenant.to_string(), foreign.to_string()])
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(after, grants);
    let after: Value = sqlx::query_scalar(
        "SELECT to_jsonb(b) FROM enrollment_boundaries b WHERE tenant_id=$1 AND status='active'",
    )
    .bind(tenant.to_string())
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(after, before);
    let default_handles:bool=sqlx::query_scalar("SELECT permitted_actions @> '[\"message_handle\"]'::jsonb FROM enrollment_boundaries WHERE tenant_id=$1 AND status='active'")
        .bind(foreign.to_string()).fetch_one(pool).await.unwrap();
    assert!(!default_handles, "new defaults remain unchanged");
    println!("prepared Handle request witness: explicit protected site capability stores new action; strict effect readback; duplicate Applied23505, repeated NoOp/different request and simultaneous foreign same id allowed; all simulated receipts rolled back, no Handle grant or boundary change");
}
