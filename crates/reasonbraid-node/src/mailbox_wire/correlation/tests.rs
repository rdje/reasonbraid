use super::*;
use reasonbraid_core::{AuthorizationRecordId, EventId, MailboxCommandId, NodeId, RequestId};
use serde_json::{json, Value};

const T0: &str = "2000-01-01T00:00:00Z";
const T1: &str = "2000-01-01T00:00:01Z";
struct Fixture {
    tenant: TenantId,
    role: AgentRoleId,
    node: NodeId,
    key: RequestId,
    command: MailboxCommandId,
    event: EventId,
    correction: EventId,
}
impl Fixture {
    fn new() -> Self {
        Self {
            tenant: TenantId::new(),
            role: AgentRoleId::new(),
            node: NodeId::new(),
            key: RequestId::new(),
            command: MailboxCommandId::new(),
            event: EventId::new(),
            correction: EventId::new(),
        }
    }
    fn request(&self, operation: Value) -> MailboxWireRequest {
        MailboxWireRequest::from_json_slice(
            &serde_json::to_vec(&json!({
                "channel_version":9,"node_id":self.node,"fencing_token":"controlled-private-token",
                "lease_epoch":7,"operation":operation
            }))
            .unwrap(),
        )
        .unwrap()
    }
    fn report(&self, uncertain: bool, outcome: Value) -> MailboxWireRequest {
        self.request(json!({"kind":if uncertain {"report_uncertain"} else {"report"},"event_id":self.event,
            "report":{"command_id":self.command,"attempt_id":reasonbraid_core::ProviderAttemptId::new(),"outcome":outcome}}))
    }
    fn receipt(&self, state: &str, epoch: i64, replayed: bool) -> Value {
        json!({"kind":"report_accepted","event_id":self.event,"command_id":self.command,
            "state":state,"accepted_lease_epoch":epoch,"channel_version":9,"accepted_at":T1,"replayed":replayed})
    }
    fn inspect(&self) -> Value {
        json!({"kind":"inspection","snapshot":{
            "command_id":self.command,"request_id":self.key,"input_message_id":"input",
            "reservation_id":reasonbraid_core::MailboxReservationId::new(),"issuing_lease_epoch":3,
            "issued_at":T0,"expires_at":T1,"held":resources(),"state":{"state":"offered"},
            "exposed_at":T0,"received_at":null,"closed_at":null,"attempt_id":null,"reported_usage":null,
            "charged_dimensions":null,"input_acknowledged_at":null,"report_receipt":null,"correction_receipt":null}})
    }
    fn original(&self) -> Value {
        json!({"channel_version":9,"result":{"kind":"original","request_id":self.key,"command":{
            "command_id":self.command,"input":{"tenant_id":self.tenant,"message_id":"input",
                "sender_role":AgentRoleId::new(),"recipient_role":self.role,"kind":"question","body":"exact\r\nanswer",
                "created_at":T0,"expires_at":T1},
            "root":{"root_message_id":"input","input_depth":0,"limits":{"per_attempt":resources(),"per_root":resources(),
                "max_reply_depth":1,"max_concurrent":1,"issued_at":T0,"expires_at":T1}},
            "reservation":{"reservation_id":reasonbraid_core::MailboxReservationId::new(),"held":resources(),"issued_at":T0,"expires_at":T1},
            "policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":7}}})
    }
    fn check(&self, request: &MailboxWireRequest, result: Value, expected: bool) {
        let metadata = MailboxWireMetadata::from_json_slice(
            &serde_json::to_vec(&json!({"channel_version":9,"result":result})).unwrap(),
        )
        .unwrap();
        let checked = request.check_metadata_data(&metadata, self.tenant, self.role);
        if expected {
            checked.unwrap();
        } else {
            assert_eq!(checked, Err(MailboxWireError::MismatchedResponse));
        }
    }
}
fn resources() -> Value {
    json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1})
}

#[test]
fn correlation_binds_only_actual_echoes_and_preserves_first_historical_acceptance() {
    let f = Fixture::new();
    let requests = [
        f.request(json!({"kind":"claim","request_id":f.key})),
        f.request(json!({"kind":"receipt","command_id":f.command})),
        f.report(false,json!({"status":"known_failure","reason":"execution_failed"})),
        f.report(true,json!({"status":"answer","body":"saved exact\r\nanswer"})),
        f.request(json!({"kind":"inspect_claim","request_id":f.key})),
        f.request(json!({"kind":"inspect_command","command_id":f.command})),
        f.request(json!({"kind":"check_start","command_id":f.command})),
        f.request(json!({"kind":"publish_saved","report_event_id":f.event,"correction_id":f.correction,"reason":"explicit correction"})),
    ];
    let results = [
        json!({"kind":"claim_known","request_id":f.key,"command_id":f.command,"authorization_id":AuthorizationRecordId::new(),"decided_at":T0}),
        json!({"kind":"received","command_id":f.command,"exposed_at":T0,"received_at":T1,"replayed":true}),
        f.receipt("closed_no_reply", 7, false),
        f.receipt("outcome_unknown", 7, false),
        f.inspect(),
        f.inspect(),
        json!({"kind":"start_checked","command_id":f.command,"tenant_id":f.tenant,"recipient_role":f.role,
            "node_id":f.node,"lease_epoch":7,"checked_at":T0,"handle_authorization_id":AuthorizationRecordId::new(),"send_authorization_id":AuthorizationRecordId::new()}),
        json!({"kind":"correction_published","correction_id":f.correction,"report_event_id":f.event,"reply_message_id":"reply","recorded_at":T1,"replayed":true}),
    ];
    for (i, result) in results.iter().enumerate() {
        for (j, request) in requests.iter().enumerate() {
            f.check(
                request,
                result.clone(),
                i == j || matches!((i, j), (4, 5) | (5, 4)),
            );
        }
    }
    // Every echoed identifier matters, even when its family remains well typed.
    for (index, field, value) in [
        (0, "request_id", json!(RequestId::new())),
        (1, "command_id", json!(MailboxCommandId::new())),
        (2, "event_id", json!(EventId::new())),
        (2, "command_id", json!(MailboxCommandId::new())),
        (6, "command_id", json!(MailboxCommandId::new())),
        (6, "tenant_id", json!(TenantId::new())),
        (6, "recipient_role", json!(AgentRoleId::new())),
        (6, "node_id", json!(NodeId::new())),
        (6, "lease_epoch", json!(6)),
        (6, "lease_epoch", json!(8)),
        (7, "report_event_id", json!(EventId::new())),
        (7, "correction_id", json!(EventId::new())),
    ] {
        let mut bad = results[index].clone();
        bad[field] = value;
        f.check(&requests[index], bad, false);
    }
    for (index, field, value) in [
        (4, "request_id", json!(RequestId::new())),
        (5, "command_id", json!(MailboxCommandId::new())),
        (4, "issuing_lease_epoch", json!(8)),
    ] {
        let mut bad = f.inspect();
        bad["snapshot"][field] = value;
        f.check(&requests[index], bad, false);
    }
    for replayed in [false, true] {
        f.check(
            &requests[2],
            f.receipt("closed_no_reply", 8, replayed),
            false,
        );
        f.check(
            &requests[2],
            f.receipt("closed_no_reply", 6, replayed),
            replayed,
        );
        f.check(
            &requests[2],
            f.receipt("outcome_unknown", 6, replayed),
            replayed,
        );
        f.check(&requests[3], f.receipt("answered", 7, replayed), false);
        f.check(
            &requests[3],
            f.receipt("closed_no_reply", 7, replayed),
            false,
        );
        f.check(
            &requests[3],
            f.receipt("outcome_unknown", 6, replayed),
            replayed,
        );
    }
    for (outcome, allowed) in [
        (
            json!({"status":"answer","body":"exact"}),
            [true, true, false],
        ),
        (
            json!({"status":"known_failure","reason":"execution_failed"}),
            [false, true, false],
        ),
        (
            json!({"status":"nonpublishable","reason":"too_large"}),
            [false, true, false],
        ),
        (
            json!({"status":"outcome_unknown","reason":"producer_unjoined"}),
            [false, false, true],
        ),
    ] {
        for (state, allowed) in ["answered", "closed_no_reply", "outcome_unknown"]
            .into_iter()
            .zip(allowed)
        {
            f.check(
                &f.report(false, outcome.clone()),
                f.receipt(state, 7, false),
                allowed,
            );
        }
    }
    // A saved Answer archived conservatively stays unknown on ordinary replay.
    let saved_answer = f.report(
        false,
        json!({"status":"answer","body":"saved exact\r\nanswer"}),
    );
    f.check(&saved_answer, f.receipt("outcome_unknown", 3, true), true);
    f.check(&saved_answer, f.receipt("outcome_unknown", 7, false), false);
    let empty = json!({"kind":"empty","request_id":f.key,"authorization_id":AuthorizationRecordId::new(),"decided_at":T0,"replayed":true});
    f.check(&requests[0], empty.clone(), true);
    let mut bad = empty;
    bad["request_id"] = json!(RequestId::new());
    f.check(&requests[0], bad, false);
    let historical = json!({"kind":"historical_empty","receipt":{"request_id":f.key,"issuing_lease_epoch":3,"channel_version":9,"authz_ref":AuthorizationRecordId::new(),"decided_at":T0}});
    f.check(&requests[4], historical.clone(), true);
    f.check(&requests[0], historical.clone(), false);
    let mut bad = historical.clone();
    bad["receipt"]["issuing_lease_epoch"] = json!(8);
    f.check(&requests[4], bad, false);
    let mut bad = historical;
    bad["receipt"]["request_id"] = json!(RequestId::new());
    f.check(&requests[4], bad, false);
    // Inspection may retain an older first report acceptance, never a future one.
    let mut terminal = f.inspect();
    let s = &mut terminal["snapshot"];
    s["state"] = json!({"state":"outcome_unknown"});
    s["closed_at"] = json!(T1);
    s["attempt_id"] = json!(reasonbraid_core::ProviderAttemptId::new());
    s["report_receipt"] = json!({"event_id":f.event,"accepted_lease_epoch":6,"channel_version":9,"accepted_at":T1,"reply_message_id":null});
    f.check(&requests[5], terminal.clone(), true);
    terminal["snapshot"]["report_receipt"]["accepted_lease_epoch"] = json!(8);
    f.check(&requests[5], terminal, false);

    let original = f.original();
    let read = |value: &Value| {
        MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(value).unwrap()).unwrap()
    };
    let data = read(&original);
    for (index, request) in requests.iter().enumerate() {
        assert_eq!(
            request.check_original_data(&data, f.tenant, f.role).is_ok(),
            index == 0
        );
    }
    assert!(requests[0]
        .check_original_data(&data, TenantId::new(), f.role)
        .is_err());
    assert!(requests[0]
        .check_original_data(&data, f.tenant, AgentRoleId::new())
        .is_err());
    let mut bad = original.clone();
    bad["result"]["request_id"] = json!(RequestId::new());
    assert!(requests[0]
        .check_original_data(&read(&bad), f.tenant, f.role)
        .is_err());
    for epoch in [6, 8] {
        let mut bad = original.clone();
        bad["result"]["command"]["lease_epoch"] = json!(epoch);
        assert!(requests[0]
            .check_original_data(&read(&bad), f.tenant, f.role)
            .is_err());
    }
    let mut bad = original.clone();
    bad["result"]["command"]["input"]["tenant_id"] = json!(TenantId::new());
    assert!(requests[0]
        .check_original_data(&read(&bad), f.tenant, f.role)
        .is_err());
    let mut bad = original;
    bad["result"]["command"]["input"]["recipient_role"] = json!(AgentRoleId::new());
    assert!(requests[0]
        .check_original_data(&read(&bad), f.tenant, f.role)
        .is_err());

    // Refusal/audit shape belongs to the actual operation's closed service map.
    for (code, allowed) in [
        ("not_found", vec![1, 2, 3, 7]),
        ("incomplete", vec![1, 2, 3, 7]),
        ("not_exposed", vec![1, 2, 3]),
        ("closed", vec![1, 2, 3, 6]),
        ("clock_before_history", vec![1, 2, 3]),
        ("publication_required", vec![2, 3]),
        ("invalid_disposition", vec![2, 3]),
        ("invalid_context", vec![2, 3]),
        ("invalid_publication", vec![2, 3]),
        ("conflict", vec![2, 3, 7]),
        ("not_unknown_answer", vec![7]),
        ("send_permission", vec![7]),
        ("window_closed", vec![6]),
        ("ineligible", vec![6]),
        ("publication", vec![7]),
    ] {
        let mut reason = json!({"code":code});
        if matches!(code, "ineligible" | "publication") {
            reason["reason"] = json!("reply_refused");
        }
        for (index, request) in requests.iter().enumerate() {
            let audit = if index == 7 {
                json!(AuthorizationRecordId::new())
            } else {
                Value::Null
            };
            let result = json!({"kind":"refused","reason":reason,"authorization_id":audit});
            f.check(request, result.clone(), allowed.contains(&index));
            let mut bad = result;
            bad["authorization_id"] = if index == 7 {
                Value::Null
            } else {
                json!(AuthorizationRecordId::new())
            };
            f.check(request, bad, false);
        }
    }
    for (index, request) in requests.iter().enumerate() {
        f.check(
            request,
            json!({"kind":"not_admitted","scanned":0}),
            index == 0,
        );
        f.check(
            request,
            json!({"kind":"not_found"}),
            matches!(index, 4 | 5 | 6),
        );
        f.check(
            request,
            json!({"kind":"incomplete"}),
            matches!(index, 4 | 5),
        );
        f.check(
            request,
            json!({"kind":"denied","authorization_id":AuthorizationRecordId::new()}),
            matches!(index, 0 | 4 | 5 | 6 | 7),
        );
    }
    let error = MailboxWireError::MismatchedResponse;
    assert!(!format!("{error:?} {error}").contains("private"));
    println!("Node correlation DATA witness:8 intent result/refusal families, exact echoed IDs/original scope/current StartChecked, original current epoch and first older historical/replayed acceptance; future/fresh-old epochs, uncertain known states, cross-operation/scope/ID/audit mutations refuse; no network/current authority/original owner qualification");
}
