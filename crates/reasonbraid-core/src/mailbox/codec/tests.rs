use serde_json::{json, Value};

use super::*;
use crate::{MailboxBody, MailboxMessageKind, MailboxOutcome};

fn maximum_command() -> MailboxCommandData {
    let issued_at = "+262142-12-31T23:59:59.999999996Z";
    let last = "+262142-12-31T23:59:59.999999999Z";
    let value = json!({
        "command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "input":{
            "tenant_id":"ten_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "message_id":"\u{1}".repeat(1024),
            "sender_role":"rol_ffffffff-ffff-7fff-8fff-fffffffffffe",
            "recipient_role":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "kind":"reply","body":"\u{1}".repeat(65536),"reply_to":"\u{3}".repeat(1024),
            "created_at":issued_at,"expires_at":last
        },
        "root":{
            "root_message_id":"\u{2}".repeat(1024),"input_depth":u32::MAX-1,
            "limits":{
                "per_attempt":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "per_root":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
                "max_reply_depth":u32::MAX,"max_concurrent":u32::MAX,
                "issued_at":issued_at,"expires_at":last
            }
        },
        "reservation":{
            "reservation_id":"mrv_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "held":{"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX},
            "issued_at":"+262142-12-31T23:59:59.999999997Z",
            "expires_at":"+262142-12-31T23:59:59.999999998Z"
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

// Contract values come from the review surface itself, so a correct producer
// witness cannot leave an independently miscopied published number unwatched.
fn book_json_allowance(label: &str) -> usize {
    let book = include_str!("../../../../../docs/book/src/messages.md");
    let published: Vec<usize> = book
        .lines()
        .filter_map(|line| {
            let columns: Vec<_> = line.split('|').map(str::trim).collect();
            if columns.get(1).copied() == Some(label) {
                assert_eq!(columns.len(), 4, "one value for {label}");
                Some(
                    columns[2]
                        .parse()
                        .expect("published byte allowance is an integer"),
                )
            } else {
                None
            }
        })
        .collect();
    assert_eq!(published.len(), 1, "one published row for {label}");
    published[0]
}

#[test]
fn maximum_valid_command_falsifies_fixed_budget_and_exact_byte_boundary() {
    let original = maximum_command();
    let mut encoded = serde_json::to_vec(&original).unwrap();
    // Independent serializer witness: all count/date/reference widths and every
    // variable byte escaped sixfold. Reply's five bytes are ten below the
    // independently budgeted longest kind, feature_request (15).
    assert_eq!(encoded.len() + 10, MAX_MAILBOX_COMMAND_JSON_BYTES);
    assert_eq!(
        MailboxCommandData::from_json_slice(&encoded).unwrap(),
        original
    );
    encoded.resize(MAX_MAILBOX_COMMAND_JSON_BYTES, b' ');
    assert_eq!(
        MailboxCommandData::from_json_slice(&encoded).unwrap(),
        original
    );
    encoded.push(b' ');
    assert_eq!(
        MailboxCommandData::from_json_slice(&encoded),
        Err(MailboxJsonError::TooLarge {
            bytes: MAX_MAILBOX_COMMAND_JSON_BYTES + 1,
            maximum: MAX_MAILBOX_COMMAND_JSON_BYTES
        })
    );
}

#[test]
fn maximum_valid_answer_hits_report_cap_and_other_shapes_fit() {
    let original = maximum_report();
    let mut encoded = serde_json::to_vec(&original).unwrap();
    // Measurement-only projection: an empty answer is not valid participant
    // data, but its serialized shape independently measures fixed metadata.
    let mut metadata = serde_json::to_value(&original).unwrap();
    metadata["outcome"]["body"] = json!("");
    let fixed = serde_json::to_vec(&metadata).unwrap().len();
    let other_allowance = book_json_allowance("Conservative non-answer envelope");
    println!(
        "report serializer witness: total={} fixed={} other_allowance={}",
        encoded.len(),
        fixed,
        REPORT_OTHER_JSON_BYTES
    );
    assert_eq!(
        encoded.len(),
        book_json_allowance("Complete report, `MAX_MAILBOX_REPORT_JSON_BYTES`")
    );
    assert_eq!(fixed, book_json_allowance("Fixed answer-report metadata"));
    assert_eq!(other_allowance, REPORT_OTHER_JSON_BYTES);
    assert_eq!(encoded.len(), MAX_MAILBOX_REPORT_JSON_BYTES);
    assert_eq!(MailboxReport::from_json_slice(&encoded).unwrap(), original);
    encoded.push(0xff);
    assert_eq!(
        MailboxReport::from_json_slice(&encoded),
        Err(MailboxJsonError::TooLarge {
            bytes: MAX_MAILBOX_REPORT_JSON_BYTES + 1,
            maximum: MAX_MAILBOX_REPORT_JSON_BYTES
        })
    );
    for outcome in [
        json!({"status":"known_failure","reason":"local_admission_refused"}),
        json!({"status":"nonpublishable","reason":"invalid_utf8"}),
        json!({"status":"outcome_unknown","reason":"completion_unavailable"}),
    ] {
        let mut value = serde_json::to_value(&original).unwrap();
        value["outcome"] = outcome;
        let decoded: MailboxReport = serde_json::from_value(value).unwrap();
        let encoded = serde_json::to_vec(&decoded).unwrap();
        assert!(encoded.len() <= other_allowance);
        assert_eq!(MailboxReport::from_json_slice(&encoded).unwrap(), decoded);
    }
}

#[test]
fn all_source_kinds_and_worst_escaped_or_multibyte_text_fit_without_truncation() {
    for kind in [
        MailboxMessageKind::Question,
        MailboxMessageKind::BugReport,
        MailboxMessageKind::FeatureRequest,
        MailboxMessageKind::Reply,
        MailboxMessageKind::Other,
    ] {
        let mut parts = maximum_command().into_parts();
        let mut input = parts.input.into_parts();
        input.kind = kind;
        parts.root.input_depth = 0;
        parts.root.root_message_id = input.message_id.clone();
        parts.input = input.try_into().unwrap();
        let command = MailboxCommandData::try_from(parts).unwrap();
        let bytes = serde_json::to_vec(&command).unwrap();
        assert!(bytes.len() <= MAX_MAILBOX_COMMAND_JSON_BYTES);
        if kind == MailboxMessageKind::FeatureRequest {
            assert_eq!(bytes.len() + 9, MAX_MAILBOX_COMMAND_JSON_BYTES);
        }
        assert_eq!(
            MailboxCommandData::from_json_slice(&bytes).unwrap(),
            command
        );
    }
    for body in [
        "a".repeat(65536),
        "🙂".repeat(16384),
        "é".repeat(32768),
        "\"".repeat(65536),
        "\\".repeat(65536),
        "\u{1f}".repeat(65536),
    ] {
        let mut parts = maximum_command().into_parts();
        let mut input = parts.input.into_parts();
        input.body = MailboxBody::new(body.clone()).unwrap();
        parts.input = input.try_into().unwrap();
        let command = MailboxCommandData::try_from(parts).unwrap();
        let bytes = serde_json::to_vec(&command).unwrap();
        assert!(bytes.len() <= MAX_MAILBOX_COMMAND_JSON_BYTES);
        let decoded = MailboxCommandData::from_json_slice(&bytes).unwrap();
        assert_eq!(decoded.as_parts().input.as_parts().body.as_str(), body);
    }
}

#[test]
fn byte_cap_precedes_parse_and_invalid_data_errors_never_echo_participant_values() {
    let oversized = vec![0xff; MAX_MAILBOX_COMMAND_JSON_BYTES + 1];
    assert!(matches!(
        MailboxCommandData::from_json_slice(&oversized),
        Err(MailboxJsonError::TooLarge { .. })
    ));
    let oversized = vec![0xff; MAX_MAILBOX_REPORT_JSON_BYTES + 1];
    assert!(matches!(
        MailboxReport::from_json_slice(&oversized),
        Err(MailboxJsonError::TooLarge { .. })
    ));
    for bytes in [
        b"".as_slice(),
        b"{".as_slice(),
        b"\xff".as_slice(),
        br#"{"private-invalid-field-marker":null}"#.as_slice(),
    ] {
        for error in [
            MailboxCommandData::from_json_slice(bytes).unwrap_err(),
            MailboxReport::from_json_slice(bytes).unwrap_err(),
        ] {
            assert!(matches!(error, MailboxJsonError::InvalidData { .. }));
            assert!(!format!("{error:?} {error}").contains("private-invalid-field-marker"));
            assert!(std::error::Error::source(&error).is_none());
        }
    }
    let report = maximum_report();
    for body in [
        Value::Null,
        json!(""),
        json!("x\0y"),
        json!("a".repeat(65537)),
    ] {
        let mut invalid = serde_json::to_value(&report).unwrap();
        invalid["outcome"]["body"] = body;
        assert!(matches!(
            MailboxReport::from_json_slice(&serde_json::to_vec(&invalid).unwrap()),
            Err(MailboxJsonError::InvalidData { .. })
        ));
    }
    let mut unknown = serde_json::to_value(report).unwrap();
    unknown["outcome"] = json!({"status":"outcome_unknown","reason":"recovery_ambiguous"});
    unknown["usage"] = json!({"calls":0});
    let decoded = MailboxReport::from_json_slice(&serde_json::to_vec(&unknown).unwrap()).unwrap();
    assert!(matches!(
        decoded.outcome,
        MailboxOutcome::OutcomeUnknown { .. }
    ));
    assert_eq!(decoded.reported_usage().calls, Some(0));
}
