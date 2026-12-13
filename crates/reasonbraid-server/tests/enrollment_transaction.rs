//! Complete development enrollment: transaction ordering, replay and rollback.
//! Every database and server fixture belongs to the supervised local runner.

#[path = "support/mod.rs"]
mod pg_test_support;

use std::sync::OnceLock;
use std::time::Duration;

use reasonbraid_core::{
    AgentRoleId, BoundaryStatus, EnrollmentAuthorityBoundary, GrantAction, RiskClass, TenantId,
    UtcTimestamp,
};
use reasonbraid_server::{api_router, create_boundary, ui_router, PRINCIPAL_HEADER};
use reqwest::{header, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Transaction};
use tokio::sync::{Mutex, MutexGuard};
use tokio::task::JoinHandle;
use tokio::time::timeout;

static LOCK: OnceLock<Mutex<()>> = OnceLock::new();

struct Fixture {
    pool: PgPool,
    client: reqwest::Client,
    base: String,
    server: JoinHandle<()>,
    _guard: MutexGuard<'static, ()>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn fixture() -> Option<Fixture> {
    let guard = LOCK.get_or_init(|| Mutex::new(())).lock().await;
    let pool = pg_test_support::pool().await?;
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = api_router(pool.clone()).merge(ui_router());
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Some(Fixture {
        pool,
        client: reqwest::Client::new(),
        base,
        server,
        _guard: guard,
    })
}

fn parent(tenant: TenantId) -> EnrollmentAuthorityBoundary {
    EnrollmentAuthorityBoundary {
        boundary_id: format!("bnd_{tenant}"),
        tenant_id: tenant,
        parent_or_root_authority: "owned-issuance-fixture".into(),
        target_owner: "fixture".into(),
        permitted_actions: vec![GrantAction::ThreadContribute],
        permitted_domains: vec!["deliberation".into()],
        risk_ceiling: RiskClass::Low,
        spend_ceiling: None,
        delegable: false,
        max_delegation_depth: 1,
        valid_from: UtcTimestamp::now()
            .checked_sub_duration(Duration::from_secs(86_400))
            .unwrap(),
        expires_at: UtcTimestamp::now()
            .checked_add_duration(Duration::from_secs(2 * 86_400))
            .unwrap(),
        charter_digest: "owned-issuance-charter".into(),
        policy_version: "owned-issuance-1".into(),
        status: BoundaryStatus::Active,
    }
}

async fn hold_guard(
    pool: &PgPool,
    tenant: TenantId,
    shared: bool,
) -> (Transaction<'static, Postgres>, i32) {
    sqlx::query(
        "INSERT INTO tenant_authority_guards (tenant_id) VALUES ($1) ON CONFLICT DO NOTHING",
    )
    .bind(tenant.to_string())
    .execute(pool)
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let query = if shared {
        "SELECT tenant_id FROM tenant_authority_guards WHERE tenant_id = $1 FOR SHARE"
    } else {
        "SELECT tenant_id FROM tenant_authority_guards WHERE tenant_id = $1 FOR NO KEY UPDATE"
    };
    sqlx::query(query)
        .bind(tenant.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    (tx, pid)
}

/// A finished job or timeout is not evidence of a lock. Return the actual waiter
/// PID only when PostgreSQL reports this query waiting on this holder.
async fn waiter<T>(pool: &PgPool, holder: i32, query: &str, job: &JoinHandle<T>) -> Option<i32> {
    timeout(Duration::from_secs(4), async {
        loop {
            if job.is_finished() { return None; }
            let pid: Option<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock' AND query LIKE $1 AND $2 = ANY(pg_blocking_pids(pid)) ORDER BY pid LIMIT 1")
                .bind(format!("%{query}%")).bind(holder).fetch_optional(pool).await.unwrap();
            if pid.is_some() { return pid; }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }).await.unwrap_or(None)
}

// Keep the handle on timeout so a failed control cannot detach a pending writer.
async fn joined<T>(mut job: JoinHandle<T>) -> Result<T, String> {
    match timeout(Duration::from_secs(4), &mut job).await {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => {
            job.abort();
            let _ = job.await;
            Err("owned writer did not finish after its blocker was released".into())
        }
    }
}

fn post(
    f: &Fixture,
    path: &str,
    body: Value,
    principal: Option<String>,
) -> JoinHandle<Result<(u16, Value), String>> {
    let client = f.client.clone();
    let url = format!("{}{path}", f.base);
    tokio::spawn(async move {
        let mut request = client.post(url).json(&body);
        if let Some(principal) = principal {
            request = request.header(PRINCIPAL_HEADER, principal);
        }
        let response = request.send().await.map_err(|error| error.to_string())?;
        let status = response.status().as_u16();
        Ok((
            status,
            response.json().await.map_err(|error| error.to_string())?,
        ))
    })
}

async fn response(job: JoinHandle<Result<(u16, Value), String>>) -> (u16, Value) {
    joined(job).await.unwrap().unwrap()
}

async fn admin(f: &Fixture) -> Value {
    let result=response(post(f,"/v1/enrollments",json!({"kind":"human","name":format!("owned-{}",TenantId::new()),"actions":["ignored-human-action"]}),None)).await;
    assert_eq!(result.0, 200, "{result:?}");
    result.1
}

fn role(a: &Value, name: &str) -> Value {
    json!({"tenant_id":a["tenant_id"],"kind":"role","name":name})
}

#[tokio::test]
async fn mailbox_discovery_is_opt_in_and_scoped_to_active_roles() {
    let Some(f) = fixture().await else { return };
    let owner = admin(&f).await;
    let other_owner = admin(&f).await;
    let enroll = |owner: &Value, name| post(&f, "/v1/enrollments", role(owner, name), None);
    let (a_status, a) = response(enroll(&owner, "mailbox-a")).await;
    let (b_status, b) = response(enroll(&owner, "mailbox-b")).await;
    let (outside_status, outside) = response(enroll(&other_owner, "mailbox-outside")).await;
    assert_eq!((a_status, b_status, outside_status), (200, 200, 200));
    let a = a["principal_id"].as_str().unwrap();
    let b = b["principal_id"].as_str().unwrap();
    let outside = outside["principal_id"].as_str().unwrap();
    let directory = |method, actor: &str| {
        f.client
            .request(method, format!("{}/v1/directory/mailbox-peers", f.base))
            .header(PRINCIPAL_HEADER, actor)
    };
    let peers = |actor| {
        let request = directory(Method::GET, actor);
        async move {
            request
                .send()
                .await
                .unwrap()
                .error_for_status()
                .unwrap()
                .json::<Value>()
                .await
                .unwrap()
        }
    };

    for role in [a, outside] {
        let announced = directory(Method::PUT, role).send().await.unwrap();
        assert_eq!(announced.status(), StatusCode::OK);
        assert_eq!(
            announced.json::<Value>().await.unwrap(),
            json!({"expires_in_seconds":600})
        );
    }
    let empty = json!({"peers":[]});
    assert_eq!(peers(a).await, empty);
    assert_eq!(peers(outside).await, empty);
    assert_eq!(
        peers(b).await,
        json!({"peers":[{"name":"mailbox-a","role_id":a}]})
    );
    for (visibility, expected) in [
        (
            "tenant",
            json!({"peers":[{"name":"mailbox-a","role_id":a,"display_label":"project-codex-a"}]}),
        ),
        (
            "self_only",
            json!({"peers":[{"name":"mailbox-a","role_id":a}]}),
        ),
    ] {
        let changed = f
            .client
            .put(format!("{}/v1/profiles/{a}", f.base))
            .header(PRINCIPAL_HEADER, a)
            .json(&json!({
                "display_label": "project-codex-a",
                "purpose": "Mailbox directory label control",
                "visibility": {"display_label": visibility}
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(changed.status(), StatusCode::OK);
        assert_eq!(peers(b).await, expected);
        assert_eq!(peers(outside).await, empty);
    }
    let unknown = AgentRoleId::new().to_string();
    for actor in [owner["principal_id"].as_str().unwrap(), &unknown] {
        let refused = directory(Method::PUT, actor).send().await.unwrap();
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    }

    for _ in 0..2 {
        let withdrawn = directory(Method::DELETE, a).send().await.unwrap();
        assert_eq!(withdrawn.status(), StatusCode::NO_CONTENT);
        assert_eq!(peers(b).await, empty);
    }
    let announced = directory(Method::PUT, a).send().await.unwrap();
    assert_eq!(announced.status(), StatusCode::OK);
    let retired = response(post(
        &f,
        &format!("/v1/admin/roles/{a}/retire"),
        json!({"tenant_id":owner["tenant_id"],"reason":"Mailbox discovery control"}),
        Some(owner["principal_id"].as_str().unwrap().to_string()),
    ))
    .await;
    assert_eq!(retired.0, 200, "{retired:?}");
    assert_eq!(peers(b).await, empty);
    let refused = directory(Method::PUT, a).send().await.unwrap();
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn mailbox_name_resolution_reaches_offline_peers_within_send_scope() {
    let Some(f) = fixture().await else { return };
    let owner = admin(&f).await;
    let other_owner = admin(&f).await;
    let enroll = async |owner: &Value, request: Value| {
        let mut request = request;
        request["tenant_id"] = owner["tenant_id"].clone();
        request["kind"] = json!("role");
        let (status, enrolled) = response(post(&f, "/v1/enrollments", request, None)).await;
        assert_eq!(status, 200, "{enrolled}");
        enrolled["principal_id"].as_str().unwrap().to_owned()
    };
    let sender = enroll(&owner, json!({"name":"offline-sender"})).await;
    let target = enroll(&owner, json!({"name":"offline-target"})).await;
    let alias = "Résumé + Agent & node?";
    let duplicate = enroll(&owner, json!({"name":"offline-collision"})).await;
    let foreign = enroll(&other_owner, json!({"name":"foreign-offline"})).await;
    let restricted = enroll(
        &owner,
        json!({"name":"offline-no-send", "actions":["thread_contribute"]}),
    )
    .await;
    let label = async |actor: &str, name: &str, visibility: &str| {
        f.client
            .put(format!("{}/v1/profiles/{actor}", f.base))
            .header(PRINCIPAL_HEADER, actor)
            .json(
                &json!({"display_label":name,"purpose":"Address lookup control",
                          "visibility":{"display_label":visibility}}),
            )
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
    };
    let peer = async |route: &str, actor: &str, name: &str| {
        let reply = f
            .client
            .get(format!("{}/v1/directory/mailbox-peers/{route}", f.base))
            .header(PRINCIPAL_HEADER, actor)
            .query(&[("name", name)])
            .send()
            .await
            .unwrap();
        (reply.status(), reply.json::<Value>().await.unwrap())
    };
    let lookup = async |actor: &str, name: &str| peer("resolve", actor, name).await;
    let visibility = async |actor: &str, name: &str| peer("visibility", actor, name).await;
    let addresses = async |actor: &str, query: &[(&str, &str)]| {
        let reply = f
            .client
            .get(format!("{}/v1/directory/mailbox-peers/addresses", f.base))
            .header(PRINCIPAL_HEADER, actor)
            .query(query)
            .send()
            .await
            .unwrap();
        let status = reply.status();
        if status.is_success() {
            assert_eq!(reply.headers()[header::CACHE_CONTROL], "no-store");
        }
        (status, reply.json::<Value>().await.unwrap())
    };
    let visible = (StatusCode::OK, json!({"role_id":target}));
    let missing = lookup(&sender, "never-enrolled").await;
    assert_eq!(missing.0, StatusCode::NOT_FOUND);
    for name in ["offline-sender", "foreign-offline", "Offline-target"] {
        assert_eq!(lookup(&sender, name).await, missing);
    }
    for actor in [owner["principal_id"].as_str().unwrap(), &restricted] {
        let denied = lookup(actor, "offline-target").await;
        assert_eq!(denied.0, StatusCode::FORBIDDEN, "{denied:?}");
        assert_eq!(denied.1["code"], "unauthorized");
        let roster = addresses(actor, &[]).await;
        assert_eq!(roster.0, StatusCode::FORBIDDEN, "{roster:?}");
        assert_eq!(roster.1["code"], "unauthorized");
    }
    assert_eq!(
        visibility(&restricted, "offline-target").await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(lookup(&sender, "offline-target").await, visible);
    label(&target, alias, "tenant").await;
    label(&foreign, alias, "public").await;
    label(&duplicate, alias, "self_only").await;
    assert_eq!(lookup(&sender, alias).await, visible);
    assert_eq!(
        addresses(&sender, &[("q", "  RÉSUMÉ + Agent  "), ("limit", "1")]).await,
        (
            StatusCode::OK,
            json!({"peers":[{"name":"offline-target","display_label":alias}],"next":null})
        )
    );
    assert_eq!(
        addresses(&sender, &[("limit", "1")]).await,
        (
            StatusCode::OK,
            json!({"peers":[{"name":"offline-collision"}],"next":"offline-collision"})
        )
    );
    assert_eq!(
        addresses(&sender, &[("after", "offline-collision"), ("limit", "2")]).await,
        (
            StatusCode::OK,
            json!({"peers":[{"name":"offline-no-send"},{"name":"offline-target","display_label":alias}],"next":null})
        )
    );
    assert_eq!(
        addresses(&sender, &[("limit", "101")]).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(peer("addresses/resolve", &sender, alias).await, missing);
    assert_eq!(
        visibility(&sender, alias).await,
        (
            StatusCode::OK,
            json!({"role_id":target,"visibility":{"state":"absent"}})
        )
    );
    label(&duplicate, alias, "tenant").await;
    let ambiguous = lookup(&sender, alias).await;
    assert_eq!(ambiguous.0, StatusCode::CONFLICT);
    assert_eq!(ambiguous.1["code"], "ambiguous_peer");
    assert_eq!(visibility(&sender, alias).await, ambiguous);
    label(&duplicate, "offline-target", "tenant").await;
    assert_eq!(lookup(&sender, "offline-target").await, ambiguous);
    assert_eq!(
        peer("addresses/resolve", &sender, "offline-target").await,
        visible
    );
    assert_eq!(lookup(&sender, alias).await, visible);

    let accepted = response(post(
        &f,
        "/v1/messages",
        json!({"recipient_role":visible.1["role_id"],"body":"Queued while offline.",
               "kind":"question","idempotency_key":"offline-mailbox-name-control"}),
        Some(sender.clone()),
    ))
    .await;
    assert_eq!(accepted.0, 201, "{accepted:?}");
    let online = f
        .client
        .get(format!("{}/v1/directory/mailbox-peers", f.base))
        .header(PRINCIPAL_HEADER, &sender)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(online, json!({"peers":[]}));

    label(&target, alias, "self_only").await;
    assert_eq!(lookup(&sender, alias).await, missing);
    assert_eq!(visibility(&sender, alias).await, missing);
    let empty = (StatusCode::OK, json!({"peers":[], "next":null}));
    assert_eq!(addresses(&sender, &[("q", alias)]).await, empty);
    let retired = response(post(
        &f,
        &format!("/v1/admin/roles/{target}/retire"),
        json!({"tenant_id":owner["tenant_id"],"reason":"Mailbox address lookup control"}),
        Some(owner["principal_id"].as_str().unwrap().to_owned()),
    ))
    .await;
    assert_eq!(retired.0, 200, "{retired:?}");
    assert_eq!(lookup(&sender, alias).await, missing);
    assert_eq!(
        lookup(&target, "offline-sender").await.0,
        StatusCode::FORBIDDEN
    );
    label(&duplicate, "offline-collision", "tenant").await;
    assert_eq!(lookup(&sender, "offline-target").await, missing);
    assert_eq!(
        peer("addresses/resolve", &sender, "offline-target").await,
        missing
    );
    assert_eq!(addresses(&sender, &[("q", "offline-target")]).await, empty);

    for name in ["", " \t ", "legacy\\role\n"] {
        let recipient = enroll(&owner, json!({"name":name})).await;
        let (status, page) = addresses(&sender, &[]).await;
        assert_eq!(status, StatusCode::OK);
        let returned = page["peers"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|row| row["name"].as_str().filter(|stored| *stored == name))
            .expect("the roster retains the literal enrollment name");
        assert_eq!(
            peer("addresses/resolve", &sender, returned).await,
            (StatusCode::OK, json!({"role_id":recipient}))
        );
        if name.trim().is_empty() {
            assert_eq!(lookup(&sender, returned).await.0, StatusCode::BAD_REQUEST);
        }
    }
    assert_eq!(
        peer("addresses/resolve", &restricted, " \t ").await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn mailbox_identity_verifies_only_an_existing_active_role() {
    let Some(f) = fixture().await else { return };
    let owner = admin(&f).await;
    let (status, enrolled) = response(post(
        &f,
        "/v1/enrollments",
        role(&owner, "existing-mailbox-role"),
        None,
    ))
    .await;
    assert_eq!(status, 200);
    let principal = enrolled["principal_id"].as_str().unwrap();
    let identity = async |actor: &str| {
        let response = f
            .client
            .get(format!("{}/v1/messages/identity", f.base))
            .header(PRINCIPAL_HEADER, actor)
            .send()
            .await
            .unwrap();
        (response.status(), response.json::<Value>().await.unwrap())
    };
    let (status, verified) = identity(principal).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        verified,
        json!({
            "principal_id": principal,
            "tenant_id": owner["tenant_id"],
            "name": "existing-mailbox-role",
        })
    );
    assert_eq!(identity(principal).await, (StatusCode::OK, verified));
    let operator = owner["principal_id"].as_str().unwrap();
    let unknown = AgentRoleId::new().to_string();
    for actor in [operator, unknown.as_str()] {
        let (status, refusal) = identity(actor).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{refusal}");
        assert_eq!(refusal["code"], "unauthorized");
        assert!(refusal.get("tenant_id").is_none());
    }
    let retired = response(post(
        &f,
        &format!("/v1/admin/roles/{principal}/retire"),
        json!({"tenant_id":owner["tenant_id"],"reason":"Mailbox identity control"}),
        Some(operator.to_owned()),
    ))
    .await;
    assert_eq!(retired.0, 200, "{retired:?}");
    let (status, refusal) = identity(principal).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refusal}");
    assert_eq!(refusal["code"], "unauthorized");
}

async fn mailbox_subscription(f: &Fixture, actor: &str) -> reqwest::Response {
    let mut response = f
        .client
        .get(format!("{}/v1/messages/events", f.base))
        .header(PRINCIPAL_HEADER, actor)
        .header("Accept", "text/event-stream")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    let ready = b"event: ready\n";
    let mut data = Vec::new();
    timeout(Duration::from_secs(3), async {
        while !data.windows(ready.len()).any(|window| window == ready) {
            data.extend(response.chunk().await.unwrap().unwrap());
        }
    })
    .await
    .expect("ready event");
    response
}

#[tokio::test]
async fn subscriptions_show_peers_online_until_the_last_stream_closes() {
    let Some(f) = fixture().await else { return };
    let owner = admin(&f).await;
    let other_owner = admin(&f).await;
    let enroll = |owner: &Value, name| post(&f, "/v1/enrollments", role(owner, name), None);
    let (a_status, a) = response(enroll(&owner, "online-a")).await;
    let (b_status, b) = response(enroll(&owner, "online-b")).await;
    let (outside_status, outside) = response(enroll(&other_owner, "online-outside")).await;
    assert_eq!((a_status, b_status, outside_status), (200, 200, 200));
    let a = a["principal_id"].as_str().unwrap();
    let b = b["principal_id"].as_str().unwrap();
    let outside = outside["principal_id"].as_str().unwrap();

    let directory = |actor: &str| {
        let request = f
            .client
            .get(format!("{}/v1/directory/mailbox-peers", f.base))
            .header(PRINCIPAL_HEADER, actor);
        async move {
            request
                .send()
                .await
                .unwrap()
                .error_for_status()
                .unwrap()
                .json::<Value>()
                .await
                .unwrap()
        }
    };
    let empty = json!({"peers":[]});
    let online = json!({"peers":[{"name":"online-a","role_id":a,"online":true}]});
    let visibility = async |actor: &str, name: &str| {
        let response = f
            .client
            .get(format!("{}/v1/directory/mailbox-peers/visibility", f.base))
            .header(PRINCIPAL_HEADER, actor)
            .query(&[("name", name)])
            .send()
            .await
            .unwrap();
        let status = response.status();
        if status.is_success() {
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        }
        let body = response.json::<Value>().await.unwrap_or(Value::Null);
        (status, body)
    };
    assert_eq!(directory(b).await, empty);
    assert_eq!(
        visibility(b, "online-a").await,
        (
            StatusCode::OK,
            json!({"role_id":a,"visibility":{"state":"absent"}})
        )
    );
    let foreign_stream = mailbox_subscription(&f, outside).await;
    let missing = visibility(b, "never-enrolled").await;
    assert_eq!(missing.0, StatusCode::NOT_FOUND);
    assert_eq!(visibility(b, "online-outside").await, missing);
    assert_eq!(visibility(a, "online-a").await, missing);
    let operator = owner["principal_id"].as_str().unwrap();
    assert_eq!(
        visibility(operator, "online-a").await.0,
        StatusCode::FORBIDDEN
    );

    let first = mailbox_subscription(&f, a).await;
    let second = mailbox_subscription(&f, a).await;
    let started = visibility(b, "online-a").await;
    assert_eq!(started.0, StatusCode::OK);
    let observation = &started.1["visibility"];
    assert_eq!(observation["state"], "online");
    assert_eq!(observation["last_transition"]["from"], "absent");
    assert_eq!(observation["last_transition"]["to"], "online");
    assert_eq!(
        observation["last_transition"]["reason"],
        "subscription_opened"
    );
    let opened_at: UtcTimestamp = observation["last_transition"]["observed_at"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(directory(b).await, online);
    assert_eq!(directory(a).await, empty);
    assert_eq!(directory(outside).await, empty);
    drop(first);
    assert_eq!(directory(b).await, online);
    assert_eq!(visibility(b, "online-a").await, started);
    drop(second);
    timeout(Duration::from_secs(3), async {
        while directory(b).await != empty {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("offline after the final subscription closes");
    let closed = visibility(b, "online-a").await;
    assert_eq!(closed.0, StatusCode::OK);
    let observation = &closed.1["visibility"];
    assert_eq!(observation["state"], "absent");
    assert_eq!(observation["last_transition"]["from"], "online");
    assert_eq!(observation["last_transition"]["to"], "absent");
    assert_eq!(
        observation["last_transition"]["reason"],
        "last_subscription_closed"
    );
    let closed_at: UtcTimestamp = observation["last_transition"]["observed_at"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(closed_at >= opened_at);

    let accepted = f
        .client
        .post(format!("{}/v1/messages", f.base))
        .header(PRINCIPAL_HEADER, b)
        .json(&json!({
            "recipient_role": a, "kind":"question", "body":"Still addressable.",
            "idempotency_key":"offline-role-remains-addressable"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(accepted.status(), StatusCode::CREATED);

    let reconnected = mailbox_subscription(&f, a).await;
    assert_eq!(directory(b).await, online);
    let retired = response(post(
        &f,
        &format!("/v1/admin/roles/{a}/retire"),
        json!({"tenant_id":owner["tenant_id"],"reason":"Online peer retirement control"}),
        Some(owner["principal_id"].as_str().unwrap().to_string()),
    ))
    .await;
    assert_eq!(retired.0, 200, "{retired:?}");
    assert_eq!(directory(b).await, empty);
    assert_eq!(visibility(b, "online-a").await, missing);
    drop(reconnected);
    drop(foreign_stream);
}

fn revoke(f: &Fixture, a: &Value) -> JoinHandle<Result<(u16, Value), String>> {
    post(
        f,
        &format!(
            "/v1/admin/boundaries/{}/revoke",
            a["boundary_id"].as_str().unwrap()
        ),
        json!({"tenant_id":a["tenant_id"],"reason":"owned enrollment ordering"}),
        Some(a["principal_id"].as_str().unwrap().into()),
    )
}

fn tenant(a: &Value) -> TenantId {
    a["tenant_id"].as_str().unwrap().parse().unwrap()
}

const ENROLLMENT_TABLES: [&str; 9] = [
    "tenants",
    "enrollment_boundaries",
    "authority_grants",
    "human_principals",
    "agent_roles",
    "usage_quotas",
    "enrollments",
    "tenant_authority_guards",
    "tenant_bootstrap_requests",
];

async fn snapshot(pool: &PgPool) -> Vec<Value> {
    let mut rows = Vec::new();
    for table in ENROLLMENT_TABLES {
        rows.push(sqlx::query_scalar(&format!("SELECT coalesce(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text), '[]'::jsonb) FROM {table} t"))
            .fetch_one(pool).await.unwrap());
    }
    rows
}

fn changed_tables(before: &[Value], after: &[Value]) -> Vec<String> {
    assert_eq!(before.len(), ENROLLMENT_TABLES.len());
    assert_eq!(after.len(), ENROLLMENT_TABLES.len());
    ENROLLMENT_TABLES
        .iter()
        .zip(before.iter().zip(after))
        .filter(|(_, (before, after))| before != after)
        .map(|(table, (before, after))| {
            format!(
                "{table}: {} -> {} rows",
                before.as_array().unwrap().len(),
                after.as_array().unwrap().len()
            )
        })
        .collect()
}

async fn role_count(pool: &PgPool, a: &Value, name: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM agent_roles WHERE tenant_id = $1 AND name = $2")
        .bind(a["tenant_id"].as_str().unwrap())
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn hold_issuance(pool: &PgPool) -> (Transaction<'static, Postgres>, i32) {
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(76312592)")
        .execute(&mut *held)
        .await
        .unwrap();
    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *held)
        .await
        .unwrap();
    sqlx::raw_sql("CREATE FUNCTION rb_test_enrollment_hold() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(76312592); RETURN NEW; END $$; CREATE TRIGGER rb_test_enrollment_hold BEFORE INSERT ON authority_grants FOR EACH ROW EXECUTE FUNCTION rb_test_enrollment_hold()")
        .execute(pool).await.unwrap();
    (held, pid)
}

async fn restore_issuance(pool: &PgPool) {
    sqlx::raw_sql("DROP TRIGGER rb_test_enrollment_hold ON authority_grants; DROP FUNCTION rb_test_enrollment_hold()")
        .execute(pool).await.unwrap();
}

#[tokio::test]
async fn enrollment_takes_the_guard_before_replay_and_preserves_replay_validation_order() {
    let Some(f) = fixture().await else { return };
    let a = admin(&f).await;
    let created = response(post(
        &f,
        "/v1/enrollments",
        role(&a, "guarded-replay"),
        None,
    ))
    .await;
    assert_eq!(created.0, 200);
    assert!(a.get("onboarding").is_none());
    let onboarding = json!({
        "version": 38,
        "instructions": include_str!("../src/api/role-onboarding.md"),
    });
    assert_eq!(created.1["onboarding"], onboarding);
    let instructions = onboarding["instructions"].as_str().unwrap();
    let (first_actions, exchange_mail) = instructions
        .split_once("## Find peers and exchange mail")
        .unwrap();
    assert!(first_actions.contains("Require a coordinator grant before shared-host work"));
    assert!(first_actions.contains("rb mailbox connect"));
    assert!(first_actions.contains("--enroll myproject-kimi-main"));
    assert!(first_actions.contains("starts\nthe managed listener during connect"));
    assert!(first_actions.contains("rb mailbox listener status --stream"));
    assert!(first_actions.contains("GET /v1/messages/events"));
    assert!(first_actions.contains("The mailbox CLI requires a Git worktree"));
    assert!(first_actions.contains("reports node presence"));
    assert!(first_actions.contains("stop only your own listener"));
    assert!(first_actions.contains("Enable automatic wake for a Pi session"));
    assert!(first_actions.contains("rb mailbox wake codex-configure"));
    for harness in ["CODEX", "CLAUDE", "KIMI", "PI", "DSH"] {
        assert!(first_actions.contains(&format!("REASONBRAID_{harness}_ONBOARDING_PROFILE")));
    }
    assert!(first_actions.contains("profile_required"));
    assert!(first_actions.contains("kimi-configure"));
    assert!(first_actions.contains("SessionEnd"));
    assert!(first_actions.contains("Required interim mailbox wait"));
    assert!(first_actions.contains("rb mailbox wait --as myproject-kimi-main --until-mail --json"));
    assert!(first_actions.contains("start one new background wait before ending its turn"));
    assert!(exchange_mail.contains("rb mailbox peers --search parser"));
    assert!(exchange_mail.contains("rb mailbox send parser-codex --enrollment-name"));
    let page = f
        .client
        .get(format!("{}/onboarding", f.base))
        .send()
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    let page = page.text().await.unwrap();
    assert!(page.contains("Connect the mailbox immediately after direct HTTP enrollment."));
    assert!(page.contains("--enroll myproject-kimi-main"));
    assert!(page.contains("rb mailbox connect"));
    assert!(page.contains("From a scratch directory, use the direct event stream"));
    let guide_url = format!("{}/onboarding/guide", f.base);
    let version = onboarding["version"].as_u64().unwrap().to_string();
    for method in [Method::GET, Method::HEAD] {
        let guide = f
            .client
            .request(method.clone(), &guide_url)
            .send()
            .await
            .unwrap();
        assert_eq!(guide.status(), StatusCode::OK);
        assert_eq!(guide.headers()["x-reasonbraid-guide-version"], version);
        assert_eq!(guide.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            guide.headers()[header::CONTENT_TYPE],
            "text/plain; charset=utf-8"
        );
        let body = guide.text().await.unwrap();
        if method == Method::HEAD {
            assert!(body.is_empty());
        } else {
            assert_eq!(body, onboarding["instructions"].as_str().unwrap());
        }
    }
    let before = snapshot(&f.pool).await;
    let (held, pid) = hold_guard(&f.pool, tenant(&a), false).await;
    let mut request = role(&a, "guarded-replay");
    request["actions"] = json!(["invalid-but-replayed"]);
    let replay = post(&f, "/v1/enrollments", request, None);
    let observed = waiter(&f.pool, pid, "tenant_authority_guards", &replay).await;
    // Another namespace progresses while the original tenant is held.
    let unrelated = admin(&f).await;
    held.commit().await.unwrap();
    let replay = response(replay).await;
    assert!(
        observed.is_some(),
        "replay bypassed the tenant guard: {replay:?}"
    );
    assert_ne!(a["tenant_id"], unrelated["tenant_id"]);
    assert_eq!(
        replay,
        (
            200,
            json!({
                "tenant_id": a["tenant_id"],
                "principal_id": created.1["principal_id"],
                "kind": "role",
                "name": "guarded-replay",
                "onboarding": onboarding,
                "replayed": true,
            })
        )
    );
    assert_eq!(role_count(&f.pool, &a, "guarded-replay").await, 1);
    // Exclude the intentional unrelated bootstrap, then compare this tenant's rows.
    let after = snapshot(&f.pool).await;
    for (before, after) in before.iter().zip(after.iter()) {
        let owned = |rows: &Value| {
            rows.as_array()
                .unwrap()
                .iter()
                .filter(|row| row["tenant_id"] == a["tenant_id"])
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(owned(before), owned(after));
    }
}

#[tokio::test]
async fn enrollment_first_holds_its_guard_through_identity_and_commit_before_revocation() {
    let Some(f) = fixture().await else { return };
    let a = admin(&f).await;
    let (held, pid) = hold_issuance(&f.pool).await;
    let enrollment = post(&f, "/v1/enrollments", role(&a, "before-revocation"), None);
    let issuer = waiter(&f.pool, pid, "authority_grants", &enrollment).await;
    let revocation = revoke(&f, &a);
    let revoker = if let Some(issuer) = issuer {
        waiter(&f.pool, issuer, "tenant_authority_guards", &revocation).await
    } else {
        None
    };
    let before: String =
        sqlx::query_scalar("SELECT status FROM enrollment_boundaries WHERE boundary_id = $1")
            .bind(a["boundary_id"].as_str().unwrap())
            .fetch_one(&f.pool)
            .await
            .unwrap();
    held.commit().await.unwrap();
    let enrolled = joined(enrollment).await;
    let revoked = joined(revocation).await;
    restore_issuance(&f.pool).await;
    let enrolled = enrolled.unwrap().unwrap();
    let revoked = revoked.unwrap().unwrap();
    eprintln!("enrollment-first: issuer={issuer:?}, revoker={revoker:?}, parent={before}, enrollment={enrolled:?}, revocation={revoked:?}");
    assert!(
        issuer.is_some() && revoker.is_some(),
        "both actual waits must be observed"
    );
    assert_eq!(before, "active");
    assert_eq!(enrolled.0, 200);
    assert_eq!(revoked.0, 200);
    assert_eq!(role_count(&f.pool, &a, "before-revocation").await, 1);
    let next = response(post(
        &f,
        "/v1/enrollments",
        role(&a, "after-revocation"),
        None,
    ))
    .await;
    assert_eq!(next.0, 400);
    assert_eq!(role_count(&f.pool, &a, "after-revocation").await, 0);
}

#[tokio::test]
async fn revocation_first_fences_enrollment_after_an_observed_guard_wait() {
    let Some(f) = fixture().await else { return };
    let a = admin(&f).await;
    let mut held = f.pool.begin().await.unwrap();
    sqlx::query("SELECT boundary_id FROM enrollment_boundaries WHERE boundary_id = $1 FOR UPDATE")
        .bind(a["boundary_id"].as_str().unwrap())
        .execute(&mut *held)
        .await
        .unwrap();
    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let revocation = revoke(&f, &a);
    let revoker = waiter(&f.pool, pid, "enrollment_boundaries", &revocation).await;
    let enrollment = post(&f, "/v1/enrollments", role(&a, "revocation-first"), None);
    let issuer = if let Some(revoker) = revoker {
        waiter(&f.pool, revoker, "tenant_authority_guards", &enrollment).await
    } else {
        None
    };
    held.commit().await.unwrap();
    let revoked = joined(revocation).await;
    let enrolled = joined(enrollment).await;
    let revoked = revoked.unwrap().unwrap();
    let enrolled = enrolled.unwrap().unwrap();
    assert!(
        revoker.is_some() && issuer.is_some(),
        "revoker={revoker:?}, issuer={issuer:?}"
    );
    assert_eq!(revoked.0, 200);
    assert_eq!(enrolled.0, 400, "{enrolled:?}");
    assert_eq!(role_count(&f.pool, &a, "revocation-first").await, 0);
}

#[tokio::test]
async fn enrollment_checks_database_time_after_waiting_past_parent_expiry() {
    let Some(f) = fixture().await else { return };
    let a = admin(&f).await;
    sqlx::query("UPDATE enrollment_boundaries SET expires_at = clock_timestamp() + interval '750 milliseconds' WHERE boundary_id = $1")
        .bind(a["boundary_id"].as_str().unwrap()).execute(&f.pool).await.unwrap();
    let (held, pid) = hold_guard(&f.pool, tenant(&a), false).await;
    let before = snapshot(&f.pool).await;
    let job = post(&f, "/v1/enrollments", role(&a, "expired-in-queue"), None);
    let observed = waiter(&f.pool, pid, "tenant_authority_guards", &job).await;
    sqlx::query("SELECT pg_sleep(greatest(0,extract(epoch FROM (expires_at - clock_timestamp()))) + 0.02) FROM enrollment_boundaries WHERE boundary_id = $1")
        .bind(a["boundary_id"].as_str().unwrap()).execute(&f.pool).await.unwrap();
    held.commit().await.unwrap();
    let result = response(job).await;
    let after = snapshot(&f.pool).await;
    eprintln!(
        "queued expiry: result={result:?}, changed={:?}",
        changed_tables(&before, &after)
    );
    assert!(observed.is_some());
    assert_eq!(result.0, 400, "{result:?}");
    assert!(
        result.1["message"].as_str().unwrap().contains("not live"),
        "{result:?}"
    );
    assert_eq!(
        before, after,
        "queued expiry must leave every enrollment table unchanged"
    );
}

#[tokio::test]
async fn concurrent_same_name_enrollment_has_one_new_identity_and_one_honest_replay() {
    let Some(f) = fixture().await else { return };
    let a = admin(&f).await;
    let (held, pid) = hold_issuance(&f.pool).await;
    let first = post(&f, "/v1/enrollments", role(&a, "same-name"), None);
    let issuer = waiter(&f.pool, pid, "authority_grants", &first).await;
    let second = post(&f, "/v1/enrollments", role(&a, "same-name"), None);
    let queued = if let Some(issuer) = issuer {
        waiter(&f.pool, issuer, "tenant_authority_guards", &second).await
    } else {
        None
    };
    held.commit().await.unwrap();
    let first = joined(first).await;
    let second = joined(second).await;
    restore_issuance(&f.pool).await;
    let first = first.unwrap().unwrap();
    let second = second.unwrap().unwrap();
    eprintln!(
        "same-name: issuer={issuer:?}, queued={queued:?}, first={first:?}, second={second:?}"
    );
    assert!(issuer.is_some() && queued.is_some());
    assert_eq!(first.0, 200);
    assert_eq!(second.0, 200);
    assert_eq!(first.1["replayed"], false);
    assert_eq!(second.1["replayed"], true);
    assert_eq!(first.1["principal_id"], second.1["principal_id"]);
    assert!(first.1.get("grant_id").is_some());
    assert!(second.1.get("grant_id").is_none());
    assert_eq!(role_count(&f.pool, &a, "same-name").await, 1);
    let counts: (i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM authority_grants WHERE tenant_id = $1), (SELECT count(*) FROM enrollments WHERE tenant_id = $1), (SELECT count(*) FROM usage_quotas WHERE tenant_id = $1)")
        .bind(a["tenant_id"].as_str().unwrap()).fetch_one(&f.pool).await.unwrap();
    // 8 quota rows, and they are NAMED rather than counted: one tenant-scoped
    // invite ceiling, the two acquisition defaults `.11.14.3.14` added, one
    // write ceiling per principal — two principals here — the role's
    // initiation ceiling `.11.4.7.2.1.5.3.2.1` added (a human gets none), and
    // one send bound per principal `PARTICIPATION.2.2` added.
    assert_eq!(
        counts,
        (2, 2, 8),
        "quota scopes: {:?}",
        quota_scopes(&f.pool, a["tenant_id"].as_str().unwrap()).await
    );
    let tenant_id = a["tenant_id"].as_str().unwrap().to_string();
    let scopes = quota_scopes(&f.pool, &tenant_id).await;
    let kinds: Vec<&str> = scopes.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(
        kinds,
        vec![
            "destination",
            "initiator",
            "principal",
            "principal",
            "resolver",
            "sender",
            "sender",
            "tenant"
        ],
        "the eight rows are one per acquisition scope, one write and one send bound per principal, one for the role's initiations, one tenant: {scopes:?}"
    );
    for (kind, id) in &scopes {
        match kind.as_str() {
            "destination" | "resolver" => {
                assert_eq!(id, "*", "an acquisition default is the `*` row")
            }
            "tenant" => assert_eq!(id, &tenant_id),
            "principal" | "sender" => {
                assert!(id.starts_with("rol_") || id.starts_with("hpr_"), "{id}")
            }
            "initiator" => assert!(
                id.starts_with("rol_"),
                "an initiation bound is a role's: {id}"
            ),
            other => panic!("unexpected quota scope `{other}`"),
        }
    }
}

/// The quota SCOPES a tenant carries, as `(scope_kind, scope_id)` pairs.
///
/// ⛔ Asserting a COUNT alone is what let `SIGNOFF-REPAIR.11.14.3.14` move this
/// number without anyone noticing: it added the two acquisition defaults, the
/// expectations here still said the old total, and nothing ran this suite until
/// the remote did (`SIGNOFF-REPAIR.11.28`). A count has no producer; these
/// pairs do, and a future row that changes the total names itself here.
async fn quota_scopes(pool: &PgPool, tenant: &str) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> =
        sqlx::query_as("SELECT scope_kind, scope_id FROM usage_quotas WHERE tenant_id = $1")
            .bind(tenant)
            .fetch_all(pool)
            .await
            .expect("read the tenant's quota scopes");
    rows.sort();
    rows
}

#[tokio::test]
async fn later_enrollment_storage_faults_roll_back_every_row_and_recover() {
    let Some(f) = fixture().await else { return };
    let a = admin(&f).await;
    let mut outcomes = Vec::new();
    for bootstrap in [false, true] {
        for stage in ["identity", "principal_quota", "enrollment", "commit"] {
            let name = format!("{bootstrap}-{stage}");
            let request = if bootstrap {
                json!({"kind":"human","name":name})
            } else {
                role(&a, &name)
            };
            let (table, when, condition) = match stage {
                "identity" => (
                    if bootstrap {
                        "human_principals"
                    } else {
                        "agent_roles"
                    },
                    "BEFORE",
                    "",
                ),
                "principal_quota" => (
                    "usage_quotas",
                    "BEFORE",
                    "WHEN (NEW.scope_kind = 'principal')",
                ),
                "enrollment" => ("enrollments", "BEFORE", ""),
                "commit" => ("enrollments", "AFTER", ""),
                _ => unreachable!(),
            };
            let constraint = if stage == "commit" { "CONSTRAINT " } else { "" };
            let deferred = if stage == "commit" {
                "DEFERRABLE INITIALLY DEFERRED"
            } else {
                ""
            };
            let before = snapshot(&f.pool).await;
            sqlx::raw_sql(&format!("CREATE FUNCTION rb_test_enrollment_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned late enrollment fault'; END $$; CREATE {constraint}TRIGGER rb_test_enrollment_fault {when} INSERT ON {table} {deferred} FOR EACH ROW {condition} EXECUTE FUNCTION rb_test_enrollment_fault()"))
                .execute(&f.pool).await.unwrap();
            let result = joined(post(&f, "/v1/enrollments", request.clone(), None)).await;
            sqlx::raw_sql(&format!("DROP TRIGGER rb_test_enrollment_fault ON {table}; DROP FUNCTION rb_test_enrollment_fault()"))
                .execute(&f.pool).await.unwrap();
            let after = snapshot(&f.pool).await;
            let result = result.unwrap().unwrap();
            let recovery = response(post(&f, "/v1/enrollments", request, None)).await;
            let expected = if stage == "commit" {
                json!({"code":"commit_outcome_unconfirmed","message":"transaction outcome is unconfirmed; inspect the target before retrying"})
            } else {
                json!({"code":"dependency_unavailable","message":"internal server error"})
            };
            let correct = result.0 == 500
                && result.1 == expected
                && before == after
                && recovery.0 == 200
                && recovery.1["replayed"] == false;
            outcomes.push((
                bootstrap,
                stage,
                result,
                before == after,
                recovery.0,
                correct,
                changed_tables(&before, &after),
            ));
        }
    }
    eprintln!("late enrollment faults: {outcomes:?}");
    assert!(outcomes.iter().all(|case| case.5), "{outcomes:?}");
}

#[tokio::test]
async fn enrollment_policy_errors_roll_back_new_anchors_and_preserve_validation_and_replay() {
    let Some(f) = fixture().await else { return };
    let a = admin(&f).await;
    let (valid_from, expires_at): (time::OffsetDateTime, time::OffsetDateTime) = sqlx::query_as(
        "SELECT valid_from, expires_at FROM enrollment_boundaries \
         WHERE tenant_id = $1 AND boundary_id = $2",
    )
    .bind(a["tenant_id"].as_str().unwrap())
    .bind(a["boundary_id"].as_str().unwrap())
    .fetch_one(&f.pool)
    .await
    .expect("the fresh development enrollment boundary");
    assert_eq!(expires_at - valid_from, time::Duration::days(365));
    let r = response(post(&f, "/v1/enrollments", role(&a, "defaults"), None)).await;
    assert_eq!(r.0, 200);
    let actions: Value =
        sqlx::query_scalar("SELECT actions FROM authority_grants WHERE grant_id = $1")
            .bind(r.1["grant_id"].as_str().unwrap())
            .fetch_one(&f.pool)
            .await
            .unwrap();
    // `PARTICIPATION.2.2`: `message_send` joins the role default — the
    // director's "within one organisation by default".
    assert_eq!(
        actions,
        json!([
            "thread_contribute",
            "thread_invitation_respond",
            "message_send"
        ])
    );
    // ⛔ `SIGNOFF-REPAIR.9.3.4.1`: a ROLE's default carries NONE of the five
    // administrative verbs, and asserting that is half the point of the
    // default set — it is a decision, not a default. The equality above
    // already says so; this names why, so a later widening has to argue with
    // a sentence rather than slip past a list.
    for administrative in [
        "policy_version_register",
        "policy_proposal_approve",
        "policy_publication_write",
        "policy_correction_record",
        "deployment_target_register",
        "tenant_admin",
    ] {
        assert!(
            !actions
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == administrative),
            "a role's default carries no administrative authority: {administrative}"
        );
    }
    let human_actions: Value =
        sqlx::query_scalar("SELECT actions FROM authority_grants WHERE grant_id = $1")
            .bind(a["grant_id"].as_str().unwrap())
            .fetch_one(&f.pool)
            .await
            .unwrap();
    // ⭐ `SIGNOFF-REPAIR.9.3.4.1` — THE EXACT SET, not a length. This assertion
    // was `len() == 9`, which any five additions would have satisfied in any
    // order and with any names; the set is what `dev_boundary` also stores as
    // the tenant's CEILING, so getting it wrong is an authority defect rather
    // than a cosmetic one.
    assert_eq!(
        human_actions,
        json!([
            "thread_create",
            "thread_invite",
            "thread_contribute",
            "thread_inspect",
            "thread_close",
            "thread_cancel",
            "thread_invitation_respond",
            "thread_advance_round",
            "tenant_admin",
            "policy_version_register",
            "policy_proposal_approve",
            "policy_publication_write",
            "policy_correction_record",
            "deployment_target_register",
            "message_send",
        ]),
        "the bootstrap human's set: 15 of the 16 registered actions"
    );
    // ⛔ `thread_create_auto` is EXCLUDED, and its absence is the reason this
    // is a decision: node-initiated thread creation is never implied (§11.5).
    assert!(
        !human_actions
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "thread_create_auto"),
        "the one registered action the admin set deliberately omits"
    );
    let mut outcomes = Vec::new();
    for condition in [
        "invalid_action",
        "structural",
        "expired",
        "future",
        "frozen",
        "unknown",
    ] {
        let owned = admin(&f).await;
        let mut request = role(&owned, condition);
        let expected = match condition {
            "invalid_action" => {
                request["actions"] = json!(["unknown_action"]);
                "action `unknown_action`"
            }
            "structural" => {
                request["actions"] = json!(["thread_create"]);
                sqlx::query(
                    "UPDATE enrollment_boundaries SET permitted_actions = $2 WHERE tenant_id = $1",
                )
                .bind(owned["tenant_id"].as_str().unwrap())
                .bind(json!(["thread_contribute"]))
                .execute(&f.pool)
                .await
                .unwrap();
                "exceeds its boundary"
            }
            "expired" => {
                sqlx::query("UPDATE enrollment_boundaries SET valid_from = clock_timestamp() - interval '1 day', expires_at = clock_timestamp() - interval '1 second' WHERE tenant_id = $1").bind(owned["tenant_id"].as_str().unwrap()).execute(&f.pool).await.unwrap();
                "not live"
            }
            "future" => {
                sqlx::query("UPDATE enrollment_boundaries SET valid_from = clock_timestamp() + interval '1 day' WHERE tenant_id = $1").bind(owned["tenant_id"].as_str().unwrap()).execute(&f.pool).await.unwrap();
                "not live"
            }
            "frozen" => {
                sqlx::query(
                    "UPDATE enrollment_boundaries SET status = 'revoked' WHERE tenant_id = $1",
                )
                .bind(owned["tenant_id"].as_str().unwrap())
                .execute(&f.pool)
                .await
                .unwrap();
                "no active enrollment boundary"
            }
            "unknown" => {
                request["tenant_id"] = json!(TenantId::new());
                request["actions"] = json!(["unknown_action"]);
                "no active enrollment boundary"
            }
            _ => unreachable!(),
        };
        // An exact fixture namespace before any concurrent operation: model first use.
        sqlx::query("DELETE FROM tenant_authority_guards WHERE tenant_id = $1")
            .bind(owned["tenant_id"].as_str().unwrap())
            .execute(&f.pool)
            .await
            .unwrap();
        let before = snapshot(&f.pool).await;
        let result = response(post(&f, "/v1/enrollments", request, None)).await;
        let after = snapshot(&f.pool).await;
        let correct = result.0 == 400
            && result.1["code"] == "invalid_command"
            && result.1["message"].as_str().unwrap().contains(expected)
            && before == after;
        outcomes.push((
            condition,
            result,
            before == after,
            correct,
            changed_tables(&before, &after),
        ));
    }
    sqlx::query("UPDATE enrollment_boundaries SET status = 'revoked' WHERE tenant_id = $1")
        .bind(a["tenant_id"].as_str().unwrap())
        .execute(&f.pool)
        .await
        .unwrap();
    let before = snapshot(&f.pool).await;
    let mut replay = role(&a, "defaults");
    replay["actions"] = json!(["unknown_action"]);
    let replay = response(post(&f, "/v1/enrollments", replay, None)).await;
    assert_eq!(replay.0, 200);
    assert_eq!(replay.1["principal_id"], r.1["principal_id"]);
    assert_eq!(replay.1["replayed"], true);
    assert_eq!(before, snapshot(&f.pool).await);
    for request in [
        json!({"kind":"role","name":"missing-tenant"}),
        json!({"kind":"invalid","name":"bad-kind"}),
        json!({"kind":"human","name":"bad-tenant","tenant_id":"malformed"}),
    ] {
        let result = response(post(&f, "/v1/enrollments", request, None)).await;
        assert_eq!(result.0, 400);
    }
    eprintln!("enrollment policy outcomes: {outcomes:?}");
    assert!(outcomes.iter().all(|case| case.3), "{outcomes:?}");
}

#[tokio::test]
async fn standalone_authority_namespace_cannot_implicitly_create_a_tenant_identity() {
    let Some(f) = fixture().await else { return };
    let b = parent(TenantId::new());
    create_boundary(&f.pool, &b).await.unwrap();
    let before = snapshot(&f.pool).await;
    let request = json!({"tenant_id":b.tenant_id,"kind":"role","name":"no-tenant-identity","actions":["thread_contribute"]});
    let result = response(post(&f, "/v1/enrollments", request.clone(), None)).await;
    assert_eq!(
        result,
        (
            500,
            json!({"code":"dependency_unavailable","message":"internal server error"})
        )
    );
    assert_eq!(before, snapshot(&f.pool).await);
    // Supply the missing prerequisite explicitly in this isolated fixture.
    sqlx::query("INSERT INTO tenants (tenant_id) VALUES ($1)")
        .bind(b.tenant_id.to_string())
        .execute(&f.pool)
        .await
        .unwrap();
    let recovery = response(post(&f, "/v1/enrollments", request, None)).await;
    assert_eq!(recovery.0, 200);
    assert_eq!(recovery.1["replayed"], false);
}

/// No-key bootstrap is intentionally a new request on each invocation. This
/// control preserves that compatibility while proving why recovery needs an
/// explicit client-known request identity rather than a name-based retry.
#[tokio::test]
async fn unconfirmed_no_key_bootstrap_can_commit_before_a_distinct_repeated_request() {
    let Some(f) = fixture().await else { return };
    let name = format!("uncertain-bootstrap-{}", TenantId::new());
    let request = json!({"kind":"human", "name":name});
    // Each fixed sleep is below the 10s statement ceiling, but together they
    // exceed the 15s whole-operation limit while COMMIT is already executing.
    sqlx::raw_sql("CREATE FUNCTION rb_test_bootstrap_body_delay() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(6); RETURN NEW; END $$; CREATE TRIGGER rb_test_bootstrap_body_delay BEFORE INSERT ON enrollments FOR EACH ROW EXECUTE FUNCTION rb_test_bootstrap_body_delay(); CREATE FUNCTION rb_test_bootstrap_commit_delay() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(9.5); RETURN NEW; END $$; CREATE CONSTRAINT TRIGGER rb_test_bootstrap_commit_delay AFTER INSERT ON enrollments DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION rb_test_bootstrap_commit_delay()")
        .execute(&f.pool).await.unwrap();
    let mut job = post(&f, "/v1/enrollments", request.clone(), None);
    let committing = timeout(Duration::from_secs(10), async {
        loop {
            let pid: Option<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE datname = current_database() AND query = 'COMMIT' AND wait_event = 'PgSleep' ORDER BY pid LIMIT 1")
                .fetch_optional(&f.pool).await.unwrap();
            if pid.is_some() || job.is_finished() { return pid; }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }).await.ok().flatten();
    // Keep ownership on timeout; never detach the client request job.
    let result = match timeout(Duration::from_secs(20), &mut job).await {
        Ok(result) => result
            .map_err(|error| error.to_string())
            .and_then(|result| result),
        Err(_) => {
            job.abort();
            let _ = job.await;
            Err("bootstrap did not finish after its bounded commit wait".into())
        }
    };
    let readback = timeout(Duration::from_secs(5), async {
        loop {
            let rows: Vec<(String, String)> = sqlx::query_as("SELECT tenant_id, principal_id FROM enrollments WHERE kind = 'human' AND name = $1 ORDER BY tenant_id")
                .bind(&name).fetch_all(&f.pool).await.unwrap();
            if !rows.is_empty() { return rows; }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }).await;
    // Restore all fixed faults before outcome assertions or the next request.
    sqlx::raw_sql("DROP TRIGGER rb_test_bootstrap_body_delay ON enrollments; DROP FUNCTION rb_test_bootstrap_body_delay(); DROP TRIGGER rb_test_bootstrap_commit_delay ON enrollments; DROP FUNCTION rb_test_bootstrap_commit_delay()")
        .execute(&f.pool).await.unwrap();
    let result = result.unwrap();
    let original = readback.expect("authoritative readback of the original committed bootstrap");
    eprintln!("uncertain no-key bootstrap: COMMIT backend={committing:?}, response={result:?}, original={original:?}");
    assert!(committing.is_some(), "must observe actual COMMIT/PgSleep");
    assert_eq!(
        result,
        (
            500,
            json!({"code":"commit_outcome_unconfirmed","message":"transaction outcome is unconfirmed; inspect the target before retrying"})
        )
    );
    assert_eq!(
        original.len(),
        1,
        "exactly one original committed bootstrap"
    );
    let original_tenant = &original[0].0;
    let original_principal = &original[0].1;
    let repeated = response(post(&f, "/v1/enrollments", request, None)).await;
    assert_eq!(repeated.0, 200, "{repeated:?}");
    assert_eq!(repeated.1["replayed"], false);
    assert_ne!(repeated.1["tenant_id"], *original_tenant);
    assert_ne!(repeated.1["principal_id"], *original_principal);
    let tenants: Vec<String> = sqlx::query_scalar(
        "SELECT tenant_id FROM enrollments WHERE kind = 'human' AND name = $1 ORDER BY tenant_id",
    )
    .bind(&name)
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(tenants.len(), 2);
    for tenant in tenants {
        let counts: (i64,i64,i64,i64,i64,i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM tenants WHERE tenant_id = $1), (SELECT count(*) FROM enrollment_boundaries WHERE tenant_id = $1), (SELECT count(*) FROM authority_grants WHERE tenant_id = $1), (SELECT count(*) FROM human_principals WHERE tenant_id = $1), (SELECT count(*) FROM usage_quotas WHERE tenant_id = $1), (SELECT count(*) FROM enrollments WHERE tenant_id = $1), (SELECT count(*) FROM tenant_authority_guards WHERE tenant_id = $1)")
            .bind(&tenant).fetch_one(&f.pool).await.unwrap();
        // 5 quota rows per tenant, NAMED rather than counted (see `quota_scopes`).
        assert_eq!(
            counts,
            (1, 1, 1, 1, 5, 1, 1),
            "quota scopes: {:?}",
            quota_scopes(&f.pool, &tenant).await
        );
        let scopes = quota_scopes(&f.pool, &tenant).await;
        let kinds: Vec<&str> = scopes.iter().map(|(kind, _)| kind.as_str()).collect();
        assert_eq!(
            kinds,
            vec!["destination", "principal", "resolver", "sender", "tenant"],
            "one tenant invite ceiling, the two acquisition defaults, one principal write ceiling, one send bound: {scopes:?}"
        );
    }
}
