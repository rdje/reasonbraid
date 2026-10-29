use super::*;
use serde_json::{json, Value};

fn configuration() -> Value {
    json!({
        "version": 1,
        "turn": {
            "lifetime_ms": 25000,
            "limits": {"calls":2,"input_tokens":4096,"output_tokens":4096,
                "wall_clock_seconds":30,"request_bytes":262144,"response_bytes":262144}
        },
        "guest": {"runtime_profile":"target/task-operator/runtime.json",
            "artifacts":"target/task-operator/artifacts", "host_control_port":4312,
            "lifetime_ms":18000},
        "call": {"provider_profile":"target/task-operator/provider.json",
            "fixture_port":4313,"lifetime_ms":5000,
            "limits":{"calls":1,"input_tokens":2048,"output_tokens":2048,
                "wall_clock_seconds":10,"request_bytes":131072,"response_bytes":131072}},
        "certificate":"target/task-operator/certificate.pem"
    })
}

#[test]
fn config_retains_fixed_operator_data_without_opening_paths() {
    let config =
        GuestTaskWorkerConfig::parse(&serde_json::to_vec(&configuration()).unwrap()).unwrap();
    let copy = config.clone();
    assert_eq!(copy.limits().dimensions().calls, Some(2));
    assert_eq!(copy.limits().request_bytes(), 262144);
    assert_eq!(copy.lifetime(), Duration::from_secs(25));
    assert_eq!(copy.preparation().guest().host_control_port(), 4312);
    assert_eq!(copy.preparation().policy().fixture_port(), 4313);
    assert_eq!(copy.preparation().policy().lifetime_ms(), 5000);
    assert_eq!(
        copy.preparation().certificate(),
        "target/task-operator/certificate.pem"
    );
    assert!(!format!("{copy:?}").contains("target/"));
}

#[test]
fn config_refuses_unknown_duplicate_fields_and_scalar_coercion() {
    let original = configuration();
    let encoded = serde_json::to_string(&original).unwrap();
    let duplicate = encoded.replacen("\"version\":1", "\"version\":1,\"version\":1", 1);
    let nested_duplicate = encoded.replacen("\"calls\":1", "\"calls\":1,\"calls\":1", 1);
    for bytes in [
        b"".to_vec(),
        b"[]".to_vec(),
        duplicate.into_bytes(),
        nested_duplicate.into_bytes(),
        encoded
            .replace("\"version\":1", "\"version\":1.0")
            .into_bytes(),
        encoded.replace("\"calls\":1", "\"calls\":NaN").into_bytes(),
        encoded
            .replace("\"calls\":1", "\"calls\":18446744073709551616")
            .into_bytes(),
        [encoded.as_bytes(), b" true"].concat(),
        vec![b' '; MAX_TASK_WORKER_CONFIG_BYTES + 1],
    ] {
        assert!(GuestTaskWorkerConfig::parse(&bytes).is_err());
    }
    for path in [
        "",
        "/turn",
        "/guest",
        "/call",
        "/turn/limits",
        "/call/limits",
    ] {
        let mut value = original.clone();
        value
            .pointer_mut(path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("script".into(), json!("ignored"));
        assert!(
            GuestTaskWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).is_err(),
            "{path}"
        );
    }
    for replacement in [json!(null), json!(true), json!("1"), json!(-1), json!(1.0)] {
        let mut value = original.clone();
        value["call"]["limits"]["calls"] = replacement;
        assert!(GuestTaskWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).is_err());
    }
}

#[test]
fn config_refuses_incompatible_envelopes_lifetimes_and_paths() {
    for (path, replacement) in [
        ("/version", json!(2)),
        ("/turn/limits/calls", json!(9)),
        ("/turn/limits/output_tokens", json!(0)),
        ("/call/limits/calls", json!(2)),
        ("/call/limits/input_tokens", json!(4097)),
        ("/call/limits/request_bytes", json!(262145)),
        ("/call/limits/response_bytes", json!(262145)),
        ("/turn/limits/input_tokens", json!(u64::MAX)),
        ("/turn/lifetime_ms", json!(30001)),
        ("/turn/lifetime_ms", json!(18000)),
        ("/turn/limits/wall_clock_seconds", json!(24)),
        ("/guest/lifetime_ms", json!(0)),
        ("/call/lifetime_ms", json!(0)),
        ("/call/lifetime_ms", json!(18001)),
        ("/call/limits/wall_clock_seconds", json!(4)),
        ("/guest/host_control_port", json!(0)),
        ("/call/fixture_port", json!(4312)),
        ("/call/fixture_port", json!(65536)),
        ("/guest/runtime_profile", json!("/runtime.json")),
        (
            "/guest/artifacts",
            json!("target/task-operator/runtime.json"),
        ),
        ("/call/provider_profile", json!("target/../provider.json")),
        ("/certificate", json!("target/.git/certificate.pem")),
    ] {
        let mut value = configuration();
        *value.pointer_mut(path).unwrap() = replacement;
        assert!(
            GuestTaskWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).is_err(),
            "{path}: {value}"
        );
    }
}
