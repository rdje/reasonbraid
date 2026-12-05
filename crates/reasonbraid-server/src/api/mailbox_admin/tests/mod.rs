//! The live router, actual current principal/root/admin and committed receipts.

use super::*;
pub(crate) mod policy;
pub(crate) mod policy_configuration;
use reasonbraid_core::{AuthorityGrant, GrantAction};
use time::{format_description::well_known::Rfc3339, macros::offset, Duration, OffsetDateTime};

async fn post(
    client: &reqwest::Client,
    base: &str,
    principal: Option<&GrantSubject>,
    body: &Value,
) -> reqwest::Response {
    let mut request = client
        .post(format!("{base}/v1/admin/mailbox/handle-grants"))
        .json(body);
    if let Some(principal) = principal {
        request = request.header(PRINCIPAL_HEADER, principal.id_string());
    }
    request.send().await.unwrap()
}
async fn rows(pool: &PgPool, tenant: TenantId) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('grants',(SELECT jsonb_agg(to_jsonb(g) ORDER BY grant_id) FROM authority_grants g WHERE tenant_id=$1),'effects',(SELECT jsonb_agg(to_jsonb(e) ORDER BY record_id) FROM administrative_effects e WHERE tenant_id=$1),'admissions',(SELECT jsonb_agg(to_jsonb(a) ORDER BY record_id) FROM authorization_records a WHERE tenant_id=$1),'root',(SELECT jsonb_agg(to_jsonb(s) ORDER BY audit_id) FROM site_audit s WHERE target->>'tenant_id'=$1 AND action='mailbox_handle_grant_issue'))")
        .bind(tenant.to_string()).fetch_one(pool).await.unwrap()
}

pub(crate) async fn public_handle_grants(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
    transport: (&reqwest::Client, &str),
) {
    let (client, base) = transport;
    let at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let expiry = at + Duration::minutes(5) + Duration::nanoseconds(123);
    let event = EventId::new();
    let body = json!({"tenant_id":tenant,"recipient_role":role.id_string(),"request_id":event,
        "requested_expires_at":expiry.format(&Rfc3339).unwrap(),"reason":"Explicit public additional Handle request"});
    assert_eq!(post(client, base, None, &body).await.status(), 401);
    assert_eq!(post(client, base, Some(role), &body).await.status(), 403);
    let unknown = GrantSubject::Human(HumanPrincipalId::new());
    assert_eq!(
        post(client, base, Some(&unknown), &body).await.status(),
        403
    );
    let foreign: TenantId = sqlx::query_scalar::<_, String>(
        "SELECT tenant_id FROM tenants WHERE tenant_id<>$1 LIMIT 1",
    )
    .bind(tenant.to_string())
    .fetch_one(pool)
    .await
    .unwrap()
    .parse()
    .unwrap();
    let mut denied_bodies = Vec::new();
    for target in [foreign, TenantId::new()] {
        let mut foreign_body = body.clone();
        foreign_body["tenant_id"] = json!(target);
        let response = post(client, base, Some(administrator), &foreign_body).await;
        assert_eq!(
            response.status(),
            403,
            "actual own-human route must precede a foreign/nonexistent body tenant's guard"
        );
        assert!(!response
            .headers()
            .contains_key("x-reasonbraid-authorization"));
        assert!(!response.headers().contains_key("x-reasonbraid-site-audit"));
        denied_bodies.push(response.json::<Value>().await.unwrap());
    }
    assert_eq!(
        denied_bodies[0], denied_bodies[1],
        "no tenant existence oracle through the guard-anchor FK"
    );
    let malformed = client
        .post(format!("{base}/v1/admin/mailbox/handle-grants"))
        .header(PRINCIPAL_HEADER, administrator.id_string())
        .header("content-type", "application/json")
        .body("{\"")
        .send()
        .await
        .unwrap();
    assert_eq!(malformed.status(), 400);
    assert_eq!(
        malformed.json::<Value>().await.unwrap()["code"],
        "invalid_command"
    );
    for (key, value) in [
        ("issuer", json!(administrator.id_string())),
        ("actions", json!(["message_send"])),
        ("request_id", json!(role.id_string())),
        ("recipient_role", json!(administrator.id_string())),
        ("requested_expires_at", json!("invalid timestamp")),
    ] {
        let mut invalid = body.clone();
        invalid[key] = value;
        let response = post(client, base, Some(administrator), &invalid).await;
        assert_eq!(response.status(), 422, "strict submitted {key}");
        assert_eq!(
            response.json::<Value>().await.unwrap()["code"],
            "invalid_command"
        );
    }
    let amounts = serde_json::to_value(
        crate::mailbox::ledger::usage::read_in_tx(pool, &tenant.to_string())
            .await
            .unwrap(),
    )
    .unwrap();
    let issued = post(client, base, Some(administrator), &body).await;
    assert_eq!(issued.status(), 201);
    let admission = issued.headers()["x-reasonbraid-authorization"]
        .to_str()
        .unwrap()
        .to_owned();
    let root = issued.headers()["x-reasonbraid-site-audit"]
        .to_str()
        .unwrap()
        .to_owned();
    let issued: Value = issued.json().await.unwrap();
    assert_eq!(issued["tenant_id"], json!(tenant));
    assert_eq!(issued["request_id"], json!(event));
    assert_eq!(issued["outcome"], "issued");
    let grant: AuthorityGrant = serde_json::from_value(issued["grant"].clone()).unwrap();
    assert_eq!(grant.issuer.to_string(), administrator.id_string());
    assert_eq!(grant.actions, vec![GrantAction::MessageHandle]);
    assert!(!grant.delegable);
    assert_eq!(
        grant.expires_at.unix_nanoseconds(),
        expiry.unix_timestamp_nanos().div_euclid(1_000) * 1_000
    );
    let committed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM authority_grants g JOIN administrative_effects e ON e.tenant_id=g.tenant_id AND e.record_id=$3 JOIN site_audit s ON s.audit_id=$4 WHERE g.tenant_id=$1 AND g.grant_id=$2 AND g.valid_from=e.effected_at AND g.valid_from=s.decided_at AND e.outcome->>'kind'='applied' AND s.outcome='applied')")
        .bind(tenant.to_string()).bind(&grant.grant_id).bind(admission).bind(root).fetch_one(pool).await.unwrap();
    assert!(
        committed,
        "successful wire receipts already name committed grant/effect/root rows"
    );
    let mut equivalent = body.clone();
    equivalent["requested_expires_at"] =
        json!(expiry.to_offset(offset!(+2)).format(&Rfc3339).unwrap());
    let existing = post(client, base, Some(administrator), &equivalent).await;
    assert_eq!(existing.status(), 200);
    assert!(existing
        .headers()
        .contains_key("x-reasonbraid-authorization"));
    assert!(existing.headers().contains_key("x-reasonbraid-site-audit"));
    let existing: Value = existing.json().await.unwrap();
    assert_eq!(existing["outcome"], "existing");
    assert_eq!(existing["grant"], issued["grant"]);
    for (field, changed) in [
        ("reason", json!("Different original specification")),
        (
            "requested_expires_at",
            json!((expiry + Duration::nanoseconds(1))
                .format(&Rfc3339)
                .unwrap()),
        ),
    ] {
        let mut conflict = body.clone();
        conflict[field] = changed;
        assert_eq!(
            post(client, base, Some(administrator), &conflict)
                .await
                .status(),
            409,
            "changed original {field}"
        );
    }
    let mut invalid = body.clone();
    invalid["request_id"] = json!(EventId::new());
    let parent_expiry: OffsetDateTime = sqlx::query_scalar(
        "SELECT expires_at FROM enrollment_boundaries WHERE tenant_id=$1 AND status='active'",
    )
    .bind(tenant.to_string())
    .fetch_one(pool)
    .await
    .unwrap();
    invalid["requested_expires_at"] = json!((parent_expiry + Duration::microseconds(1))
        .format(&Rfc3339)
        .unwrap());
    let invalid = post(client, base, Some(administrator), &invalid).await;
    assert_eq!(
        invalid.status(),
        400,
        "a public request cannot exceed its actual tenant parent window"
    );
    assert!(invalid
        .headers()
        .contains_key("x-reasonbraid-authorization"));

    // Existing public revocation removes the actual site capability; tenancy
    // and its live administrator remain. This is not a synthetic HTTP denial.
    let caps:Vec<String>=sqlx::query_scalar("SELECT grant_id FROM site_grants WHERE subject_kind='human' AND subject_id=$1 AND status='active' AND 'mailbox_handle_grant_issue'=ANY(actions)")
        .bind(administrator.id_string()).fetch_all(pool).await.unwrap();
    assert!(!caps.is_empty());
    let reason = site::Reason::new("Public route current root capability control").unwrap();
    for id in caps {
        site::disable_grant(pool, &id, site::Disable::Revoke, &reason)
            .await
            .unwrap();
    }
    let mut no_root = body.clone();
    no_root["request_id"] = json!(EventId::new());
    let denied = post(client, base, Some(administrator), &no_root).await;
    assert_eq!(denied.status(), 403);
    assert!(denied.headers().contains_key("x-reasonbraid-site-audit"));
    // Current authority is also required on exact historical reconciliation.
    assert_eq!(
        post(client, base, Some(administrator), &body)
            .await
            .status(),
        403
    );
    let scope = site::Scope {
        actions: vec![site::Action::MailboxHandleGrantIssue],
        valid_from: crate::db::decode_utc_timestamp(at - Duration::seconds(1), "valid_from")
            .unwrap(),
        expires_at: crate::db::decode_utc_timestamp(at + Duration::hours(1), "expires_at").unwrap(),
    };
    let parent = site::issue_boundary(pool, &scope, &reason).await.unwrap();
    site::issue_grant(
        pool,
        parent.result["boundary_id"].as_str().unwrap(),
        administrator,
        &scope,
        &reason,
    )
    .await
    .unwrap();

    sqlx::query("CREATE FUNCTION test_public_handle_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned public Handle audit fault'; END $$").execute(pool).await.unwrap();
    sqlx::query("CREATE TRIGGER test_public_handle_fault BEFORE INSERT ON site_audit FOR EACH ROW WHEN (NEW.action='mailbox_handle_grant_issue') EXECUTE FUNCTION test_public_handle_fault()")
        .execute(pool).await.unwrap();
    let before = rows(pool, tenant).await;
    let mut failed = body.clone();
    failed["request_id"] = json!(EventId::new());
    let fault = post(client, base, Some(administrator), &failed).await;
    assert_eq!(fault.status(), 500);
    assert!(!fault.headers().contains_key("x-reasonbraid-authorization"));
    assert!(!fault.headers().contains_key("x-reasonbraid-site-audit"));
    assert_eq!(
        fault.json::<Value>().await.unwrap()["code"],
        "dependency_unavailable"
    );
    sqlx::query("DROP TRIGGER test_public_handle_fault ON site_audit")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION test_public_handle_fault()")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        rows(pool, tenant).await,
        before,
        "failed final audit rolls back grant/admissions/effect without an advertised receipt"
    );
    assert_eq!(
        serde_json::to_value(
            crate::mailbox::ledger::usage::read_in_tx(pool, &tenant.to_string())
                .await
                .unwrap()
        )
        .unwrap(),
        amounts
    );
    println!("public Handle grant witness: actual HTTP201 issue/200 exact reconciliation with committed tenant/site receipt headers, 409 changed reason, 401 missing identity/403 Role and unknown human/current root absence, strict issuer/actions/id422 and parent window400; final audit fault500 whole rollback/no receipts, old holds unchanged; dev header and inherited Handle parent fixture are not G6/new-enrollment proof");
}
