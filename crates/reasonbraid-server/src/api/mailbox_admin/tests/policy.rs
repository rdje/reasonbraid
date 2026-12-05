use super::*;
use crate::authority::transaction::acquire_in_tx;
use crate::mailbox::policy::{Allocation, Policy};
use reasonbraid_core::{AuthorizationEvaluation, BoundaryStatus, TenantAdminInspection};

async fn read(
    client: &reqwest::Client,
    base: &str,
    role: &str,
    tenant: TenantId,
    principal: Option<&GrantSubject>,
) -> reqwest::Response {
    let mut request = client
        .get(format!("{base}/v1/admin/mailbox/policies/{role}"))
        .query(&[("tenant_id", tenant.to_string())]);
    if let Some(principal) = principal {
        request = request.header(PRINCIPAL_HEADER, principal.id_string());
    }
    request.send().await.unwrap()
}
async fn audit(
    pool: &PgPool,
    tenant: TenantId,
    response: &reqwest::Response,
) -> reasonbraid_core::AuthorizationDecisionRecord {
    let id = response.headers()["x-reasonbraid-authorization"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    crate::authority::load_tenant_authorization_record(pool, tenant, id)
        .await
        .unwrap()
        .unwrap()
}
async fn unchanged(pool: &PgPool, tenant: TenantId, role: &str) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('versions',(SELECT jsonb_agg(to_jsonb(p) ORDER BY policy_version) FROM mailbox_policy_versions p WHERE tenant_id=$1 AND recipient_role=$2),'allocation',(SELECT to_jsonb(a) FROM mailbox_allocations a WHERE tenant_id=$1 AND recipient_role=$2),'grants',(SELECT jsonb_agg(to_jsonb(g) ORDER BY grant_id) FROM authority_grants g WHERE tenant_id=$1),'effects',(SELECT jsonb_agg(to_jsonb(e) ORDER BY record_id) FROM administrative_effects e WHERE tenant_id=$1))")
        .bind(tenant.to_string()).bind(role).fetch_one(pool).await.unwrap()
}

pub(crate) async fn selected_policy(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
    transport: (&reqwest::Client, &str),
) {
    let (client, base) = transport;
    let recipient: AgentRoleId = role.id_string().parse().unwrap();
    let original = unchanged(pool, tenant, &role.id_string()).await;
    let amounts = serde_json::to_value(
        crate::mailbox::ledger::usage::read_in_tx(pool, &tenant.to_string())
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        read(client, base, &role.id_string(), tenant, None)
            .await
            .status(),
        401
    );
    assert_eq!(
        read(client, base, &role.id_string(), tenant, Some(role))
            .await
            .status(),
        403
    );
    let response = read(client, base, &role.id_string(), tenant, Some(administrator)).await;
    assert_eq!(response.status(), 200);
    let record = audit(pool, tenant, &response).await;
    assert!(
        matches!(record.evaluation,AuthorizationEvaluation::TenantAdminInspection {
        inspection:TenantAdminInspection::MailboxPolicy {recipient_role},boundary_status:Some(BoundaryStatus::Active),..
    } if recipient_role==recipient)
    );
    let selected: Value = response.json().await.unwrap();
    let expected:Policy=sqlx::query_as("SELECT p.* FROM mailbox_policy_versions p JOIN mailbox_allocations a USING(tenant_id,recipient_role,policy_version) WHERE p.tenant_id=$1 AND p.recipient_role=$2")
        .bind(tenant.to_string()).bind(role.id_string()).fetch_one(pool).await.unwrap();
    let allocation:Allocation=sqlx::query_as("SELECT policy_version,created_at,updated_at FROM mailbox_allocations WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(tenant.to_string()).bind(role.id_string()).fetch_one(pool).await.unwrap();
    assert_eq!(
        serde_json::from_value::<Policy>(selected["policy"].clone()).unwrap(),
        expected
    );
    assert_eq!(
        serde_json::from_value::<Allocation>(selected["allocation"].clone()).unwrap(),
        allocation
    );
    assert_eq!(selected["tenant_id"], json!(tenant));
    assert_eq!(selected["recipient_role"], json!(recipient));
    for url in [
        format!(
            "{base}/v1/admin/mailbox/policies/{}?tenant_id={tenant}",
            administrator.id_string()
        ),
        format!("{base}/v1/admin/mailbox/policies/{recipient}?tenant_id=not-a-tenant"),
        format!("{base}/v1/admin/mailbox/policies/{recipient}?tenant_id={tenant}&extra=1"),
    ] {
        let response = client
            .get(url)
            .header(PRINCIPAL_HEADER, administrator.id_string())
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 400);
        assert_eq!(
            response.json::<Value>().await.unwrap()["code"],
            "invalid_command"
        );
    }

    let human = client
        .post(format!("{base}/v1/enrollments"))
        .json(&json!({"kind":"human","name":"policy-inspection-freeze-fixture"}))
        .send()
        .await
        .unwrap();
    assert!(human.status().is_success());
    let human: Value = human.json().await.unwrap();
    let foreign: TenantId = human["tenant_id"].as_str().unwrap().parse().unwrap();
    let owner = GrantSubject::Human(human["principal_id"].as_str().unwrap().parse().unwrap());
    let peer = client
        .post(format!("{base}/v1/enrollments"))
        .json(&json!({"kind":"role","name":"unconfigured-policy-fixture","tenant_id":foreign}))
        .send()
        .await
        .unwrap();
    assert!(peer.status().is_success());
    let peer: Value = peer.json().await.unwrap();
    let peer = peer["principal_id"].as_str().unwrap();
    let mut refused = Vec::new();
    for target in [foreign, TenantId::new()] {
        let response = read(client, base, &role.id_string(), target, Some(administrator)).await;
        assert_eq!(response.status(), 403);
        assert!(!response
            .headers()
            .contains_key("x-reasonbraid-authorization"));
        refused.push(response.json::<Value>().await.unwrap());
    }
    assert_eq!(refused[0], refused[1]);
    let missing = AgentRoleId::new().to_string();
    let mut refused = Vec::new();
    for target in [peer, missing.as_str()] {
        let response = read(client, base, target, tenant, Some(administrator)).await;
        assert_eq!(response.status(), 404);
        assert!(response
            .headers()
            .contains_key("x-reasonbraid-authorization"));
        refused.push(response.json::<Value>().await.unwrap());
    }
    assert_eq!(
        refused[0], refused[1],
        "no foreign role existence disclosure"
    );
    let empty = read(client, base, peer, foreign, Some(&owner)).await;
    assert_eq!(empty.status(), 200);
    let empty: Value = empty.json().await.unwrap();
    assert!(empty["policy"].is_null());
    assert!(empty["allocation"].is_null());
    let boundary: String = sqlx::query_scalar(
        "SELECT boundary_id FROM enrollment_boundaries WHERE tenant_id=$1 AND status='active'",
    )
    .bind(foreign.to_string())
    .fetch_one(pool)
    .await
    .unwrap();
    let revoked=client.post(format!("{base}/v1/admin/boundaries/{boundary}/revoke"))
        .header(PRINCIPAL_HEADER,owner.id_string())
        .json(&json!({"tenant_id":foreign,"reason":"Freeze owned inspection fixture using the actual published revocation API"}))
        .send().await.unwrap();
    assert!(revoked.status().is_success());
    let frozen = read(client, base, peer, foreign, Some(&owner)).await;
    assert_eq!(frozen.status(), 200);
    let record = audit(pool, foreign, &frozen).await;
    assert!(
        matches!(record.evaluation,AuthorizationEvaluation::TenantAdminInspection {
        inspection:TenantAdminInspection::MailboxPolicy {recipient_role},boundary_status:Some(BoundaryStatus::Revoked),..
    } if recipient_role.to_string()==peer)
    );
    assert_eq!(
        frozen.json::<Value>().await.unwrap(),
        empty,
        "inspection preserves the frozen source status without configuring anything"
    );

    // Owned fault fixture: publish a missing mutable allocation, query it from
    // the real server, then restore its exact original row under the guard.
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mailbox_allocations WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(tenant.to_string())
        .bind(role.id_string())
        .execute(&mut *fixture)
        .await
        .unwrap();
    fixture.commit().await.unwrap();
    let broken = read(client, base, &role.id_string(), tenant, Some(administrator)).await;
    assert_eq!(broken.status(), 500);
    let record = audit(pool, tenant, &broken).await;
    assert!(
        matches!(record.evaluation,AuthorizationEvaluation::TenantAdminInspection {
        inspection:TenantAdminInspection::MailboxPolicy {recipient_role},..
    } if recipient_role==recipient)
    );
    assert_eq!(
        broken.json::<Value>().await.unwrap()["code"],
        "dependency_unavailable"
    );
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM mailbox_allocations WHERE tenant_id=$1 AND recipient_role=$2",
    )
    .bind(tenant.to_string())
    .bind(role.id_string())
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        count, 0,
        "incomplete history must not manufacture an unconfigured version or repair the pointer"
    );
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_allocations(tenant_id,recipient_role,policy_version,created_at,updated_at) VALUES($1,$2,$3,$4,$5)")
        .bind(tenant.to_string()).bind(role.id_string()).bind(allocation.policy_version)
        .bind(crate::db::encode_utc_timestamp(allocation.created_at).unwrap())
        .bind(crate::db::encode_utc_timestamp(allocation.updated_at).unwrap())
        .execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    assert_eq!(unchanged(pool, tenant, &role.id_string()).await, original);
    assert_eq!(
        serde_json::to_value(
            crate::mailbox::ledger::usage::read_in_tx(pool, &tenant.to_string())
                .await
                .unwrap()
        )
        .unwrap(),
        amounts
    );
    println!("selected mailbox policy witness: actual GET complete typed policy/allocation and named committed inspection, one-query snapshot, own Role403/identity401 and tenant/role hiding, unconfigured null, typed input400; actual revoked boundary remains readable with revoked provenance; missing allocation500 keeps real receipt, no repair or policy/grant/spend changes");
}
