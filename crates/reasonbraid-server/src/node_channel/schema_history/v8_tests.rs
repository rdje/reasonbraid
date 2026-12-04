use super::v8;
use serde_json::json;

#[test]
fn channel_9_preserves_ordinary_channel_8_schemas_except_revision_descriptions() {
    let current: Vec<_> = super::super::published_schemas::ordinary_messages()
        .into_iter()
        .chain(super::super::published_schemas::payloads())
        .collect();
    let preserved = v8::schemas();
    assert_eq!(preserved.len(), 16);
    assert_eq!(
        current.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        preserved.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );
    for ((name, current), (_, mut preserved)) in current.into_iter().zip(preserved) {
        if name == "work-item" {
            // Both versions dispatch the challenge ID. The current schema
            // corrects two descriptions of that existing field meaning.
            let target =
                &mut preserved.get_mut("properties").unwrap()["target_event_id"]["description"];
            assert_eq!(
                *target,
                json!("For `revise`, the event id of the contribution to revise. Absent for\n`contribute`."),
            );
            *target = json!("For `revise`, the challenge event id; that challenge identifies the\ncontribution to revise. Absent for `contribute`.");
            let revise = preserved.get_mut("$defs").unwrap()["WorkKind"]["oneOf"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|kind| kind["const"] == "revise")
                .expect("preserved revision kind");
            assert_eq!(
                revise["description"],
                json!("Revise the role's contribution that a participant challenged, named by\n`target_event_id`: the result becomes the revision."),
            );
            revise["description"] = json!("Revise the role's challenged contribution. `target_event_id` names the\nchallenge, whose own target names that contribution; the result is a revision.");
        }
        assert_eq!(
            serde_json::to_string_pretty(&current).unwrap(),
            serde_json::to_string_pretty(&preserved).unwrap(),
            "{name}: preserve every serialized schema byte outside the two description corrections"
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

#[test]
fn channel_9_publishes_all_nineteen_schemas_with_only_three_mailbox_additions() {
    let current: Vec<_> = super::super::published_schemas::messages()
        .into_iter()
        .chain(super::super::published_schemas::payloads())
        .collect();
    assert_eq!(current.len(), 19);
    let previous = v8::schemas();
    let additions: Vec<_> = current
        .iter()
        .filter(|(name, _)| !previous.iter().any(|(old, _)| old == name))
        .collect();
    assert_eq!(
        additions.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        [
            "mailbox-request",
            "mailbox-original-response",
            "mailbox-metadata-response"
        ]
    );
    for (name, schema) in additions {
        let schema = serde_json::to_value(schema).unwrap();
        assert_eq!(
            schema["properties"]["channel_version"]["const"], 9,
            "{name}"
        );
        assert_eq!(schema["additionalProperties"], false, "{name}");
        assert!(
            schema["x-rb-max-json-bytes"].as_u64().unwrap() > 0,
            "{name}"
        );
    }
}
