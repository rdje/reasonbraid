use super::*;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

fn maximum_command() -> MailboxCommandData {
    let last = DateTime::<Utc>::MAX_UTC;
    let value = json!({
        "command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "input":{
            "tenant_id":"ten_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "message_id":"\u{1}".repeat(1024),
            "sender_role":"rol_ffffffff-ffff-7fff-8fff-fffffffffffe",
            "recipient_role":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "kind":"reply","body":"\u{1}".repeat(65536),"reply_to":"\u{3}".repeat(1024),
            "created_at":last-chrono::TimeDelta::nanoseconds(3),"expires_at":last
        },
        "root":{
            "root_message_id":"\u{2}".repeat(1024),"input_depth":u32::MAX-1,
            "limits":{
                "per_attempt":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "per_root":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "max_reply_depth":u32::MAX,"max_concurrent":u32::MAX,
                "issued_at":last-chrono::TimeDelta::nanoseconds(3),"expires_at":last
            }
        },
        "reservation":{
            "reservation_id":"mrv_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "held":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
            "issued_at":last-chrono::TimeDelta::nanoseconds(2),"expires_at":last-chrono::TimeDelta::nanoseconds(1)
        },
        "policy_version":u64::MAX,
        "authorization_id":"authz_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "lease_epoch":i64::MAX
    });
    serde_json::from_value(value).unwrap()
}

fn maximum_report() -> MailboxReport {
    serde_json::from_value(json!({
        "command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "attempt_id":"patt_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "outcome":{"status":"answer","body":"\u{1}".repeat(65536)},
        "usage":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX}
    })).unwrap()
}

fn envelope(operation: Value) -> Value {
    json!({"channel_version":9,"node_id":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "fencing_token":"fnc_public_codec_fixture","lease_epoch":i64::MAX,"operation":operation})
}
fn error(bytes: &[u8]) -> Error {
    match Request::from_json_slice(bytes) {
        Err(error) => error,
        Ok(_) => panic!("invalid request accepted"),
    }
}
fn book_allowance(label: &str) -> usize {
    let book = include_str!("../../../../../../docs/book/src/messages.md");
    let rows: Vec<usize> = book
        .lines()
        .filter_map(|line| {
            let columns: Vec<_> = line.split('|').map(str::trim).collect();
            (columns.get(1).copied() == Some(label)).then(|| columns[2].parse().unwrap())
        })
        .collect();
    assert_eq!(rows.len(), 1);
    rows[0]
}

#[test]
fn closed_envelopes_bound_full_text_and_reject_unknown_or_credential_disclosing_data() {
    assert_eq!(
        book_allowance("Complete prepared request envelope"),
        MAX_REQUEST_JSON_BYTES
    );
    assert_eq!(
        book_allowance("Complete original command response"),
        MAX_ORIGINAL_JSON_BYTES
    );
    let key = RequestId::new();
    let command = reasonbraid_core::MailboxCommandId::new();
    let event = EventId::new();
    let operations = [
        json!({"kind":"claim","request_id":key}),
        json!({"kind":"receipt","command_id":command}),
        json!({"kind":"report","event_id":event,"report":maximum_report()}),
        json!({"kind":"report_uncertain","event_id":event,"report":maximum_report()}),
        json!({"kind":"inspect_claim","request_id":key}),
        json!({"kind":"inspect_command","command_id":command}),
        json!({"kind":"check_start","command_id":command}),
        json!({"kind":"publish_saved","report_event_id":event,"correction_id":EventId::new(),"reason":"Explicit saved answer review"}),
    ];
    for operation in operations {
        let value = envelope(operation);
        let bytes = serde_json::to_vec(&value).unwrap();
        let decoded = Request::from_json_slice(&bytes).unwrap();
        assert_eq!(serde_json::to_value(&decoded).unwrap(), value);
        for field in [
            "tenant_id",
            "recipient_role",
            "root",
            "held",
            "actor",
            "delegation",
            "profile",
            "extensions",
        ] {
            let mut bad = value.clone();
            bad[field] = json!(null);
            assert!(Request::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());
            let mut bad = value.clone();
            bad["operation"][field] = json!(null);
            assert!(Request::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());
        }
    }
    let mut maximum =
        envelope(json!({"kind":"report_uncertain","event_id":event,"report":maximum_report()}));
    maximum["fencing_token"] = json!("\u{1}".repeat(MAX_TOKEN_BYTES));
    // Independent serializer witness: every token/body byte escapes sixfold;
    // actual valid node ID is40 literal bytes versus conservative6*128 budget.
    let mut bytes = serde_json::to_vec(&maximum).unwrap();
    assert_eq!(
        bytes.len() + 6 * MAX_NODE_BYTES - 40,
        MAX_REQUEST_JSON_BYTES
    );
    Request::from_json_slice(&bytes).unwrap();
    bytes.resize(MAX_REQUEST_JSON_BYTES, b' ');
    Request::from_json_slice(&bytes).unwrap();
    bytes.push(0xff);
    assert_eq!(
        error(&bytes),
        Error::TooLarge {
            bytes: MAX_REQUEST_JSON_BYTES + 1,
            maximum: MAX_REQUEST_JSON_BYTES
        }
    );
    for body in ["🦀".repeat(16384), format!("{}\r\n", "z".repeat(65534))] {
        let mut value = maximum.clone();
        value["operation"]["report"]["outcome"]["body"] = json!(body);
        let decoded = Request::from_json_slice(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(decoded.as_parts()).unwrap(), value);
    }
    let base = envelope(json!({"kind":"claim","request_id":key}));
    for version in [0, 7, 8, 10, u32::MAX] {
        let mut bad = base.clone();
        bad["channel_version"] = json!(version);
        assert_eq!(
            error(&serde_json::to_vec(&bad).unwrap()),
            Error::UnsupportedVersion
        );
    }
    for (field, value) in [
        ("lease_epoch", json!(0)),
        ("lease_epoch", json!(-1)),
        ("node_id", json!("rol_participant-secret")),
        ("fencing_token", json!("")),
        ("fencing_token", json!("\0")),
        ("fencing_token", json!("t".repeat(MAX_TOKEN_BYTES + 1))),
        ("fencing_token", json!("🦀".repeat(MAX_TOKEN_BYTES / 4 + 1))),
    ] {
        let mut bad = base.clone();
        bad[field] = value;
        assert_eq!(
            error(&serde_json::to_vec(&bad).unwrap()),
            Error::InvalidContext
        );
    }
    for field in [
        "channel_version",
        "node_id",
        "fencing_token",
        "lease_epoch",
        "operation",
    ] {
        let mut bad = base.clone();
        bad.as_object_mut().unwrap().remove(field);
        assert!(Request::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    let raw = serde_json::to_string(&base).unwrap();
    let duplicate = raw.replacen("{", "{\"channel_version\":9,", 1);
    assert!(matches!(
        error(duplicate.as_bytes()),
        Error::InvalidData { .. }
    ));
    let duplicate = raw.replace(
        "\"kind\":\"claim\"",
        "\"kind\":\"claim\",\"kind\":\"claim\"",
    );
    assert!(matches!(
        error(duplicate.as_bytes()),
        Error::InvalidData { .. }
    ));
    let mut bad = base.clone();
    bad["participant-secret-field"] = json!("fnc_secret-value");
    let refusal = error(&serde_json::to_vec(&bad).unwrap());
    for message in [format!("{refusal}"), format!("{refusal:?}")] {
        assert!(!message.contains("participant-secret") && !message.contains("fnc_secret"));
    }
    let mut bad = maximum.clone();
    bad["operation"]["report"]["outcome"]["body"] = json!("\0participant-secret-body");
    assert!(matches!(
        error(&serde_json::to_vec(&bad).unwrap()),
        Error::InvalidData { .. }
    ));
    let mut bad = base.clone();
    bad["operation"]["request_id"] = json!(command);
    assert!(Request::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());
    let mut bad = base.clone();
    bad["operation"] = json!({"kind":"thread_work","request_id":key});
    assert!(Request::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());

    let original = maximum_command();
    let mut bytes = encode_original(key, original.clone()).unwrap();
    assert_eq!(bytes.len() + 10, MAX_ORIGINAL_JSON_BYTES);
    let decoded = Original::from_json_slice(&bytes).unwrap();
    let OriginalResult::Original {
        request_id,
        command,
    } = decoded.result;
    assert_eq!(request_id, key);
    assert_eq!(command, original);
    bytes.resize(MAX_ORIGINAL_JSON_BYTES, b' ');
    Original::from_json_slice(&bytes).unwrap();
    bytes.push(0xff);
    assert!(matches!(
        Original::from_json_slice(&bytes),
        Err(Error::TooLarge { .. })
    ));
    let mut wrong =
        serde_json::from_slice::<Value>(&encode_original(key, original).unwrap()).unwrap();
    wrong["result"]["kind"] = json!("replay");
    assert!(Original::from_json_slice(&serde_json::to_vec(&wrong).unwrap()).is_err());
    wrong["result"]["kind"] = json!("original");
    wrong["extensions"] = json!(null);
    assert!(Original::from_json_slice(&serde_json::to_vec(&wrong).unwrap()).is_err());
    let request = Request::from_json_slice(&serde_json::to_vec(&base).unwrap()).unwrap();
    assert!(
        matches!(request.into_parts().operation,Operation::Claim { request_id } if request_id==key)
    );
    println!("prepared envelope witness: all8 closed intents; request{} and original{} byte allowances independently match serializer/book; full64KiB sixfold escaped/UTF8/CRLF preserved, exact padded boundaries/excess and duplicates/unknown/old versions refuse with sanitized errors; DATA only, no HTTP/authentication/host/provider or public channel9 activation",MAX_REQUEST_JSON_BYTES,MAX_ORIGINAL_JSON_BYTES);
}
