use super::*;
use serde_json::{json, Value};

const T0: &str = "2000-01-01T00:00:00Z";
const T1: &str = "2000-01-01T00:00:01Z";
const T2: &str = "2000-01-01T00:00:02Z";
const T3: &str = "2000-01-01T00:00:03Z";
const T4: &str = "2000-01-01T00:00:04Z";
fn frame(result: Value) -> Value {
    json!({"channel_version":9,"result":result})
}
fn read(value: &Value) -> MailboxWireMetadata {
    MailboxWireMetadata::from_json_slice(&serde_json::to_vec(value).unwrap()).unwrap()
}
fn refused(value: &Value) {
    assert!(MailboxWireMetadata::from_json_slice(&serde_json::to_vec(value).unwrap()).is_err());
}
fn resources(value: u64) -> Value {
    json!({"calls":value,"input_tokens":value,"output_tokens":value,"wall_clock_seconds":value})
}
fn snapshot() -> Value {
    json!({"command_id":MailboxCommandId::new(),"request_id":RequestId::new(),
        "input_message_id":"\u{1}".repeat(1024),"reservation_id":MailboxReservationId::new(),
        "issuing_lease_epoch":i64::MAX,"issued_at":T0,"expires_at":T1,
        "held":resources(u64::MAX),"state":{"state":"outcome_unknown"},"exposed_at":T0,
        "received_at":T2,"closed_at":T3,"attempt_id":ProviderAttemptId::new(),
        "reported_usage":resources(0),"charged_dimensions":null,"input_acknowledged_at":T4,
        "report_receipt":{"event_id":EventId::new(),"accepted_lease_epoch":i64::MAX,
            "channel_version":9,"accepted_at":T4,"reply_message_id":null},
        "correction_receipt":{"correction_id":EventId::new(),"reply_message_id":"\u{2}".repeat(1024),"recorded_at":T4}})
}

#[test]
fn metadata_data_reader_is_closed_bounded_and_conservative_about_history() {
    let key = RequestId::new();
    let command = MailboxCommandId::new();
    let event = EventId::new();
    let auth = AuthorizationRecordId::new();
    let role = AgentRoleId::new();
    let results = [
        json!({"kind":"claim_known","request_id":key,"command_id":command,"authorization_id":auth,"decided_at":T0}),
        json!({"kind":"empty","request_id":key,"authorization_id":auth,"decided_at":T0,"replayed":true}),
        json!({"kind":"not_admitted","scanned":64}),
        json!({"kind":"received","command_id":command,"exposed_at":T0,"received_at":T4,"replayed":false}),
        json!({"kind":"report_accepted","event_id":event,"command_id":command,"state":"outcome_unknown","accepted_lease_epoch":i64::MAX,"channel_version":9,"accepted_at":T4,"replayed":true}),
        json!({"kind":"inspection","snapshot":snapshot()}),
        json!({"kind":"historical_empty","receipt":{"request_id":key,"issuing_lease_epoch":i64::MAX,"channel_version":9,"authz_ref":auth,"decided_at":T0}}),
        json!({"kind":"start_checked","command_id":command,"tenant_id":TenantId::new(),"recipient_role":role,"node_id":role,"lease_epoch":i64::MAX,"checked_at":T0,"handle_authorization_id":auth,"send_authorization_id":AuthorizationRecordId::new()}),
        json!({"kind":"correction_published","correction_id":event,"report_event_id":EventId::new(),"reply_message_id":"reply-ref","recorded_at":T4,"replayed":false}),
        json!({"kind":"not_found"}),
        json!({"kind":"incomplete"}),
        json!({"kind":"denied","authorization_id":auth}),
        json!({"kind":"refused","reason":{"code":"ineligible","reason":"policy_changed"},"authorization_id":null}),
    ];
    for result in results {
        let value = frame(result);
        let data = read(&value);
        assert_eq!(serde_json::to_value(&data).unwrap(), value);
        let _ = data.clone().into_result();
        assert!(!format!("{data:?}").contains("body"));
        for field in [
            "body",
            "saved_answer",
            "token",
            "permission",
            "execution_owner",
            "extensions",
        ] {
            let mut bad = value.clone();
            bad[field] = json!("controlled-secret");
            refused(&bad);
            let mut bad = value.clone();
            bad["result"][field] = json!(null);
            refused(&bad);
        }
        let mut duplicate = serde_json::to_string(&value).unwrap();
        duplicate = duplicate.replacen("{", "{\"channel_version\":9,", 1);
        assert!(MailboxWireMetadata::from_json_slice(duplicate.as_bytes()).is_err());
    }
    for code in [
        "not_found",
        "incomplete",
        "not_exposed",
        "closed",
        "clock_before_history",
        "publication_required",
        "invalid_disposition",
        "invalid_context",
        "invalid_publication",
        "conflict",
        "not_unknown_answer",
        "send_permission",
        "window_closed",
        "ineligible",
        "publication",
    ] {
        let mut reason = json!({"code":code});
        if ["ineligible", "publication"].contains(&code) {
            reason["reason"] = json!("reply_refused");
        }
        let value = frame(json!({"kind":"refused","reason":reason,"authorization_id":auth}));
        read(&value);
        let mut bad = value.clone();
        bad["result"]["reason"]["untrusted"] = json!(true);
        refused(&bad);
        let mut bad = value;
        bad["result"]
            .as_object_mut()
            .unwrap()
            .remove("authorization_id");
        refused(&bad);
    }
    let checked = frame(
        json!({"kind":"start_checked","command_id":command,"tenant_id":TenantId::new(),"recipient_role":role,"node_id":NodeId::new(),"lease_epoch":1,"checked_at":T0,"handle_authorization_id":auth,"send_authorization_id":AuthorizationRecordId::new()}),
    );
    read(&checked);
    for (field, value) in [
        ("lease_epoch", json!(0)),
        ("node_id", json!("nod_controlled-private")),
        ("send_authorization_id", json!(auth)),
    ] {
        let mut bad = checked.clone();
        bad["result"][field] = value;
        refused(&bad);
    }
    for (field, value) in [
        ("accepted_lease_epoch", json!(0)),
        ("channel_version", json!(8)),
    ] {
        let mut result = json!({"kind":"report_accepted","event_id":event,"command_id":command,"state":"answered","accepted_lease_epoch":1,"channel_version":9,"accepted_at":T0,"replayed":false});
        result[field] = value;
        refused(&frame(result));
    }
    for (field, value) in [
        ("issuing_lease_epoch", json!(0)),
        ("channel_version", json!(8)),
    ] {
        let mut result = json!({"kind":"historical_empty","receipt":{"request_id":key,"issuing_lease_epoch":1,"channel_version":9,"authz_ref":auth,"decided_at":T0}});
        result["receipt"][field] = value;
        refused(&frame(result));
    }
    let valid = frame(json!({"kind":"inspection","snapshot":snapshot()}));
    let mut bytes = serde_json::to_vec(&valid).unwrap();
    assert!(bytes.len() <= MAX_MAILBOX_WIRE_METADATA_JSON_BYTES);
    assert_eq!(MAX_MAILBOX_WIRE_METADATA_JSON_BYTES, 22528);
    let book = include_str!("../../../../../docs/book/src/messages.md");
    let row = book
        .lines()
        .find(|line| line.starts_with("| Complete metadata response |"))
        .unwrap();
    assert_eq!(
        row.split('|')
            .nth(2)
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap(),
        MAX_MAILBOX_WIRE_METADATA_JSON_BYTES
    );
    bytes.resize(MAX_MAILBOX_WIRE_METADATA_JSON_BYTES, b' ');
    MailboxWireMetadata::from_json_slice(&bytes).unwrap();
    bytes.push(0xff);
    assert_eq!(
        MailboxWireMetadata::from_json_slice(&bytes).unwrap_err(),
        MailboxWireError::TooLarge {
            bytes: 22529,
            maximum: 22528
        }
    );
    for version in [0, 7, 8, 10] {
        let mut bad = valid.clone();
        bad["channel_version"] = json!(version);
        assert_eq!(
            MailboxWireMetadata::from_json_slice(&serde_json::to_vec(&bad).unwrap()).unwrap_err(),
            MailboxWireError::UnsupportedVersion
        );
    }
    // Required nullable slots, not missing values inferred from incomplete data.
    for field in [
        "received_at",
        "closed_at",
        "attempt_id",
        "reported_usage",
        "charged_dimensions",
        "input_acknowledged_at",
        "report_receipt",
        "correction_receipt",
    ] {
        let mut bad = valid.clone();
        bad["result"]["snapshot"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        refused(&bad);
    }
    let mutations = [
        ("issuing_lease_epoch", json!(0)),
        ("exposed_at", json!(T1)),
        ("exposed_at", json!("2000-01-01T00:00:00+24:00")),
        ("received_at", json!("1999-01-01T00:00:00Z")),
        ("closed_at", json!(T0)),
        ("closed_at", json!(null)),
        ("attempt_id", json!(null)),
        ("charged_dimensions", resources(0)),
        ("report_receipt", json!(null)),
        ("input_acknowledged_at", json!(null)),
        ("state", json!({"state":"reserved"})),
        ("state", json!({"state":"released_unexposed"})),
    ];
    for (field, value) in mutations {
        let mut bad = valid.clone();
        bad["result"]["snapshot"][field] = value;
        refused(&bad);
    }
    let mut bad = valid.clone();
    bad["result"]["snapshot"]["report_receipt"]["channel_version"] = json!(8);
    refused(&bad);
    let mut bad = valid.clone();
    bad["result"]["snapshot"]["report_receipt"]["accepted_at"] = json!(T0);
    refused(&bad);
    let mut bad = valid.clone();
    bad["result"]["snapshot"]["report_receipt"]["reply_message_id"] =
        json!("not-an-unknown-report-reply");
    refused(&bad);
    let mut bad = valid.clone();
    bad["result"]["snapshot"]["correction_receipt"]["recorded_at"] = json!(T0);
    refused(&bad);
    let mut bad = valid.clone();
    bad["result"]["snapshot"]["correction_receipt"]["body"] = json!("controlled-private");
    let error =
        MailboxWireMetadata::from_json_slice(&serde_json::to_vec(&bad).unwrap()).unwrap_err();
    assert!(!format!("{error} {error:?}").contains("private"));
    // Known counts preserve zeros, missing dimensions and actual over-hold data.
    let mut known = valid.clone();
    let s = &mut known["result"]["snapshot"];
    s["state"] = json!({"state":"closed_no_reply","reason":"known_failure"});
    s["held"] = resources(1);
    s["reported_usage"] =
        json!({"calls":7,"input_tokens":0,"output_tokens":null,"wall_clock_seconds":null});
    s["charged_dimensions"] =
        json!({"calls":7,"input_tokens":0,"output_tokens":1,"wall_clock_seconds":1});
    s["correction_receipt"] = json!(null);
    read(&known);
    let mut bad = known.clone();
    bad["result"]["snapshot"]["charged_dimensions"]["calls"] = json!(1);
    refused(&bad);
    let mut answered = known.clone();
    answered["result"]["snapshot"]["state"] = json!({"state":"answered"});
    answered["result"]["snapshot"]["report_receipt"]["reply_message_id"] = json!("answer-ref");
    read(&answered);
    answered["result"]["snapshot"]["input_acknowledged_at"] = json!(null);
    refused(&answered);
    let mut offered = valid.clone();
    let s = &mut offered["result"]["snapshot"];
    s["state"] = json!({"state":"offered"});
    for field in [
        "received_at",
        "closed_at",
        "attempt_id",
        "reported_usage",
        "charged_dimensions",
        "report_receipt",
        "correction_receipt",
    ] {
        s[field] = json!(null);
    }
    read(&offered); // A separate manual ACK is still DATA, not an execution close.
    let mut received = offered.clone();
    received["result"]["snapshot"]["state"] = json!({"state":"received"});
    received["result"]["snapshot"]["received_at"] = json!(T4);
    read(&received); // late receipt is legal DATA
    let mut bad = offered;
    bad["result"]["snapshot"]["attempt_id"] = json!(ProviderAttemptId::new());
    refused(&bad);
    for result in [
        json!({"kind":"not_admitted","scanned":65}),
        json!({"kind":"received","command_id":command,"exposed_at":T4,"received_at":T0,"replayed":false}),
        json!({"kind":"report_accepted","event_id":event,"command_id":command,"state":"made_up","accepted_lease_epoch":1,"channel_version":9,"accepted_at":T0,"replayed":false}),
        json!({"kind":"original","request_id":key,"command":{}}),
    ] {
        refused(&frame(result));
    }
    let raw = serde_json::to_string(&frame(json!({"kind":"not_found"}))).unwrap();
    let duplicate = raw.replace(
        "\"kind\":\"not_found\"",
        "\"kind\":\"not_found\",\"kind\":\"not_found\"",
    );
    assert!(MailboxWireMetadata::from_json_slice(duplicate.as_bytes()).is_err());
    println!("Node metadata DATA witness:13 closed kinds/15 closed refusals,22528 pre-serde/book/exact/excess; required nullable and nested strict fields, late/historical times/open/unknown/corrected/known states, zero/missing/over-hold dimensions retained; malformed states/children/epochs/versions/node/fields reject; no current authority/history lookup/owner/server interop qualification");
}
