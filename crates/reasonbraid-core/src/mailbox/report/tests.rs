use serde_json::{json, Value};

use super::*;

fn report(outcome: Value) -> Value {
    json!({
        "command_id": "mbc_00000000-0000-7000-8000-000000000001",
        "attempt_id": "patt_00000000-0000-7000-8000-000000000002",
        "outcome": outcome,
        "usage": {"calls":3,"input_tokens":7,"output_tokens":0,"wall_clock_seconds":2}
    })
}

fn outcomes() -> Vec<Value> {
    vec![
        json!({"status":"answer","body":" é\n中🙂 \t"}),
        json!({"status":"known_failure","reason":"execution_failed"}),
        json!({"status":"nonpublishable","reason":"too_large"}),
        json!({"status":"outcome_unknown","reason":"producer_unjoined"}),
    ]
}

#[test]
fn original_report_variants_preserve_identity_text_and_independent_counts() {
    for outcome in outcomes() {
        let wire = report(outcome);
        let decoded: MailboxReport = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(decoded.command_id.to_string(), wire["command_id"]);
        assert_eq!(decoded.attempt_id.to_string(), wire["attempt_id"]);
        assert_eq!(serde_json::to_value(&decoded).unwrap(), wire);
        assert_eq!(
            decoded.reported_usage(),
            BudgetDimensions {
                calls: Some(3),
                input_tokens: Some(7),
                output_tokens: Some(0),
                wall_clock_seconds: Some(2),
            }
        );
    }
}

#[test]
fn report_usage_distinguishes_unknown_zero_and_over_hold_without_clamping() {
    for value in [None, Some(Value::Null), Some(json!({}))] {
        let mut wire = report(json!({"status":"outcome_unknown","reason":"recovery_ambiguous"}));
        wire.as_object_mut().unwrap().remove("usage");
        if let Some(value) = value {
            wire["usage"] = value;
        }
        let decoded: MailboxReport = serde_json::from_value(wire).unwrap();
        assert_eq!(decoded.reported_usage(), BudgetDimensions::default());
    }
    for field in [
        "calls",
        "input_tokens",
        "output_tokens",
        "wall_clock_seconds",
    ] {
        for value in [Value::Null, json!(0), json!(u64::MAX)] {
            let usage: MailboxUsage = serde_json::from_value(json!({field:value})).unwrap();
            let dimensions = serde_json::to_value(usage.dimensions()).unwrap();
            assert_eq!(dimensions[field], value);
            for other in [
                "calls",
                "input_tokens",
                "output_tokens",
                "wall_clock_seconds",
            ] {
                if other != field {
                    assert!(dimensions[other].is_null());
                }
            }
        }
        for invalid in [
            json!(-1),
            json!(1.5),
            json!(1.0),
            json!("3"),
            json!(true),
            json!([]),
            json!({"count":3}),
        ] {
            assert!(serde_json::from_value::<MailboxUsage>(json!({field:invalid})).is_err());
        }
    }
    let mut unknown = report(json!({"status":"outcome_unknown","reason":"dispatch_uncertain"}));
    unknown["usage"] = json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0});
    let decoded: MailboxReport = serde_json::from_value(unknown).unwrap();
    assert!(matches!(
        decoded.outcome,
        MailboxOutcome::OutcomeUnknown { .. }
    ));
    assert_eq!(decoded.reported_usage().calls, Some(0));
    // Data projection does not change an unknown outcome into a settled failure.
    // Applicable holds and sticky retry rules belong to the subsequent ledger.
}

#[test]
fn report_and_each_outcome_refuse_extra_authority_or_inconsistent_fields() {
    for outcome in outcomes() {
        let wire = report(outcome);
        for field in [
            "tenant_id",
            "message_id",
            "recipient_role",
            "root_id",
            "reservation_id",
            "cost",
            "handled",
            "allow_possible_duplicate",
            "provider",
        ] {
            let mut forged = wire.clone();
            forged[field] = json!("caller selected");
            assert!(serde_json::from_value::<MailboxReport>(forged).is_err());
        }
        let mut outcome_extra = wire.clone();
        outcome_extra["outcome"]["accounting_authority"] = json!(true);
        assert!(serde_json::from_value::<MailboxReport>(outcome_extra).is_err());
        let mut usage_extra = wire;
        usage_extra["usage"]["confidence"] = json!(1);
        assert!(serde_json::from_value::<MailboxReport>(usage_extra).is_err());
    }
    for malformed in [
        json!({"status":"answer","body":"valid","reason":"too_large"}),
        json!({"status":"known_failure","reason":"execution_failed","body":"forged reply"}),
        json!({"status":"nonpublishable","reason":"empty","body":"forged reply"}),
        json!({"status":"outcome_unknown","reason":"producer_unjoined","body":"forged reply"}),
        json!({"status":"answered","body":"forged reply"}),
        json!({"status":"known_failure","reason":"arbitrary diagnostic"}),
    ] {
        assert!(serde_json::from_value::<MailboxReport>(report(malformed)).is_err());
    }
    // Deserializing the original stream, before a JSON Value can discard duplicate keys.
    let duplicate = r#"{"command_id":"mbc_00000000-0000-7000-8000-000000000001","command_id":"mbc_00000000-0000-7000-8000-000000000003","attempt_id":"patt_00000000-0000-7000-8000-000000000002","outcome":{"status":"known_failure","reason":"execution_failed"}}"#;
    assert!(serde_json::from_str::<MailboxReport>(duplicate).is_err());
}

#[test]
fn answer_reuses_full_exact_body_bounds_and_nonpublishable_carries_no_body() {
    for body in ["a".repeat(65536), "🙂".repeat(16384)] {
        let decoded: MailboxReport =
            serde_json::from_value(report(json!({"status":"answer","body":body}))).unwrap();
        let MailboxOutcome::Answer { body: answer } = decoded.outcome else {
            panic!("answer")
        };
        assert_eq!(answer.as_str(), body);
    }
    for invalid in [
        String::new(),
        "x\0y".to_owned(),
        "a".repeat(65537),
        "🙂".repeat(16385),
    ] {
        assert!(serde_json::from_value::<MailboxReport>(report(
            json!({"status":"answer","body":invalid})
        ))
        .is_err());
    }
    for reason in ["empty", "too_large", "contains_nul", "invalid_utf8"] {
        let wire = report(json!({"status":"nonpublishable","reason":reason}));
        let decoded: MailboxReport = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), wire);
    }
    let private = "private-answer-sentinel";
    let decoded: MailboxReport =
        serde_json::from_value(report(json!({"status":"answer","body":private}))).unwrap();
    assert!(!format!("{decoded:?}").contains(private));
}

#[test]
fn command_and_attempt_families_and_legacy_reports_stay_separate() {
    let wire = report(json!({"status":"answer","body":"answer"}));
    for (field, wrong) in [
        ("command_id", "patt_00000000-0000-7000-8000-000000000001"),
        ("command_id", "mbc_not-a-uuid"),
        ("attempt_id", "mbc_00000000-0000-7000-8000-000000000002"),
        ("attempt_id", "patt_not-a-uuid"),
    ] {
        let mut forged = wire.clone();
        forged[field] = json!(wrong);
        assert!(serde_json::from_value::<MailboxReport>(forged).is_err());
    }
    for missing in ["command_id", "attempt_id", "outcome"] {
        let mut incomplete = wire.clone();
        incomplete.as_object_mut().unwrap().remove(missing);
        assert!(serde_json::from_value::<MailboxReport>(incomplete).is_err());
    }
    assert!(serde_json::from_value::<crate::WorkReportV8>(wire).is_err());
    let legacy = json!({"kind":"work_result","command_id":"original_thread_command","content":"answer","usage":{"calls":3}});
    let decoded: crate::WorkReportV8 = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), legacy);
    assert!(serde_json::from_value::<MailboxReport>(legacy).is_err());
    let generated = MailboxCommandId::new();
    assert!(generated.to_string().starts_with("mbc_"));
    assert_eq!(generated.as_uuid().get_version_num(), 7);
    assert_eq!(
        generated.to_string().parse::<MailboxCommandId>().unwrap(),
        generated
    );
}
