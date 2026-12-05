//! Actual private issuance; enrollment's Handle parent is explicitly fixture DATA.

use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::mailbox::ledger;
use serde_json::{json, Value};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

mod expiry;

async fn run(pool: &PgPool, request: Request) -> Result<Outcome, Error> {
    transact_with_error(
        pool,
        &[(request.tenant, GuardMode::Exclusive)],
        Limits::default(),
        move |context| Box::pin(async move { issue_in_tx(context, &request).await }),
    )
    .await
}
async fn snapshot(pool: &PgPool, request: &Request) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('grants',(SELECT jsonb_agg(to_jsonb(g) ORDER BY grant_id) FROM authority_grants g WHERE tenant_id=$1),'effects',(SELECT jsonb_agg(to_jsonb(e) ORDER BY record_id) FROM administrative_effects e WHERE tenant_id=$1),'admissions',(SELECT jsonb_agg(to_jsonb(a) ORDER BY record_id) FROM authorization_records a WHERE tenant_id=$1),'root',(SELECT jsonb_agg(to_jsonb(s) ORDER BY audit_id) FROM site_audit s WHERE target->>'tenant_id'=$1 AND action='mailbox_handle_grant_issue'))")
        .bind(request.tenant.to_string()).fetch_one(pool).await.unwrap()
}
async fn summary(pool: &PgPool, tenant: TenantId) -> Value {
    serde_json::to_value(
        ledger::usage::read_in_tx(pool, &tenant.to_string())
            .await
            .unwrap(),
    )
    .unwrap()
}
fn rollback() -> Error {
    sqlx::Error::Protocol("owned Handle caller rollback".into()).into()
}

pub(crate) async fn additional_handle_grants(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
) {
    let GrantSubject::Human(human) = administrator else {
        panic!("actual enrolled human")
    };
    let GrantSubject::Role(recipient) = role else {
        panic!("own recipient role")
    };
    let at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let mut request = Request {
        tenant,
        principal: *human,
        recipient: *recipient,
        request: EventId::new(),
        requested_expires_at: crate::db::decode_utc_timestamp(
            at + Duration::hours(1) + Duration::nanoseconds(123),
            "requested_expires_at",
        )
        .unwrap(),
        reason: AdministrativeReason::new(
            "Explicit additional Handle mandate; no Send or execution permission",
        )
        .unwrap(),
    };
    let amounts = summary(pool, tenant).await;
    // Independent administration: the enrolled human keeps a live own Send
    // grant, and the actual specific root cap from the preceding helper.
    let before = snapshot(pool, &request).await;
    let probe = request.clone();
    let denied:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move {
        sqlx::query("UPDATE authority_grants SET status='revoked' WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
            .bind(tenant.to_string()).bind(probe.principal.to_string()).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
        let subject=GrantSubject::Human(probe.principal);
        let at=context.database_now_utc().await?;
        let send=authority::authorize_in_tx(context.connection(tenant,GuardMode::Exclusive)?,&CommandAuthz {
            actor:actor_handle_for_subject(&subject),principal:subject,delegation:None,
            action:GrantAction::MessageSend,target:ResourceTarget::Tenant {tenant_id:tenant},
        },at).await?;
        assert!(matches!(send,AuthorizationOutcome::Allowed {..}),"the independent own Send premise must really remain live");
        let result=issue_in_tx(context,&probe).await?;
        assert!(matches!(result.change,Change::Denied {..}),"live Send and root must never replace current administration: {result:?}");
        Err(rollback())
    })).await;
    assert!(denied.is_err());
    assert_eq!(snapshot(pool, &request).await, before);

    let reason =
        site::Reason::new("Explicit root capability controls for additional Handle issuance")
            .unwrap();
    let caps:Vec<String>=sqlx::query_scalar("SELECT grant_id FROM site_grants WHERE subject_kind='human' AND subject_id=$1 AND 'mailbox_handle_grant_issue'=ANY(actions) AND status='active'")
        .bind(human.to_string()).fetch_all(pool).await.unwrap();
    assert!(
        !caps.is_empty(),
        "the preceding protected operator setup created the specific root capability"
    );
    for id in caps {
        site::disable_grant(pool, &id, site::Disable::Revoke, &reason)
            .await
            .unwrap();
    }
    let denied = run(pool, request.clone()).await.unwrap();
    assert!(matches!(denied.change, Change::Denied { .. }));
    assert!(denied.site_audit_id.is_some());
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM authority_grants WHERE grant_id=$1)")
            .bind(grant_id(&request))
            .fetch_one(pool)
            .await
            .unwrap();
    assert!(
        !exists,
        "tenant administration never supplies independent root consent"
    );
    let scope = site::Scope {
        actions: vec![site::Action::MailboxHandleGrantIssue],
        valid_from: crate::db::decode_utc_timestamp(at - Duration::seconds(1), "valid_from")
            .unwrap(),
        expires_at: crate::db::decode_utc_timestamp(at + Duration::hours(1), "expires_at").unwrap(),
    };
    let root = site::issue_boundary(pool, &scope, &reason).await.unwrap();
    site::issue_grant(
        pool,
        root.result["boundary_id"].as_str().unwrap(),
        administrator,
        &scope,
        &reason,
    )
    .await
    .unwrap();
    let mut foreign = request.clone();
    foreign.principal = HumanPrincipalId::new();
    assert!(matches!(
        run(pool, foreign).await,
        Err(Error::UnknownIssuer)
    ));
    let mut missing = request.clone();
    missing.recipient = AgentRoleId::new();
    let missing = run(pool, missing).await.unwrap();
    assert!(matches!(
        missing.change,
        Change::Refused {
            code: AdministrativeRefusal::NotFound,
            ..
        }
    ));
    let probe = request.clone();
    let boundary:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move {
        sqlx::query("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions-'message_handle' WHERE tenant_id=$1 AND status='active'")
            .bind(tenant.to_string()).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
        let result=issue_in_tx(context,&probe).await?;
        assert!(matches!(result.change,Change::Refused {code:AdministrativeRefusal::Unauthorized,..}));
        Err(rollback())
    })).await;
    assert!(boundary.is_err());

    // Every provisional write, including all actual admissions and root audit,
    // belongs to the outer caller. No helper-owned commit survives its error.
    let before = snapshot(pool, &request).await;
    let probe = request.clone();
    let rolled: Result<(), Error> = transact_with_error(
        pool,
        &[(tenant, GuardMode::Exclusive)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                let result = issue_in_tx(context, &probe).await?;
                assert!(matches!(result.change, Change::Issued(_)));
                Err(rollback())
            })
        },
    )
    .await;
    assert!(rolled.is_err());
    assert_eq!(snapshot(pool, &request).await, before);

    let at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let expiry = at + Duration::seconds(3);
    request.requested_expires_at = crate::db::decode_utc_timestamp(
        expiry + Duration::nanoseconds(123),
        "requested_expires_at",
    )
    .unwrap();
    let issued = run(pool, request.clone()).await.unwrap();
    let Change::Issued(grant) = &issued.change else {
        panic!("actual conjunction issues H: {issued:?}")
    };
    assert_eq!(grant.actions, vec![GrantAction::MessageHandle]);
    assert_eq!(grant.issuer, *human);
    assert_eq!(grant.subject, role.clone());
    assert_eq!(grant.selector, TargetSelector::TenantWide);
    assert!(!grant.delegable);
    assert_eq!(
        grant.expires_at,
        canonical(request.requested_expires_at).unwrap()
    );
    assert_ne!(
        grant.expires_at, request.requested_expires_at,
        "submitted nanoseconds are not stored issuance precision"
    );
    let clocks:(OffsetDateTime,OffsetDateTime,OffsetDateTime,Value,String,String)=sqlx::query_as("SELECT a.decided_at,e.effected_at,s.decided_at,e.outcome,s.outcome,a.action FROM authorization_records a JOIN administrative_effects e USING(tenant_id,record_id) JOIN site_audit s ON s.audit_id=$3 WHERE a.tenant_id=$1 AND a.record_id=$2")
        .bind(tenant.to_string()).bind(issued.authorization_record_id.as_ref().unwrap()).bind(issued.site_audit_id.as_ref().unwrap()).fetch_one(pool).await.unwrap();
    for at in [clocks.0, clocks.1, clocks.2] {
        assert_eq!(
            grant.valid_from.unix_nanoseconds(),
            at.unix_timestamp_nanos()
        );
    }
    assert_eq!(clocks.3, json!({"kind":"applied"}));
    assert_eq!(clocks.4, "applied");
    assert_eq!(clocks.5, "tenant_admin");
    let submitted_expiry: String = sqlx::query_scalar(
        "SELECT operation->>'requested_expires_at' FROM administrative_effects
         WHERE tenant_id = $1 AND record_id = $2",
    )
    .bind(tenant.to_string())
    .bind(issued.authorization_record_id.as_ref().unwrap())
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(json!(submitted_expiry), json!(request.requested_expires_at));
    let existing = run(pool, request.clone()).await.unwrap();
    assert_eq!(existing.change, Change::Existing(grant.clone()));
    for reason_change in [false, true] {
        let mut conflict = request.clone();
        if reason_change {
            conflict.reason = AdministrativeReason::new("Different original reason").unwrap();
        } else {
            conflict.requested_expires_at = crate::db::decode_utc_timestamp(
                expiry + Duration::nanoseconds(124),
                "requested_expires_at",
            )
            .unwrap();
            assert_eq!(
                canonical(conflict.requested_expires_at),
                Some(grant.expires_at)
            );
        }
        let result = run(pool, conflict).await.unwrap();
        assert!(matches!(
            result.change,
            Change::Refused {
                code: AdministrativeRefusal::InvalidTransition,
                ..
            }
        ));
    }
    let applied:i64=sqlx::query_scalar("SELECT count(*) FROM administrative_effects WHERE tenant_id=$1 AND operation->>'kind'='mailbox_handle_grant_issue' AND operation->>'request_id'=$2 AND outcome->>'kind'='applied'")
        .bind(tenant.to_string()).bind(request.request.to_string()).fetch_one(pool).await.unwrap();
    assert_eq!(applied, 1);
    let before = snapshot(pool, &request).await;
    // Independent surviving evidence: root Applied alone, or tenant NoOp
    // alone, must prevent a second issuance when BOTH primary children vanish.
    for root_only in [true, false] {
        let (probe, id, root_id) = (
            request.clone(),
            issued.authorization_record_id.clone().unwrap(),
            issued.site_audit_id.clone().unwrap(),
        );
        let refused:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move {
            let conn=context.connection(tenant,GuardMode::Exclusive)?;
            sqlx::query("DELETE FROM authority_grants WHERE tenant_id=$1 AND grant_id=$2").bind(tenant.to_string()).bind(grant_id(&probe)).execute(&mut *conn).await?;
            sqlx::query("DELETE FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2").bind(tenant.to_string()).bind(id).execute(&mut *conn).await?;
            if root_only {
                sqlx::query("DELETE FROM administrative_effects WHERE tenant_id=$1 AND operation->>'kind'='mailbox_handle_grant_issue' AND operation->>'request_id'=$2 AND outcome->>'kind'='no_op'")
                    .bind(tenant.to_string()).bind(probe.request.to_string()).execute(&mut *conn).await?;
            } else {
                sqlx::query("DELETE FROM site_audit WHERE audit_id=$1").bind(root_id).execute(&mut *conn).await?;
            }
            let expires_at = crate::db::encode_utc_timestamp(canonical(probe.requested_expires_at).unwrap())?;
            let future:bool=sqlx::query_scalar("SELECT clock_timestamp()<$1").bind(expires_at).fetch_one(&mut *conn).await?;
            assert!(future,"the broken path would really be able to issue a new finite grant");
            let result=issue_in_tx(context,&probe).await?;
            assert!(matches!(result.change,Change::Refused {code:AdministrativeRefusal::InvalidTransition,..}),"surviving original history (root_only={root_only}) must prevent fresh permission when grant and Applied receipt are both missing: {result:?}");
            let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM authority_grants WHERE tenant_id=$1 AND grant_id=$2)").bind(tenant.to_string()).bind(grant_id(&probe)).fetch_one(context.connection(tenant,GuardMode::Exclusive)?).await?;
            assert!(!exists);
            Err(rollback())
        })).await;
        assert!(refused.is_err());
        assert_eq!(snapshot(pool, &request).await, before);
    }
    for child in ["grant", "effect", "root"] {
        let (probe, id, root_id) = (
            request.clone(),
            issued.authorization_record_id.clone().unwrap(),
            issued.site_audit_id.clone().unwrap(),
        );
        let refused:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move {
            let conn=context.connection(tenant,GuardMode::Exclusive)?;
            match child {
                "grant"=>{sqlx::query("DELETE FROM authority_grants WHERE tenant_id=$1 AND grant_id=$2").bind(tenant.to_string()).bind(grant_id(&probe)).execute(&mut *conn).await?;},
                "effect"=>{sqlx::query("DELETE FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2").bind(tenant.to_string()).bind(id).execute(&mut *conn).await?;},
                "root"=>{sqlx::query("DELETE FROM site_audit WHERE audit_id=$1").bind(root_id).execute(&mut *conn).await?;},
                _=>unreachable!(),
            }
            let result=issue_in_tx(context,&probe).await?;
            assert!(matches!(result.change,Change::Refused {code:AdministrativeRefusal::InvalidTransition,..}),"missing {child} must refuse, never repair: {result:?}");
            let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM authority_grants WHERE tenant_id=$1 AND grant_id=$2)").bind(tenant.to_string()).bind(grant_id(&probe)).fetch_one(context.connection(tenant,GuardMode::Exclusive)?).await?;
            assert_eq!(exists,child!="grant");
            Err(rollback())
        })).await;
        assert!(refused.is_err());
        assert_eq!(snapshot(pool, &request).await, before);
    }
    let probe = request.clone();
    let revoked:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move {
        sqlx::query("UPDATE authority_grants SET status='revoked' WHERE tenant_id=$1 AND grant_id=$2").bind(tenant.to_string()).bind(grant_id(&probe)).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
        let result=issue_in_tx(context,&probe).await?;
        assert!(matches!(result.change,Change::Existing(ref grant) if grant.status==GrantStatus::Revoked));
        Err(rollback())
    })).await;
    assert!(revoked.is_err());
    assert_eq!(snapshot(pool, &request).await, before);
    for site_fault in [false, true] {
        let (table, when) = if site_fault {
            ("site_audit", "NEW.action='mailbox_handle_grant_issue'")
        } else {
            (
                "administrative_effects",
                "NEW.operation->>'kind'='mailbox_handle_grant_issue'",
            )
        };
        sqlx::query("CREATE FUNCTION test_handle_grant_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned Handle grant final write fault'; END $$").execute(pool).await.unwrap();
        sqlx::query(&format!("CREATE TRIGGER test_handle_grant_fault BEFORE INSERT ON {table} FOR EACH ROW WHEN ({when}) EXECUTE FUNCTION test_handle_grant_fault()" )).execute(pool).await.unwrap();
        let mut next = request.clone();
        next.request = EventId::new();
        next.requested_expires_at =
            crate::db::decode_utc_timestamp(at + Duration::hours(1), "requested_expires_at")
                .unwrap();
        let before = snapshot(pool, &next).await;
        let fault = run(pool, next.clone()).await;
        assert!(
            matches!(&fault,Err(Error::Site(site::Error::Sql(e))) if site_fault&&e.to_string().contains("owned Handle grant final write fault"))
                || matches!(&fault,Err(Error::Guard(GuardError::Storage(e))) if !site_fault&&e.to_string().contains("owned Handle grant final write fault")),
            "preserve original error and whole rollback: {fault:?}"
        );
        sqlx::query(&format!("DROP TRIGGER test_handle_grant_fault ON {table}"))
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("DROP FUNCTION test_handle_grant_fault()")
            .execute(pool)
            .await
            .unwrap();
        assert_eq!(snapshot(pool, &next).await, before);
    }
    expiry::administrator_across_site_wait(pool, &request).await;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let expired: bool = sqlx::query_scalar(
            "SELECT clock_timestamp()>=expires_at FROM authority_grants WHERE grant_id=$1",
        )
        .bind(&grant.grant_id)
        .fetch_one(pool)
        .await
        .unwrap();
        if expired {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(
        run(pool, request.clone()).await.unwrap().change,
        Change::Existing(grant.clone()),
        "historical expiry is not renewal"
    );
    assert_eq!(
        summary(pool, tenant).await,
        amounts,
        "additional H grants never reset old holds, spend or unknowns"
    );
    println!("additional Handle grant witness: actual enrolled human/root/admin/parent conjunction; own live Send cannot replace admin; H-only canonical grant/effect/site-audit same instant; caller and final-effect/root-audit faults roll back whole transaction; once replay/conflicts/missing grant/effect/root history refuse repair, expired/revoked grants never renew; old unknown summary unchanged");
}
