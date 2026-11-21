use super::v8;
use serde_json::json;

#[test]
fn channel_8_preservation_matches_every_current_schema_byte() {
    let current: Vec<_> = super::super::published_schemas::messages()
        .into_iter()
        .chain(super::super::published_schemas::payloads())
        .collect();
    let preserved = v8::schemas();
    assert_eq!(preserved.len(), 16);
    assert_eq!(
        current.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        preserved.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );
    for ((name, current), (_, preserved)) in current.into_iter().zip(preserved) {
        assert_eq!(
            serde_json::to_string_pretty(&current).unwrap(),
            serde_json::to_string_pretty(&preserved).unwrap(),
            "{name}: preserve serialized schema ordering, descriptions and vocabulary"
        );
    }
}

#[test]
fn channel_8_preservation_keeps_strict_objects_and_independent_counts() {
    for (name, schema) in v8::messages() {
        assert_eq!(
            schema.as_object().unwrap().get("additionalProperties"),
            Some(&json!(false)),
            "{name}"
        );
    }
    let report = json!({"kind":"work_result","command_id":"command","content":"answer",
                       "usage":{"calls":0,"input_tokens":null,"output_tokens":3}});
    let parsed: reasonbraid_core::WorkReportV8 = serde_json::from_value(report.clone()).unwrap();
    let reasonbraid_core::WorkReportV8::WorkResult(result) = parsed else {
        panic!("the original answer report");
    };
    let usage = result.usage.unwrap().dimensions();
    assert_eq!(usage.calls, Some(0));
    assert_eq!(usage.input_tokens, None);
    assert_eq!(usage.output_tokens, Some(3));
    assert_eq!(usage.wall_clock_seconds, None);
    assert!(serde_json::from_value::<reasonbraid_core::WorkReportV7>(report.clone()).is_err());
    let mut changed = report.clone();
    changed["mailbox_command"] = json!("not a channel8 field");
    assert!(serde_json::from_value::<reasonbraid_core::WorkReportV8>(changed).is_err());
    let mut changed = report;
    changed["usage"]["mailbox_calls"] = json!(1);
    assert!(serde_json::from_value::<reasonbraid_core::WorkReportV8>(changed).is_err());
    assert!(
        serde_json::from_value::<reasonbraid_core::WorkReportV8>(json!({
            "kind":"mailbox_report","command_id":"command"
        }))
        .is_err()
    );
}

#[test]
#[ignore = "writes preserved channel8 schemas; never stage their outputs"]
fn channel_8_preservation_write_historical_channel_8_schemas() {
    for (name, schema) in v8::schemas() {
        crate::published::write_schema("node-channel/8", &format!("{name}.schema.json"), &schema);
    }
}
