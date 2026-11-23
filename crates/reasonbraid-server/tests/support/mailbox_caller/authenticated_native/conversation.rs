//! Two real signed peers, fixed distinct replies and no third Native attempt.
use super::*;
use reasonbraid_node::{
    MailboxWireMetadataResult, MailboxWireOperation, MailboxWireReportState,
    PreparedMailboxExchange,
};

fn attempts(peer: &NativePeer) -> (usize, usize) {
    let runtime = std::fs::read_dir(peer._fixture.join("runtime-attempts"))
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().file_type().unwrap().is_dir())
        .count();
    let provider = std::fs::read_dir(&peer.gate.provider)
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .path()
                .join("request.json")
                .is_file()
        })
        .count();
    (runtime, provider)
}

pub(super) async fn effects(pool: &PgPool, tenant: &str) -> Value {
    // Exclude legitimate authentication/scan diagnostics. Compare committed
    // domain messages, original reports, quota uses and exact accounting rows.
    sqlx::query_scalar(r#"SELECT jsonb_build_object(
        'commands',(SELECT COALESCE(jsonb_agg(to_jsonb(c) ORDER BY command_id),'[]'::jsonb) FROM mailbox_commands c WHERE tenant_id=$1),
        'reports',(SELECT COALESCE(jsonb_agg(to_jsonb(r) ORDER BY event_id),'[]'::jsonb) FROM mailbox_report_receipts r WHERE tenant_id=$1),
        'answers',(SELECT COALESCE(jsonb_agg(to_jsonb(a) ORDER BY input_message_id),'[]'::jsonb) FROM mailbox_answers a WHERE tenant_id=$1),
        'accounting',(SELECT COALESCE(jsonb_agg(to_jsonb(a) ORDER BY command_id),'[]'::jsonb) FROM mailbox_accounting_effective a WHERE tenant_id=$1),
        'messages',(SELECT COALESCE(jsonb_agg(to_jsonb(m) ORDER BY message_id),'[]'::jsonb) FROM role_messages m WHERE tenant_id=$1),
        'quota',(SELECT COALESCE(jsonb_agg(to_jsonb(e) ORDER BY event_id),'[]'::jsonb) FROM quota_events e JOIN usage_quotas q USING(quota_id) WHERE q.tenant_id=$1 AND q.scope_kind='sender'))"#)
        .bind(tenant).fetch_one(pool).await.unwrap()
}

async fn replay(peer: &NativePeer, accepted: &Accepted) {
    assert_eq!(accepted.saved.channel_version, 9);
    assert_eq!(
        accepted.saved.disposition,
        reasonbraid_node::MailboxReportDisposition::Ordinary
    );
    let value = peer
        .node
        .channel()
        .prepared_mailbox_exchange(
            MailboxWireOperation::Report {
                event_id: accepted.saved.event_id,
                report: accepted.saved.report.clone(),
            },
            peer.tenant,
            peer.node.node_id().parse().unwrap(),
        )
        .await
        .unwrap();
    let metadata = match value {
        PreparedMailboxExchange::Metadata(value) => value,
        PreparedMailboxExchange::Original(_) => panic!("report replay cannot receive an Original"),
    };
    match metadata.result() {
        MailboxWireMetadataResult::ReportAccepted {
            event_id,
            command_id,
            state,
            replayed,
            channel_version,
            ..
        } => {
            assert_eq!(*event_id, accepted.saved.event_id);
            assert_eq!(*command_id, accepted.saved.report.command_id);
            assert!(matches!(state, MailboxWireReportState::Answered));
            assert!(*replayed);
            assert_eq!(*channel_version, 9);
        }
        other => panic!(
            "original accepted report replay required: {}",
            serde_json::to_string(other).unwrap()
        ),
    }
}

#[tokio::test]
#[ignore = "explicit pinned Native mailbox artifacts/assets, owned PG and 8GiB admission; two actual signed9 peers"]
async fn two_signed_peers_reply_once_and_stop_at_depth_before_third_native_attempt() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let gates = Arc::new(Mutex::new(Vec::new()));
    let server = ObservedServer::start(&pool, gates.clone()).await;
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"two-native-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let human = owner["principal_id"].as_str().unwrap();
    let a = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"two-native-a","tenant_id":tenant}),
    )
    .await;
    let a = a["principal_id"].as_str().unwrap();
    let b = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"two-native-b","tenant_id":tenant}),
    )
    .await;
    let b = b["principal_id"].as_str().unwrap();
    grant_and_policy(&pool, &client, &server, tenant, human, b).await;
    grant_and_policy(&pool, &client, &server, tenant, human, a).await;
    let mut first = NativePeer::start(&pool, &server, &gates, tenant, b, a, "positive").await;
    let mut second =
        NativePeer::start(&pool, &server, &gates, tenant, a, b, "mailbox-ceiling").await;
    let ordinary_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM node_events WHERE node_id IN ($1,$2)")
            .bind(a)
            .bind(b)
            .fetch_one(&pool)
            .await
            .unwrap();
    let response = client.post(format!("{}/v1/messages",server.base_url())).header(PRINCIPAL_HEADER,a)
        .json(&json!({"recipient_role":b,"kind":"question","body":INPUT,"idempotency_key":"two-native-input"}))
        .send().await.unwrap();
    assert_eq!(response.status(), 201);
    let input = response.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned();

    first.complete("First authenticated mailbox input").await;
    let first_answer = accepted_answer(&pool, &first, &input, &input, ANSWER).await;
    // The second input is the real committed first reply, with inherited root,
    // recipient and depth. No caller manufactures another command or WorkItem.
    second.complete(ANSWER).await;
    let full = format!("\r\n{}\t x\r\n", "€".repeat(21843));
    assert_eq!(full.len(), 65536);
    assert_ne!(full, ANSWER);
    let second_answer = accepted_answer(&pool, &second, &first_answer.reply, &input, &full).await;
    assert_ne!(first_answer.reply, second_answer.reply);
    assert_eq!(attempts(&first), (1, 1));
    assert_eq!(attempts(&second), (1, 1));
    let lineage: Vec<(String,i64)> = sqlx::query_as("SELECT root_message_id,input_depth FROM mailbox_message_lineage WHERE tenant_id=$1 ORDER BY input_depth")
        .bind(tenant).fetch_all(&pool).await.unwrap();
    assert_eq!(
        lineage,
        vec![(input.clone(), 0), (input.clone(), 1), (input.clone(), 2)]
    );
    let before = effects(&pool, tenant).await;
    for key in ["commands", "reports", "answers", "accounting"] {
        assert_eq!(before[key].as_array().unwrap().len(), 2, "{key}");
    }
    assert_eq!(before["messages"].as_array().unwrap().len(), 3);
    let quotas = before["quota"].as_array().unwrap();
    assert_eq!(
        quotas.len(),
        3,
        "one initiating send and two automatic replies"
    );
    assert!(quotas.iter().all(|event| event["kind"] == "use"));
    let charged = before["accounting"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            assert_eq!(row["state"], "answered");
            assert_eq!(row["accounting_valid"], true);
            serde_json::from_value::<BudgetDimensions>(row["effective_dimensions"].clone()).unwrap()
        })
        .fold(BudgetDimensions::default(), |total, usage| {
            total.add(&usage).unwrap()
        });
    assert_eq!(
        serde_json::to_value(&charged).unwrap(),
        json!({"calls":2,"input_tokens":2,"output_tokens":2,"wall_clock_seconds":160})
    );
    let root: BudgetDimensions = serde_json::from_value(root_limits()).unwrap();
    let attempt: BudgetDimensions = serde_json::from_value(attempt_limits()).unwrap();
    assert!(
        root.subtract(&charged).unwrap().covers(&attempt),
        "budget remains for a further attempt; depth is the separate barrier"
    );

    replay(&first, &first_answer).await;
    assert_eq!(effects(&pool, tenant).await, before);
    replay(&second, &second_answer).await;
    assert_eq!(effects(&pool, tenant).await, before);
    assert_eq!(attempts(&first), (1, 1));
    assert_eq!(attempts(&second), (1, 1));

    // Current role/grants and enough resource budget remain. Depth2 cannot
    // authorize another reply, so the normal Worker observes non-admission.
    first.worker.tick().await.unwrap();
    assert_eq!(
        first.worker.mailbox_progress().await,
        Some(MailboxWorkerProgress::Metadata)
    );
    let pending = first
        .node
        .journal()
        .mailbox_controller_claim()
        .await
        .unwrap()
        .unwrap();
    assert!(pending.command_id.is_none());
    assert_eq!(attempts(&first), (1, 1));
    assert_eq!(attempts(&second), (1, 1));
    assert_eq!(effects(&pool, tenant).await, before);
    let response = client
        .get(format!("{}/v1/messages", server.base_url()))
        .header(PRINCIPAL_HEADER, b)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let page: Value = response.json().await.unwrap();
    let waiting = page["messages"].as_array().unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0]["message_id"], second_answer.reply);
    assert_eq!(waiting[0]["body"], full);
    assert!(waiting[0]["acknowledged_at"].is_null());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM node_events WHERE node_id IN ($1,$2)")
            .bind(a)
            .bind(b)
            .fetch_one(&pool)
            .await
            .unwrap(),
        ordinary_before
    );
    println!("two-peer authenticated Native witness: two actual signed9 roles/normal Workers, sequential original VMs/TLS1.3 known completions, first small reply and distinct full65536 reply with inherited depths0/1/2 and exact root/routing; each original accepted/retired once, local charges/joins once, central two charges/two ACKs/three sender quota uses. Exact original report replays preserve all domain rows and producer counts; enough budget remains while depth2 refuses a third Native attempt, final full reply stays manually readable/unacknowledged. Synthetic authority/provider, no semantic/production/full qualification");
    drop(first);
    drop(second);
    server.finish().await;
}
