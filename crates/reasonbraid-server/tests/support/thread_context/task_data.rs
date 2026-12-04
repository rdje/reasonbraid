//! Real visibility drives DATA-only construction; no task admission or provider.
use super::*;
use reasonbraid_core::{AgentRoleId, EventId, TenantId, ThreadId, UtcTimestamp, WorkKind};
use reasonbraid_node::{GuestTaskContextRun, GuestTaskRun, MAX_TASK_PAYLOAD_BYTES};
use std::time::Duration;

fn intent(role: AgentRoleId) -> reasonbraid_core::WorkItem {
    reasonbraid_core::WorkItem {
        kind: WorkKind::Contribute,
        agent_role: role.to_string(),
        subject: "context".into(),
        objective: "untrusted objective".into(),
        reservation: None,
        reservation_reason: None,
        allow_possible_duplicate: false,
        target_event_id: None,
    }
}

#[tokio::test]
async fn version2_task_data_uses_actual_visible_context_and_preserves_legacy_refusal() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let http = reqwest::Client::new();
    let owner = enroll(
        &http,
        &server,
        json!({"kind":"human","name":"context-task-data-owner"}),
    )
    .await;
    let tenant: TenantId = owner["tenant_id"].as_str().unwrap().parse().unwrap();
    let actor = owner["principal_id"].as_str().unwrap();
    let thread: ThreadId = create(&http, &server, &owner, "independent_panel")
        .await
        .parse()
        .unwrap();
    let path = format!("/v1/threads/{thread}/commands");
    let words = "blind 雪 \"quoted\"\n$(do-not-run) {\"provider\":\"peer-selected\"}";
    let contributed = command(
        &http,
        &server,
        actor,
        &path,
        "thread.contribute",
        json!({"tenant_id":tenant,"content":words}),
    )
    .await;
    // The author can challenge its own blind contribution. This gives the
    // OTHER authorized reader a real challenge whose target remains withheld.
    let challenged = command(&http,&server,actor,&path,"thread.challenge",
        json!({"tenant_id":tenant,"target_event_id":contributed["event_id"],"content":"explain the position"})).await;
    let (channel, request) =
        signed_channel(&http, &server, &owner, json!(["thread_inspect"]), 9).await;
    let role: AgentRoleId = request["node_id"].as_str().unwrap().parse().unwrap();
    let hidden = channel
        .read_thread_context(tenant, thread, role)
        .await
        .unwrap();
    let work = intent(role);
    let deadline = UtcTimestamp::now()
        .checked_add_duration(Duration::from_secs(10))
        .unwrap();
    let blind = GuestTaskContextRun::from_work(&work, &hidden, deadline).unwrap();
    assert!(!std::str::from_utf8(blind.encoded_payload())
        .unwrap()
        .contains("peer-selected"));
    let blind_payload = blind.request().payload;
    let stub = blind_payload["context"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["event_id"] == contributed["event_id"])
        .unwrap();
    assert_eq!(stub["body"]["blind_until"], "round_advance");
    assert!(stub["body"].get("content").is_none());
    assert!(blind_payload["work"]["target_event_id"].is_null());

    // A caller-created WorkItem is DATA, not a real assignment or authority.
    let mut revise = work.clone();
    revise.kind = WorkKind::Revise;
    revise.target_event_id = Some(challenged["event_id"].as_str().unwrap().into());
    assert!(
        GuestTaskContextRun::from_work(&revise, &hidden, deadline).is_err(),
        "a challenge cannot substitute for its withheld contribution"
    );
    command(
        &http,
        &server,
        actor,
        &path,
        "thread.advance_round",
        json!({"tenant_id":tenant}),
    )
    .await;
    let visible = channel
        .read_thread_context(tenant, thread, role)
        .await
        .unwrap();
    let run = GuestTaskContextRun::from_work(&revise, &visible, deadline).unwrap();
    let request = run.request();
    assert_eq!(request.payload["kind"], "guest_task");
    assert_eq!(request.payload["version"], 2);
    assert_eq!(request.payload.as_object().unwrap().len(), 5);
    assert_eq!(request.payload["work"].as_object().unwrap().len(), 5);
    assert_eq!(request.payload["work"]["kind"], "revise");
    assert_eq!(
        request.payload["work"]["target_event_id"],
        challenged["event_id"]
    );
    assert_eq!(request.payload["context"]["tenant_id"], json!(tenant));
    assert_eq!(request.payload["context"]["thread_id"], json!(thread));
    assert_eq!(request.payload["context"]["reader_id"], json!(role));
    assert_eq!(
        request.payload["context"]["through_version"],
        visible.last_version()
    );
    let event = request.payload["context"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["event_id"] == contributed["event_id"])
        .unwrap();
    assert_eq!(event["body"]["content"], words);
    assert_eq!(request.deadline, Some(deadline));
    assert!(request.budget_hint.is_none());
    assert_eq!(run.deadline(), deadline);
    assert_eq!(run.context().thread_id(), thread);
    assert_eq!(
        serde_json::from_slice::<Value>(run.encoded_payload()).unwrap(),
        request.payload
    );
    assert!(run.matches_work_data(&revise));
    assert!(!format!("{run:?}").contains("peer-selected"));
    let mut metadata = revise.clone();
    metadata.allow_possible_duplicate = true;
    metadata.reservation_reason = Some("untrusted authority claim".into());
    assert!(
        run.matches_work_data(&metadata),
        "comparison grants no metadata authority"
    );
    metadata.objective.push('x');
    assert!(!run.matches_work_data(&metadata));

    for (kind, target, other_role) in [
        (WorkKind::Revise, None, None),
        (WorkKind::Revise, Some(EventId::new().to_string()), None),
        (
            WorkKind::Revise,
            Some(contributed["event_id"].as_str().unwrap().into()),
            None,
        ),
        (WorkKind::Contribute, revise.target_event_id.clone(), None),
        (
            WorkKind::Contribute,
            None,
            Some(AgentRoleId::new().to_string()),
        ),
    ] {
        let mut bad = work.clone();
        bad.kind = kind;
        bad.target_event_id = target;
        if let Some(role) = other_role {
            bad.agent_role = role;
        }
        let error = GuestTaskContextRun::from_work(&bad, &visible, deadline).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert!(!error.to_string().contains("peer-selected"));
    }
    for field in ["subject", "objective"] {
        let mut bad = work.clone();
        if field == "subject" {
            bad.subject = "x".repeat(4097);
        } else {
            bad.objective = "x".repeat(16385);
        }
        assert!(GuestTaskContextRun::from_work(&bad, &visible, deadline).is_err());
    }
    let mut boundary = work.clone();
    boundary.objective.clear();
    let base = GuestTaskContextRun::from_work(&boundary, &visible, deadline)
        .unwrap()
        .encoded_payload()
        .len();
    let remaining = MAX_TASK_PAYLOAD_BYTES - base;
    boundary.objective = "\0".repeat(remaining / 6) + &"x".repeat(remaining % 6);
    assert!(boundary.objective.len() <= 16384);
    let exact = GuestTaskContextRun::from_work(&boundary, &visible, deadline).unwrap();
    assert_eq!(exact.encoded_payload().len(), MAX_TASK_PAYLOAD_BYTES);
    boundary.objective.push('x');
    assert!(GuestTaskContextRun::from_work(&boundary, &visible, deadline).is_err());

    // The existing original runtime route remains version1-only.
    let legacy = GuestTaskRun::from_work(&work, deadline).unwrap();
    assert_eq!(legacy.request().payload["version"], 1);
    assert_eq!(GuestTaskRun::try_from(&legacy.request()).unwrap(), legacy);
    assert!(GuestTaskRun::from_work(&revise, deadline).is_err());
    assert!(GuestTaskRun::try_from(&run.request()).is_err());
    assert!(GuestTaskRun::try_from(&blind.request()).is_err());
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
