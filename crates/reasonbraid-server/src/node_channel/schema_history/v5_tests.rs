use super::v5;
use schemars::schema_for;
use serde_json::json;

#[test]
fn enrollment_keeps_the_required_legacy_secret_and_refuses_later_fields() {
    let input = json!({"token_id":"token","node_id":"node","host_claim":"host","nonce":"nonce","key_secret":"secret"});
    let request: v5::NodeEnrollRequest = serde_json::from_value(input.clone()).unwrap();
    let serialized = serde_json::to_value(request).unwrap();
    assert_eq!(serialized["key_secret"], "secret");
    for field in ["provider", "model", "harness", "config"] {
        assert_eq!(serialized[field], serde_json::Value::Null);
    }
    let schema = serde_json::to_value(schema_for!(v5::NodeEnrollRequest)).unwrap();
    crate::published::assert_object_contract(
        &schema,
        &[
            "token_id",
            "node_id",
            "host_claim",
            "nonce",
            "key_secret",
            "provider",
            "model",
            "harness",
            "config",
        ],
        &["token_id", "node_id", "host_claim", "nonce", "key_secret"],
    );
    let mut missing_secret = input.clone();
    missing_secret.as_object_mut().unwrap().remove("key_secret");
    let error = serde_json::from_value::<v5::NodeEnrollRequest>(missing_secret).unwrap_err();
    assert!(error.to_string().contains("missing field `key_secret`"));
    for (field, value) in [("channel_version", json!(5)), ("extensions", json!({}))] {
        let mut planted = input.clone();
        planted[field] = value;
        let error = serde_json::from_value::<v5::NodeEnrollRequest>(planted).unwrap_err();
        assert!(error
            .to_string()
            .contains(&format!("unknown field `{field}`")));
    }
}

#[test]
#[ignore = "writes historical channel5 schemas; never stage their outputs"]
fn write_historical_channel_5_schemas() {
    for (name, schema) in v5::messages() {
        crate::published::write_schema("node-channel/5", &format!("{name}.schema.json"), &schema);
    }
}
