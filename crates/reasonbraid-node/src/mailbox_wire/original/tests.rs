use super::*;
use crate::test_time::latest_ordinary_date;
use serde_json::json;
fn maximum_command() -> MailboxCommandData {
    let last = latest_ordinary_date();
    let message_issue = last
        .checked_sub_duration(std::time::Duration::from_nanos(3))
        .unwrap();
    let reservation_issue = last
        .checked_sub_duration(std::time::Duration::from_nanos(2))
        .unwrap();
    let reservation_expiry = last
        .checked_sub_duration(std::time::Duration::from_nanos(1))
        .unwrap();
    let value = json!({
        "command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "input":{
            "tenant_id":"ten_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "message_id":"\u{1}".repeat(1024),
            "sender_role":"rol_ffffffff-ffff-7fff-8fff-fffffffffffe",
            "recipient_role":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "kind":"reply","body":"\u{1}".repeat(65536),"reply_to":"\u{3}".repeat(1024),
            "created_at":message_issue,"expires_at":last
        },
        "root":{
            "root_message_id":"\u{2}".repeat(1024),"input_depth":u32::MAX-1,
            "limits":{
                "per_attempt":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "per_root":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "max_reply_depth":u32::MAX,"max_concurrent":u32::MAX,
                "issued_at":message_issue,"expires_at":last
            }
        },
        "reservation":{
            "reservation_id":"mrv_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "held":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
            "issued_at":reservation_issue,"expires_at":reservation_expiry
        },
        "policy_version":u64::MAX,
        "authorization_id":"authz_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "lease_epoch":i64::MAX
    });
    serde_json::from_value(value).unwrap()
}

#[test]
fn original_data_reader_preserves_full_core_shape_and_refuses_forged_frames() {
    let command = maximum_command();
    let request_id = RequestId::new();
    let value = json!({"channel_version":9,"result":{"kind":"original","request_id":request_id,"command":command}});
    let mut bytes = serde_json::to_vec(&value).unwrap();
    assert_eq!(bytes.len() + 10, MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES);
    assert_eq!(MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES, 413166);
    let data = MailboxWireOriginalData::from_json_slice(&bytes).unwrap();
    assert_eq!(data.request_id(), request_id);
    assert_eq!(data.command(), &command);
    assert_eq!(serde_json::to_value(&data).unwrap(), value);
    let (key, returned) = data.clone().into_parts();
    assert_eq!((key, returned), (request_id, command.clone()));
    assert!(!format!("{data:?}").contains("body"));
    let book = include_str!("../../../../../docs/book/src/messages.md");
    let row = book
        .lines()
        .find(|line| line.starts_with("| Complete original command response |"))
        .unwrap();
    assert_eq!(
        row.split('|')
            .nth(2)
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap(),
        MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES
    );
    bytes.resize(MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES, b' ');
    MailboxWireOriginalData::from_json_slice(&bytes).unwrap();
    bytes.push(0xff);
    assert_eq!(
        MailboxWireOriginalData::from_json_slice(&bytes).unwrap_err(),
        MailboxWireError::TooLarge {
            bytes: MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES + 1,
            maximum: MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES
        }
    );
    for version in [0, 7, 8, 10, u32::MAX] {
        let mut bad = value.clone();
        bad["channel_version"] = json!(version);
        assert_eq!(
            MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(&bad).unwrap())
                .unwrap_err(),
            MailboxWireError::UnsupportedVersion
        );
    }
    for field in ["tenant_id", "permission", "execution_owner", "extensions"] {
        let mut bad = value.clone();
        bad[field] = json!("participant-secret");
        assert!(
            MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err()
        );
        let mut bad = value.clone();
        bad["result"][field] = json!(null);
        assert!(
            MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err()
        );
    }
    for kind in ["claim_known", "replay", "inspection", "report_accepted"] {
        let mut bad = value.clone();
        bad["result"]["kind"] = json!(kind);
        assert!(
            MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err()
        );
    }
    for field in ["channel_version", "result"] {
        let mut bad = value.clone();
        bad.as_object_mut().unwrap().remove(field);
        assert!(
            MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err()
        );
    }
    let raw = serde_json::to_string(&value).unwrap();
    let duplicate = raw.replacen("{", "{\"channel_version\":9,", 1);
    assert!(MailboxWireOriginalData::from_json_slice(duplicate.as_bytes()).is_err());
    let duplicate = raw.replace(
        "\"kind\":\"original\"",
        "\"kind\":\"original\",\"kind\":\"original\"",
    );
    assert!(MailboxWireOriginalData::from_json_slice(duplicate.as_bytes()).is_err());
    let mut bad = value.clone();
    bad["result"]["request_id"] = json!(command.as_parts().command_id);
    assert!(MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(&bad).unwrap()).is_err());
    let mut past = value.clone();
    for parent in ["input", "reservation"] {
        let (issued, expires) = if parent == "input" {
            ("2000-01-01T00:00:00Z", "2000-01-01T00:00:03Z")
        } else {
            ("2000-01-01T00:00:01Z", "2000-01-01T00:00:02Z")
        };
        let field = if parent == "input" {
            "created_at"
        } else {
            "issued_at"
        };
        past["result"]["command"][parent][field] = json!(issued);
        past["result"]["command"][parent]["expires_at"] = json!(expires);
    }
    past["result"]["command"]["root"]["limits"]["issued_at"] = json!("2000-01-01T00:00:00Z");
    past["result"]["command"]["root"]["limits"]["expires_at"] = json!("2000-01-01T00:00:03Z");
    assert_eq!(
        serde_json::to_value(
            MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(&past).unwrap()).unwrap()
        )
        .unwrap(),
        past
    );
    let mut bad = value;
    bad["result"]["command"]["input"]["body"] = json!("\0controlled-private-body");
    let error =
        MailboxWireOriginalData::from_json_slice(&serde_json::to_vec(&bad).unwrap()).unwrap_err();
    assert!(!format!("{error} {error:?}").contains("private-body"));
    println!("Node original DATA witness: full64KiB sixfold body/three1024-byte references/u64/u32/i64 maxima and future nanosecond window preserved, independent413166 serializer/book bound and exact/excess gate; wrong kind/version/ID/unknown/missing/duplicate/NUL refuse; no actual receive/current rights/host custody/server interop or activation proof");
}
