//! Matched prune-window controls, promoted from DOC0302 for R0758.
use super::*;

// Keep the signed millisecond duration limit used by the original diagnostics.
const LEGACY_DURATION_MAX_SECONDS: i64 = i64::MAX / 1_000;

fn checked_utc(at: OffsetDateTime) -> Option<UtcTimestamp> {
    UtcTimestamp::from_unix_parts(at.unix_timestamp(), at.nanosecond())
}

async fn snapshot(pool: &PgPool, tenant: &str, node: &str) -> Value {
    let mut result = serde_json::Map::new();
    // The table/column names are reviewed literals. Values stay bound parameters.
    for (key, table, column, value) in [
        ("tenant", "tenants", "tenant_id", tenant),
        ("nodes", "nodes", "node_id", node),
        ("inbox", "node_inbox", "node_id", node),
        ("cursors", "node_inbox_cursors", "node_id", node),
        ("keys", "node_keys", "node_id", node),
        ("certificates", "node_certificates", "node_id", node),
        ("hosts", "hosts", "tenant_id", tenant),
        ("enrollments", "enrollments", "tenant_id", tenant),
        ("boundaries", "enrollment_boundaries", "tenant_id", tenant),
        ("grants", "authority_grants", "tenant_id", tenant),
        ("admissions", "authorization_records", "tenant_id", tenant),
        ("effects", "administrative_effects", "tenant_id", tenant),
    ] {
        let query = format!(
            "SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text), '[]'::jsonb) \
             FROM {table} t WHERE {column} = $1"
        );
        let rows: Value = sqlx::query_scalar(&query)
            .bind(value)
            .fetch_one(pool)
            .await
            .expect("complete bounded snapshot");
        result.insert(key.to_owned(), rows);
    }
    Value::Object(result)
}

async fn request(client: &reqwest::Client, base: &str, principal: &str, body: &Value) -> Value {
    match client
        .post(format!("{base}/v1/nodes/inbox/prune"))
        .header(PRINCIPAL_HEADER, principal)
        .json(body)
        .send()
        .await
    {
        Ok(response) => {
            let status = response.status().as_u16();
            let receipt = response
                .headers()
                .get("x-reasonbraid-authorization")
                .map(|value| value.to_str().expect("receipt header").to_owned());
            match response.text().await {
                Ok(text) => json!({"kind": "http", "status": status, "receipt": receipt,
                    "body": serde_json::from_str::<Value>(&text).ok(), "text": text}),
                Err(error) => json!({"kind": "body_error", "status": status,
                    "receipt": receipt, "error": error.to_string()}),
            }
        }
        Err(error) => json!({"kind": "transport_error", "error": error.to_string(),
            "debug": format!("{error:?}"), "timeout": error.is_timeout(),
            "connect": error.is_connect(), "request": error.is_request()}),
    }
}

async fn window_case(case: &str, age: i64, desired_status: u16) {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .unwrap();
    let (tenant, principal) = bootstrap_admin(&client, &base).await;
    let node = "nod_00000000-0000-7000-8000-000000000758";
    seed_node_in(&pool, node, &tenant).await;
    let ca = Arc::new(ensure_server_ca(&pool).await.unwrap());
    let state = NodeChannelState::new(pool.clone(), ca);
    for command in ["cmd_window_removable", "cmd_window_quarantine"] {
        enqueue_in(&state, node, command, &tenant).await;
    }
    sqlx::query(
        "UPDATE node_inbox SET acknowledged_at = clock_timestamp() - interval '2 hours', \
         quarantined_at = CASE WHEN command_id = 'cmd_window_quarantine' \
             THEN clock_timestamp() - interval '2 hours' ELSE NULL END, \
         quarantine_reason = CASE WHEN command_id = 'cmd_window_quarantine' \
             THEN 'retained quarantine evidence' ELSE NULL END WHERE node_id = $1",
    )
    .bind(node)
    .execute(&pool)
    .await
    .unwrap();
    let probe_at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&pool)
        .await
        .unwrap();
    let duration = (-LEGACY_DURATION_MAX_SECONDS..=LEGACY_DURATION_MAX_SECONDS)
        .contains(&age)
        .then(|| time::Duration::seconds(age));
    let cutoff = duration
        .and_then(|delta| probe_at.checked_sub(delta))
        .and_then(checked_utc);
    let probe_at = checked_utc(probe_at).expect("database clock in the supported UTC range");
    let backend: Value = sqlx::query_scalar(
        "SELECT jsonb_build_object('version', current_setting('server_version'), \
         'version_num', current_setting('server_version_num'), \
         'timezone', current_setting('TimeZone'), \
         'finite_floor', (date 'J0')::text, \
         'finite_floor_epoch', extract(epoch FROM (date 'J0')::timestamp AT TIME ZONE 'UTC')::text)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let before = snapshot(&pool, &tenant, node).await;
    let body = json!({"tenant_id": tenant, "node_id": node, "min_age_seconds": age});
    println!("PRUNE_WINDOW_BEGIN {case}");
    let reply = request(&client, &base, &principal, &body).await;
    let after = snapshot(&pool, &tenant, node).await;
    let recovery = request(
        &client,
        &base,
        &principal,
        &json!({"tenant_id": tenant, "node_id": node, "min_age_seconds": 60}),
    )
    .await;
    let recovered = snapshot(&pool, &tenant, node).await;
    let observation = json!({"case": case, "request": body, "principal": principal,
            "probe_at": probe_at, "duration_supported": duration.is_some(),
            "date_supported": cutoff.is_some(), "probe_cutoff": cutoff,
            "duration_max_seconds": LEGACY_DURATION_MAX_SECONDS,
            "backend": backend, "before": before, "reply": reply, "after": after,
            "recovery": recovery, "recovered": recovered});
    println!("PRUNE_WINDOW_JSON {observation}");
    assert_eq!(recovery["status"], 200, "healthy public recovery");
    assert_eq!(
        reply["kind"], "http",
        "request must return a controlled response"
    );
    assert_eq!(reply["status"], desired_status, "supported-window contract");
    assert_receipts_and_state(&observation, desired_status);
}

fn assert_receipts_and_state(row: &Value, desired_status: u16) {
    let before = &row["before"];
    let after = &row["after"];
    let recovered = &row["recovered"];
    for (key, value) in before.as_object().unwrap() {
        if !matches!(key.as_str(), "inbox" | "admissions" | "effects") {
            assert_eq!(&after[key], value, "initial request changed {key}");
            assert_eq!(&recovered[key], value, "recovery changed {key}");
        }
    }
    assert_eq!(before["admissions"], json!([]));
    assert_eq!(before["effects"], json!([]));
    let retained = before["inbox"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| !item["quarantined_at"].is_null())
        .unwrap();
    assert_eq!(recovered["inbox"], json!([retained]));
    let removed = matches!(row["case"].as_str().unwrap(), "zero" | "normal");
    assert_eq!(
        after["inbox"],
        if removed {
            json!([retained])
        } else {
            before["inbox"].clone()
        }
    );
    let admissions = after["admissions"].as_array().unwrap();
    assert_eq!(
        admissions.len(),
        1,
        "every eligible request retains its admission"
    );
    let admission = &admissions[0];
    assert_eq!(admission["decision"], "allowed");
    assert_eq!(admission["action"], "tenant_admin");
    assert_eq!(admission["tenant_id"], row["request"]["tenant_id"]);
    assert_eq!(admission["record_id"], row["reply"]["receipt"]);
    let effects = after["effects"].as_array().unwrap();
    if desired_status == 400 {
        assert!(effects.is_empty());
        assert_eq!(row["reply"]["body"]["code"], "invalid_command");
        let detail = if row["request"]["min_age_seconds"].as_i64().unwrap() < 0 {
            "min_age_seconds must be >= 0"
        } else {
            "min_age_seconds exceeds the supported retention window"
        };
        assert_eq!(row["reply"]["body"]["message"], detail);
    } else {
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0]["record_id"], admission["record_id"]);
        assert_eq!(effects[0]["effected_at"], admission["decided_at"]);
        assert_eq!(
            effects[0]["outcome"]["kind"],
            if removed { "applied" } else { "no_op" }
        );
        assert_eq!(row["reply"]["body"]["deleted"], i64::from(removed));
    }
    let recovered_admissions = recovered["admissions"].as_array().unwrap();
    assert_eq!(recovered_admissions.len(), 2);
    assert!(recovered_admissions.contains(admission));
    let recovery_admission = recovered_admissions
        .iter()
        .find(|item| item["record_id"] == row["recovery"]["receipt"])
        .unwrap();
    assert_ne!(recovery_admission["record_id"], admission["record_id"]);
    assert_eq!(recovery_admission["decision"], "allowed");
    let recovery_effect = recovered["effects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["record_id"] == row["recovery"]["receipt"])
        .unwrap();
    assert_eq!(
        recovery_effect["effected_at"],
        recovery_admission["decided_at"]
    );
    assert_eq!(row["recovery"]["body"]["deleted"], i64::from(!removed));
    assert_eq!(
        recovery_effect["outcome"]["kind"],
        if removed { "no_op" } else { "applied" }
    );
    assert_eq!(
        recovered["effects"].as_array().unwrap().len(),
        effects.len() + 1
    );
}

#[tokio::test]
async fn a_negative() {
    window_case("negative", -1, 400).await;
}

#[tokio::test]
async fn b_zero() {
    window_case("zero", 0, 200).await;
}

#[tokio::test]
async fn c_normal() {
    window_case("normal", 60, 200).await;
}

#[tokio::test]
async fn d_supported_large() {
    window_case("supported_large", 86400, 200).await;
}

#[tokio::test]
async fn e_duration_overflow() {
    window_case("duration_overflow", i64::MAX, 400).await;
}

#[tokio::test]
async fn f_date_overflow() {
    window_case("date_overflow", LEGACY_DURATION_MAX_SECONDS, 400).await;
}

#[tokio::test]
async fn g_store_unsupported() {
    window_case("store_unsupported", 315_360_000_000, 400).await;
}

#[tokio::test]
async fn h_supported_bc_window() {
    window_case("supported_bc", 100_000_000_000, 200).await;
}

#[tokio::test]
async fn i_store_boundary_codec() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let floor_epoch: i64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM (date 'J0')::timestamp AT TIME ZONE 'UTC')::bigint",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(floor_epoch, -210_866_803_200);
    let floor = OffsetDateTime::from_unix_timestamp(floor_epoch).unwrap();
    let bound: OffsetDateTime = sqlx::query_scalar("SELECT $1::timestamptz")
        .bind(floor)
        .fetch_one(&pool)
        .await
        .expect("finite floor accepted through the binary timestamp codec");
    let below = sqlx::query_scalar::<_, OffsetDateTime>("SELECT $1::timestamptz")
        .bind(floor - time::Duration::microseconds(1))
        .fetch_one(&pool)
        .await
        .expect_err("the preceding microsecond is outside PostgreSQL's finite range");
    let database_error = below.as_database_error().expect("native database refusal");
    let code = database_error.code().unwrap().into_owned();
    let healthy: i32 = sqlx::query_scalar("SELECT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    println!(
        "PRUNE_WINDOW_CODEC_JSON {}",
        json!({
            "floor_epoch": floor_epoch, "floor": checked_utc(floor).unwrap().to_rfc3339(),
            "bound": checked_utc(bound).unwrap().to_rfc3339(), "below_error_code": code,
            "below_error_message": database_error.message(), "healthy_query": healthy
        })
    );
    assert_eq!(bound, floor);
    assert_eq!(code, "22008");
    assert_eq!(healthy, 1);
}
