use super::v6;
use serde_json::json;

#[test]
fn legacy_report_reads_compatibility_fields_without_publishing_them() {
    let report = serde_json::to_value(v6::work_report_schema()).unwrap();
    let variants = report["oneOf"].as_array().unwrap();
    assert_eq!(variants.len(), 2);
    let result = variants
        .iter()
        .find(|v| v["properties"]["kind"]["const"] == "work_result")
        .unwrap();
    assert!(result["properties"].get("work_kind").is_none());
    assert!(result["properties"].get("reservation_id").is_none());
    let usage = &report["$defs"]["WorkUsage"]["properties"];
    assert!(usage.get("cost").is_none());
    assert!(usage.get("confidence").is_none());
    assert!(usage.get("calls").is_none());
    let legacy = json!({"kind":"work_result","command_id":"command","content":"answer", "work_kind":"legacy", "reservation_id":"ignored", "usage":{"cost":1,"confidence":0.5}});
    assert!(serde_json::from_value::<reasonbraid_core::WorkReport>(legacy.clone()).is_ok());
    assert!(serde_json::from_value::<reasonbraid_core::WorkReportV7>(legacy).is_err());
    let failed = json!({"kind":"work_failed","command_id":"command","attempt_id":"attempt","reason":"known failure"});
    assert!(serde_json::from_value::<reasonbraid_core::WorkReport>(failed).is_err());
}

#[test]
#[ignore = "writes historical channel6 schemas; never stage their outputs"]
fn write_historical_channel_6_schemas() {
    for (name, schema) in v6::schemas() {
        crate::published::write_schema("node-channel/6", &format!("{name}.schema.json"), &schema);
    }
}
