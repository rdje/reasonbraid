use super::*;
use reasonbraid_core::MailboxResources;
use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};

async fn configure(
    client: &reqwest::Client,
    base: &str,
    subject: Option<&GrantSubject>,
    body: &Value,
) -> reqwest::Response {
    let mut request = client
        .post(format!("{base}/v1/admin/mailbox/policies"))
        .json(body);
    if let Some(subject) = subject {
        request = request.header(PRINCIPAL_HEADER, subject.id_string());
    }
    request.send().await.unwrap()
}
async fn selected(
    client: &reqwest::Client,
    base: &str,
    subject: &GrantSubject,
    tenant: TenantId,
    role: &str,
) -> Value {
    let response = client
        .get(format!("{base}/v1/admin/mailbox/policies/{role}"))
        .query(&[("tenant_id", tenant.to_string())])
        .header(PRINCIPAL_HEADER, subject.id_string())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}
async fn enroll(client: &reqwest::Client, base: &str, body: Value) -> Value {
    let response = client
        .post(format!("{base}/v1/enrollments"))
        .json(&body)
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success());
    response.json().await.unwrap()
}
async fn snapshot(pool: &PgPool, tenant: TenantId, role: &str) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('versions',(SELECT jsonb_agg(to_jsonb(p) ORDER BY policy_version) FROM mailbox_policy_versions p WHERE tenant_id=$1 AND recipient_role=$2),'allocation',(SELECT to_jsonb(a) FROM mailbox_allocations a WHERE tenant_id=$1 AND recipient_role=$2),'admissions',(SELECT jsonb_agg(to_jsonb(a) ORDER BY record_id) FROM authorization_records a WHERE tenant_id=$1),'effects',(SELECT jsonb_agg(to_jsonb(e) ORDER BY record_id) FROM administrative_effects e WHERE tenant_id=$1),'grants',(SELECT jsonb_agg(to_jsonb(g) ORDER BY grant_id) FROM authority_grants g WHERE tenant_id=$1))")
        .bind(tenant.to_string()).bind(role).fetch_one(pool).await.unwrap()
}

pub(crate) async fn finite_configuration(
    pool: &PgPool,
    tenant: TenantId,
    administrator: &GrantSubject,
    transport: (&reqwest::Client, &str),
) {
    let (client, base) = transport;
    let recipient = enroll(
        client,
        base,
        json!({"kind":"role","name":"public-policy-recipient","tenant_id":tenant}),
    )
    .await;
    let role = recipient["principal_id"].as_str().unwrap();
    let role_subject = GrantSubject::Role(role.parse().unwrap());
    // This existing development enrollment produces a Role admin grant. It
    // does not establish G6 or consent for a new Human-issued H mandate.
    let actor=enroll(client,base,json!({"kind":"role","name":"public-policy-role-admin","tenant_id":tenant,"actions":["tenant_admin"]})).await;
    let actor = GrantSubject::Role(actor["principal_id"].as_str().unwrap().parse().unwrap());
    let at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let one = MailboxResources {
        calls: 1,
        input_tokens: 0,
        output_tokens: 0,
        wall_clock_seconds: 1,
    };
    let expires_at = at + Duration::minutes(10) + Duration::nanoseconds(123);
    let body = json!({"tenant_id":tenant,"recipient_role":role,"expected_version":null,
        "config":{"enabled":true,"total_dimensions":{"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0},
            "per_attempt":one,"per_root":one,"max_reply_depth":2,"max_concurrent":1,
            "expires_at":expires_at.format(&Rfc3339).unwrap()},
        "reason":"Explicit finite recipient configuration; old holds remain charged"});
    let amounts = serde_json::to_value(
        crate::mailbox::ledger::usage::read_in_tx(pool, &tenant.to_string())
            .await
            .unwrap(),
    )
    .unwrap();
    let grants: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authority_grants WHERE tenant_id=$1")
            .bind(tenant.to_string())
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(configure(client, base, None, &body).await.status(), 401);
    let denied = configure(client, base, Some(&role_subject), &body).await;
    assert_eq!(denied.status(), 403);
    assert!(denied.headers().contains_key("x-reasonbraid-authorization"));
    for kind in [0, 1, 2, 3] {
        let mut invalid = body.clone();
        match kind {
            0 => invalid["issuer"] = json!(administrator.id_string()),
            1 => invalid["config"]["max_concurrent"] = json!(0),
            2 => {
                invalid["config"]["total_dimensions"]
                    .as_object_mut()
                    .unwrap()
                    .remove("calls");
            }
            3 => invalid["recipient_role"] = json!(administrator.id_string()),
            _ => unreachable!(),
        }
        let response = configure(client, base, Some(administrator), &invalid).await;
        assert_eq!(response.status(), 422);
        assert_eq!(
            response.json::<Value>().await.unwrap()["code"],
            "invalid_command"
        );
    }
    let first = configure(client, base, Some(administrator), &body).await;
    assert_eq!(first.status(), 201);
    let admission = first.headers()["x-reasonbraid-authorization"]
        .to_str()
        .unwrap()
        .to_owned();
    assert!(!first.headers().contains_key("x-reasonbraid-site-audit"));
    let first: Value = first.json().await.unwrap();
    assert_eq!(first["outcome"], "applied");
    assert_eq!(first["policy"]["policy_version"], 1);
    assert_eq!(first["allocation"]["policy_version"], 1);
    assert_eq!(first["policy"]["authz_ref"], admission);
    let clock:bool=sqlx::query_scalar("SELECT a.decided_at=p.issued_at AND p.issued_at=p.created_at AND p.issued_at=e.effected_at AND p.issued_at=m.updated_at AND e.outcome->>'kind'='applied' FROM authorization_records a JOIN administrative_effects e USING(tenant_id,record_id) JOIN mailbox_policy_versions p ON p.tenant_id=a.tenant_id AND p.authz_ref=a.record_id JOIN mailbox_allocations m ON m.tenant_id=p.tenant_id AND m.recipient_role=p.recipient_role AND m.policy_version=p.policy_version WHERE a.tenant_id=$1 AND a.record_id=$2")
        .bind(tenant.to_string()).bind(admission).fetch_one(pool).await.unwrap();
    assert!(clock);
    let read = selected(client, base, administrator, tenant, role).await;
    assert_eq!(read["policy"], first["policy"]);
    assert_eq!(read["allocation"], first["allocation"]);
    assert_eq!(
        configure(client, base, Some(administrator), &body)
            .await
            .status(),
        409,
        "lost response must inspect selected version before another CAS"
    );
    let mut same = body.clone();
    same["expected_version"] = json!(1);
    let noop = configure(client, base, Some(administrator), &same).await;
    assert_eq!(noop.status(), 200);
    let noop: Value = noop.json().await.unwrap();
    assert_eq!(noop["outcome"], "no_op");
    assert_eq!(noop["policy"], first["policy"]);
    assert_eq!(noop["allocation"], first["allocation"]);
    for kind in [0, 1, 2] {
        let mut invalid = same.clone();
        match kind {
            0 => invalid["config"]["per_attempt"]["calls"] = json!(0),
            1 => {
                invalid["config"]["expires_at"] =
                    json!((at - Duration::seconds(1)).format(&Rfc3339).unwrap())
            }
            2 => invalid["expected_version"] = json!(0),
            _ => unreachable!(),
        }
        let response = configure(client, base, Some(administrator), &invalid).await;
        assert_eq!(response.status(), 400);
        assert!(response
            .headers()
            .contains_key("x-reasonbraid-authorization"));
    }
    let mut next = same.clone();
    next["config"]["enabled"] = json!(false);
    let changed = configure(client, base, Some(&actor), &next).await;
    assert_eq!(changed.status(), 201);
    let admission = changed.headers()["x-reasonbraid-authorization"]
        .to_str()
        .unwrap()
        .to_owned();
    let changed: Value = changed.json().await.unwrap();
    assert_eq!(changed["policy"]["policy_version"], 2);
    let recorded: String = sqlx::query_scalar(
        "SELECT actor FROM authorization_records WHERE tenant_id=$1 AND record_id=$2",
    )
    .bind(tenant.to_string())
    .bind(admission)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        recorded,
        reasonbraid_core::actor_handle_for_subject(&actor).to_string()
    );
    assert_eq!(
        configure(client, base, Some(administrator), &same)
            .await
            .status(),
        409
    );
    let read = selected(client, base, administrator, tenant, role).await;
    assert_eq!(read["policy"], changed["policy"]);
    assert_eq!(read["allocation"], changed["allocation"]);
    let earlier:Value=sqlx::query_scalar("SELECT to_jsonb(p)-'tenant_id'-'recipient_role' FROM mailbox_policy_versions p WHERE tenant_id=$1 AND recipient_role=$2 AND policy_version=1")
        .bind(tenant.to_string()).bind(role).fetch_one(pool).await.unwrap();
    assert_eq!(
        serde_json::from_value::<crate::mailbox::policy::Policy>(earlier).unwrap(),
        serde_json::from_value::<crate::mailbox::policy::Policy>(first["policy"].clone()).unwrap()
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM authority_grants WHERE tenant_id=$1")
            .bind(tenant.to_string())
            .fetch_one(pool)
            .await
            .unwrap(),
        grants,
        "configuration issues no H/Send or other grant"
    );
    let retire = client
        .post(format!(
            "{base}/v1/admin/roles/{}/retire",
            actor.id_string()
        ))
        .header(PRINCIPAL_HEADER, administrator.id_string())
        .json(&json!({"tenant_id":tenant,"reason":"Retire owned Role-admin configuration fixture"}))
        .send()
        .await
        .unwrap();
    assert!(retire.status().is_success());
    let mut current = next.clone();
    current["expected_version"] = json!(2);
    let retired = configure(client, base, Some(&actor), &current).await;
    assert_eq!(retired.status(), 403);
    assert!(!retired
        .headers()
        .contains_key("x-reasonbraid-authorization"));

    let other = enroll(
        client,
        base,
        json!({"kind":"human","name":"public-policy-boundary-refusal"}),
    )
    .await;
    let foreign: TenantId = other["tenant_id"].as_str().unwrap().parse().unwrap();
    let owner = GrantSubject::Human(other["principal_id"].as_str().unwrap().parse().unwrap());
    let peer = enroll(
        client,
        base,
        json!({"kind":"role","name":"default-no-handle-policy","tenant_id":foreign}),
    )
    .await;
    let peer = peer["principal_id"].as_str().unwrap();
    let mut unauthorized = Vec::new();
    for target in [foreign, TenantId::new()] {
        let mut wrong = body.clone();
        wrong["tenant_id"] = json!(target);
        let response = configure(client, base, Some(administrator), &wrong).await;
        assert_eq!(response.status(), 403);
        assert!(!response
            .headers()
            .contains_key("x-reasonbraid-authorization"));
        unauthorized.push(response.json::<Value>().await.unwrap());
    }
    assert_eq!(unauthorized[0], unauthorized[1]);
    let unknown = GrantSubject::Human(HumanPrincipalId::new());
    assert_eq!(
        configure(client, base, Some(&unknown), &body)
            .await
            .status(),
        403
    );
    let mut no_handle = body.clone();
    no_handle["tenant_id"] = json!(foreign);
    no_handle["recipient_role"] = json!(peer);
    assert_eq!(
        configure(client, base, Some(&owner), &no_handle)
            .await
            .status(),
        403
    );
    let empty = selected(client, base, &owner, foreign, peer).await;
    assert!(empty["policy"].is_null());

    sqlx::query("CREATE FUNCTION test_public_policy_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned public policy effect fault'; END $$").execute(pool).await.unwrap();
    sqlx::query("CREATE TRIGGER test_public_policy_fault BEFORE INSERT ON administrative_effects FOR EACH ROW WHEN (NEW.operation->>'kind'='mailbox_policy_provision') EXECUTE FUNCTION test_public_policy_fault()")
        .execute(pool).await.unwrap();
    let before = snapshot(pool, tenant, role).await;
    let mut failed = current.clone();
    failed["config"]["enabled"] = json!(true);
    let response = configure(client, base, Some(administrator), &failed).await;
    assert_eq!(response.status(), 500);
    assert!(!response
        .headers()
        .contains_key("x-reasonbraid-authorization"));
    assert_eq!(
        response.json::<Value>().await.unwrap()["code"],
        "dependency_unavailable"
    );
    sqlx::query("DROP TRIGGER test_public_policy_fault ON administrative_effects")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION test_public_policy_fault()")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        snapshot(pool, tenant, role).await,
        before,
        "whole version/pointer/admission/effect transaction rolls back"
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
    println!("public finite policy witness: real201 first/appended and200 NoOp, GET exact/CAS409/lost-response reconciliation, actual Role admin actor and retired refusal, strict422/domain finite400, own/foreign scope and unchanged no-Handle parent403; final-effect500/no receipt whole rollback, old versions/grants/unknown holds unchanged; no G6/new H mandate/local opt-in or execution owner");
}
