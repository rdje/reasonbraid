use super::*;
use serde_json::{json, Value};

fn frame(operation: Value) -> Value {
    json!({"channel_version":9,"node_id":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "fencing_token":"fnc_controlled_data_canary","lease_epoch":i64::MAX,"operation":operation})
}
fn maximum_report() -> Value {
    json!({"command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "attempt_id":"patt_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "outcome":{"status":"answer","body":"\u{1}".repeat(65536)},
        "usage":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX}})
}
fn decode(value: &Value) -> MailboxWireRequest {
    MailboxWireRequest::from_json_slice(&serde_json::to_vec(value).unwrap()).unwrap()
}
#[test]
fn closed_request_data_bounds_and_redacts_eight_intents() {
    let key = RequestId::new();
    let command = MailboxCommandId::new();
    let event = EventId::new();
    let operations = [
        json!({"kind":"claim","request_id":key}),
        json!({"kind":"receipt","command_id":command}),
        json!({"kind":"report","event_id":event,"report":maximum_report()}),
        json!({"kind":"report_uncertain","event_id":event,"report":maximum_report()}),
        json!({"kind":"inspect_claim","request_id":key}),
        json!({"kind":"inspect_command","command_id":command}),
        json!({"kind":"check_start","command_id":command}),
        json!({"kind":"publish_saved","report_event_id":event,"correction_id":EventId::new(),"reason":"Explicit operator intent"}),
    ];
    for operation in operations {
        let value = frame(operation);
        let request = decode(&value);
        assert_eq!(
            serde_json::from_slice::<Value>(&request.to_json_vec().unwrap()).unwrap(),
            value
        );
        let request = MailboxWireRequest::new(request.into_parts()).unwrap();
        assert_eq!(serde_json::to_value(&request).unwrap(), value);
        assert!(!format!("{request:?}").contains("canary"));
        for field in [
            "tenant_id",
            "recipient_role",
            "actor",
            "delegation",
            "root",
            "held",
            "profile",
            "extensions",
            "completion_confirmed",
        ] {
            let mut bad = value.clone();
            bad[field] = json!("participant-secret");
            assert!(
                MailboxWireRequest::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err()
            );
            let mut bad = value.clone();
            bad["operation"][field] = json!(null);
            assert!(
                MailboxWireRequest::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err()
            );
        }
    }
    let mut maximum =
        frame(json!({"kind":"report_uncertain","event_id":event,"report":maximum_report()}));
    maximum["fencing_token"] = json!("\u{1}".repeat(MAX_WIRE_TOKEN_BYTES));
    let mut bytes = decode(&maximum).to_json_vec().unwrap();
    assert_eq!(
        bytes.len() + 6 * MAX_WIRE_NODE_BYTES - 40,
        MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES
    );
    assert_eq!(MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES, 396019);
    let book = include_str!("../../../../docs/book/src/messages.md");
    let allowances: Vec<_> = book
        .lines()
        .filter(|line| line.starts_with("| Complete prepared request envelope |"))
        .collect();
    assert_eq!(allowances.len(), 1);
    assert_eq!(
        allowances[0]
            .split('|')
            .nth(2)
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap(),
        MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES
    );
    bytes.resize(MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES, b' ');
    MailboxWireRequest::from_json_slice(&bytes).unwrap();
    bytes.push(0xff);
    assert_eq!(
        MailboxWireRequest::from_json_slice(&bytes).unwrap_err(),
        MailboxWireError::TooLarge {
            bytes: MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES + 1,
            maximum: MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES
        }
    );
    for body in ["🦀".repeat(16384), format!("{}\r\n", "z".repeat(65534))] {
        let mut value = maximum.clone();
        value["operation"]["report"]["outcome"]["body"] = json!(body);
        assert_eq!(serde_json::to_value(decode(&value)).unwrap(), value);
    }
    let base = frame(json!({"kind":"claim","request_id":key}));
    for version in [0, 7, 8, 10, u32::MAX] {
        let mut bad = base.clone();
        bad["channel_version"] = json!(version);
        assert_eq!(
            MailboxWireRequest::from_json_slice(&serde_json::to_vec(&bad).unwrap()).unwrap_err(),
            MailboxWireError::UnsupportedVersion
        );
    }
    for (field, value) in [
        ("lease_epoch", json!(0)),
        ("lease_epoch", json!(-1)),
        ("node_id", json!("nod_bad-secret")),
        ("fencing_token", json!("")),
        ("fencing_token", json!("\0")),
        ("fencing_token", json!("🦀".repeat(65))),
    ] {
        let mut bad = base.clone();
        bad[field] = value;
        let parts: MailboxWireRequestParts = serde_json::from_value(bad.clone()).unwrap();
        assert_eq!(
            MailboxWireRequest::new(parts).unwrap_err(),
            MailboxWireError::InvalidContext
        );
        assert_eq!(
            MailboxWireRequest::from_json_slice(&serde_json::to_vec(&bad).unwrap()).unwrap_err(),
            MailboxWireError::InvalidContext
        );
    }
    let mut node = base.clone();
    node["node_id"] = json!(NodeId::new());
    decode(&node);
    for field in [
        "channel_version",
        "node_id",
        "fencing_token",
        "lease_epoch",
        "operation",
    ] {
        let mut bad = base.clone();
        bad.as_object_mut().unwrap().remove(field);
        assert!(MailboxWireRequest::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    let raw = serde_json::to_string(&base).unwrap();
    for raw in [
        raw.replacen("{", "{\"lease_epoch\":1,", 1),
        raw.replace(
            "\"kind\":\"claim\"",
            "\"kind\":\"claim\",\"kind\":\"claim\"",
        ),
    ] {
        assert!(MailboxWireRequest::from_json_slice(raw.as_bytes()).is_err());
    }
    let mut bad = base.clone();
    bad["participant-secret-field"] = json!("credential-secret-value");
    let error =
        MailboxWireRequest::from_json_slice(&serde_json::to_vec(&bad).unwrap()).unwrap_err();
    assert!(!format!("{error} {error:?}").contains("secret"));
    let mut bad = base.clone();
    bad["operation"]["request_id"] = json!(command);
    assert!(MailboxWireRequest::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());
    let mut bad = base;
    bad["operation"] = json!({"kind":"thread_work","command_id":command});
    assert!(MailboxWireRequest::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());
    println!("Node request DATA witness: all8 intents, independent serializer/book396019 bound, full64KiB sixfold/UTF8/CRLF and exact/excess before serde, required/unknown/duplicate/version/context/ID checks and redacted diagnostics; no server library/network/journal/owner/activation qualification");
}
