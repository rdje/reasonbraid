use super::v7::*;
use schemars::schema_for;
use serde_json::json;

#[test]
fn preserved_enrollment_fields_and_defaults_match_the_authored_request() {
    let request: NodeEnrollRequest = serde_json::from_value(json!({
        "channel_version":7,"token_id":"token","node_id":"node","host_claim":"host","nonce":"nonce",
        "provider":"example","model":"model","harness":"harness","config":{"example":true},
        "extensions":{"example.trace":"trace"},
    }))
    .unwrap();
    assert_eq!(request.channel_version, Some(7));
    assert_eq!(
        (
            request.token_id.as_str(),
            request.node_id.as_str(),
            request.host_claim.as_str(),
            request.nonce.as_str()
        ),
        ("token", "node", "host", "nonce")
    );
    assert!(request.key_secret.is_none());
    assert_eq!(request.provider.as_deref(), Some("example"));
    assert_eq!(request.model.as_deref(), Some("model"));
    assert_eq!(request.harness.as_deref(), Some("harness"));
    assert_eq!(request.config, Some(json!({"example":true})));
    request.extensions.unwrap().validate().unwrap();
    let schema = serde_json::to_value(schema_for!(NodeEnrollRequest)).unwrap();
    assert!(schema["required"]
        .as_array()
        .unwrap()
        .contains(&json!("channel_version")));
    assert!(schema["properties"].get("key_secret").is_none());
}

#[test]
fn report_keeps_the_strict_three_variants_and_legacy_usage_dimensions() {
    let schema = serde_json::to_value(work_report_schema()).unwrap();
    let variants = schema["oneOf"].as_array().unwrap();
    assert_eq!(variants.len(), 3);
    let contracts: &[(&str, &[&str], &[&str])] = &[
        (
            "work_result",
            &[
                "kind",
                "command_id",
                "content",
                "usage",
                "attempt_id",
                "nul_positions",
            ],
            &["kind", "command_id", "content"],
        ),
        (
            "work_dead_lettered",
            &["kind", "command_id", "reason", "attempt_id"],
            &["kind", "command_id", "reason"],
        ),
        (
            "work_failed",
            &["kind", "command_id", "attempt_id", "reason", "usage"],
            &["kind", "command_id", "attempt_id", "reason"],
        ),
    ];
    for (kind, fields, required) in contracts {
        let variant = variants
            .iter()
            .find(|v| v["properties"]["kind"]["const"] == *kind)
            .unwrap();
        crate::published::assert_object_contract(variant, fields, required);
    }
    let usage = &schema["$defs"]["WorkUsageV7"];
    assert_eq!(usage["additionalProperties"], false);
    let fields: std::collections::BTreeSet<_> = usage["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        fields,
        ["input_tokens", "output_tokens", "wall_clock_seconds"]
            .into_iter()
            .collect()
    );
    for kind in ["work_result", "work_failed"] {
        let mut payload = json!({"kind":kind,"command_id":"command","attempt_id":"attempt","reason":"failure","usage":{"calls":1}});
        if kind == "work_result" {
            payload.as_object_mut().unwrap().remove("reason");
            payload["content"] = json!("answer");
        }
        assert!(serde_json::from_value::<reasonbraid_core::WorkReportV7>(payload).is_err());
    }
}

#[test]
#[ignore = "writes historical channel7 schemas; never stage their outputs"]
fn write_historical_channel_7_schemas() {
    for (name, schema) in schemas() {
        crate::published::write_schema("node-channel/7", &format!("{name}.schema.json"), &schema);
    }
}
