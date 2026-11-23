use super::*;
use crate::{GuestContextTaskWorkerConfig, GuestTaskWorkerConfig};
use serde_json::{json, Value};

fn configuration(version: u8) -> Value {
    json!({
        "version":version,
        "turn":{"lifetime_ms":25000,"limits":{"calls":2,"input_tokens":4096,
            "output_tokens":4096,"wall_clock_seconds":30,"request_bytes":262144,"response_bytes":262144}},
        "guest":{"runtime_profile":"target/system-operator/runtime.json",
            "artifacts":"target/system-operator/artifacts","host_control_port":4312,"lifetime_ms":18000},
        "call":{"provider_profile":"target/system-operator/provider.json","lifetime_ms":5000,
            "limits":{"calls":1,"input_tokens":2048,"output_tokens":2048,"wall_clock_seconds":10,
                "request_bytes":131072,"response_bytes":131072}}
    })
}

fn accepts(value: &Value, version: u8) -> bool {
    let bytes = serde_json::to_vec(value).unwrap();
    match version {
        3 => GuestSystemTaskWorkerConfig::parse(&bytes).is_ok(),
        4 => GuestSystemContextTaskWorkerConfig::parse(&bytes).is_ok(),
        _ => unreachable!(),
    }
}

#[test]
fn system_settings_keep_exact_versions_and_original_data_bounds() {
    for version in [3, 4] {
        let bytes = serde_json::to_vec(&configuration(version)).unwrap();
        assert!(GuestTaskWorkerConfig::parse(&bytes).is_err());
        assert!(GuestContextTaskWorkerConfig::parse(&bytes).is_err());
        if version == 3 {
            assert!(GuestSystemContextTaskWorkerConfig::parse(&bytes).is_err());
            let config = GuestSystemTaskWorkerConfig::parse(&bytes).unwrap().clone();
            assert_eq!(config.limits().dimensions().calls, Some(2));
            assert_eq!(config.lifetime(), Duration::from_secs(25));
            assert_eq!(config.guest().host_control_port(), 4312);
            assert_eq!(config.call().maximum().dimensions().calls, Some(1));
            assert_eq!(config.call().lifetime_ms(), 5000);
            assert_eq!(
                config.call().provider_profile(),
                "target/system-operator/provider.json"
            );
            assert!(!format!("{config:?}").contains("target/"));
        } else {
            assert!(GuestSystemTaskWorkerConfig::parse(&bytes).is_err());
            let config = GuestSystemContextTaskWorkerConfig::parse(&bytes)
                .unwrap()
                .clone();
            assert_eq!(config.limits().request_bytes(), 262144);
            assert_eq!(config.lifetime(), Duration::from_secs(25));
            assert_eq!(config.guest().lifetime_ms(), 18000);
            assert_eq!(config.call().maximum().response_bytes(), 131072);
            assert_eq!(config.call().lifetime_ms(), 5000);
            assert!(!format!("{config:?}").contains("target/"));
        }
        for other in [
            json!(1),
            json!(2),
            json!(5),
            json!(3.0),
            json!(4.0),
            json!(true),
        ] {
            let mut value = configuration(version);
            value["version"] = other;
            assert!(!accepts(&value, version));
        }
    }
}

#[test]
fn system_settings_refuse_fixture_fields_selectors_duplicates_and_overlong_data() {
    for version in [3, 4] {
        let original = configuration(version);
        for (path, field, data) in [
            ("", "certificate", json!("target/system-operator/ca.pem")),
            ("", "context", json!({})),
            ("", "authz_ref", json!("decision-reference")),
            ("/turn", "permit", json!({"version":1})),
            (
                "/guest",
                "script",
                json!("scripts/harness_task_broker_worker.py"),
            ),
            ("/call", "fixture_port", json!(4313)),
            (
                "/call",
                "endpoint",
                json!("https://api.example.com/v1/responses"),
            ),
            ("/call", "model", json!("operator-model")),
            (
                "/call",
                "credential",
                json!({"path":"target/system-operator/secrets/key.json","version":"key-v1"}),
            ),
            ("/call/limits", "extra", json!(1)),
            ("/turn/limits", "extra", json!(1)),
        ] {
            let mut value = original.clone();
            value
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert(field.into(), data);
            assert!(!accepts(&value, version), "{path}/{field}");
        }
        let bytes = serde_json::to_string(&original).unwrap();
        for invalid in [
            bytes.replacen(
                &format!("\"version\":{version}"),
                &format!("\"version\":{version},\"version\":{version}"),
                1,
            ),
            bytes.replacen("\"calls\":1", "\"calls\":1,\"calls\":1", 1),
            bytes.replacen("\"calls\":1", "\"calls\":1.0", 1),
            bytes.replacen("\"calls\":1", "\"calls\":true", 1),
            bytes.replacen("\"calls\":1", "\"calls\":18446744073709551616", 1),
            format!("{bytes} true"),
            " ".repeat(MAX_TASK_WORKER_CONFIG_BYTES + 1),
        ] {
            assert!(GuestSystemTaskWorkerConfig::parse(invalid.as_bytes()).is_err());
            assert!(GuestSystemContextTaskWorkerConfig::parse(invalid.as_bytes()).is_err());
        }
    }
}

#[test]
fn system_settings_preserve_finite_contained_call_and_lifetime_contracts() {
    for version in [3, 4] {
        let original = configuration(version);
        for section in ["turn", "call"] {
            for field in [
                "calls",
                "input_tokens",
                "output_tokens",
                "wall_clock_seconds",
                "request_bytes",
                "response_bytes",
            ] {
                let mut value = original.clone();
                value[section]["limits"][field] = json!(0);
                assert!(!accepts(&value, version), "{section}/{field}");
                let bytes = serde_json::to_vec(&value).unwrap();
                let error = if version == 3 {
                    GuestSystemTaskWorkerConfig::parse(&bytes).unwrap_err()
                } else {
                    GuestSystemContextTaskWorkerConfig::parse(&bytes).unwrap_err()
                };
                assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
                assert_eq!(
                    error.to_string(),
                    "invalid bounded system task worker configuration"
                );
            }
        }
        for (path, replacement) in [
            ("/turn/limits/calls", json!(9)),
            ("/call/limits/calls", json!(2)),
            ("/turn/lifetime_ms", json!(0)),
            ("/turn/lifetime_ms", json!(30001)),
            ("/turn/limits/wall_clock_seconds", json!(24)),
            ("/guest/lifetime_ms", json!(0)),
            ("/guest/lifetime_ms", json!(25000)),
            ("/call/lifetime_ms", json!(0)),
            ("/call/lifetime_ms", json!(18001)),
            ("/call/lifetime_ms", json!(10001)),
            ("/call/limits/input_tokens", json!(4097)),
            ("/call/limits/output_tokens", json!(4097)),
            ("/call/limits/wall_clock_seconds", json!(31)),
            ("/call/limits/request_bytes", json!(262145)),
            ("/call/limits/response_bytes", json!(262145)),
            ("/guest/host_control_port", json!(0)),
            ("/guest/runtime_profile", json!("../runtime.json")),
            ("/guest/artifacts", json!("target//artifacts")),
            ("/call/provider_profile", json!("/outside/provider.json")),
        ] {
            let mut value = original.clone();
            *value.pointer_mut(path).unwrap() = replacement;
            assert!(!accepts(&value, version), "{path}");
        }
        let mut edge = original;
        edge["turn"]["lifetime_ms"] = json!(30000);
        edge["guest"]["lifetime_ms"] = json!(29999);
        edge["call"]["lifetime_ms"] = json!(29999);
        edge["call"]["limits"]["wall_clock_seconds"] = json!(30);
        assert!(accepts(&edge, version));
    }
}

#[test]
fn system_policy_refuses_noncanonical_profiles_and_oversized_call_lifetimes() {
    let config =
        GuestSystemTaskWorkerConfig::parse(&serde_json::to_vec(&configuration(3)).unwrap())
            .unwrap();
    let maximum = config.call().maximum();
    for profile in [
        "",
        "../provider.json",
        "target//provider.json",
        "target/.git/provider.json",
        "target/provider name.json",
    ] {
        assert!(HostGuestSystemCallPolicy::new(profile, maximum, 5000).is_err());
    }
    for lifetime in [0, 10001, 30001] {
        assert!(
            HostGuestSystemCallPolicy::new("target/absent-provider.json", maximum, lifetime)
                .is_err()
        );
    }
    assert!(!format!("{:?}", config.call()).contains("target/"));
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod files {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
        path::Path,
    };

    fn relative(path: &Path) -> String {
        path.strip_prefix(reasonbraid_core::repository_root().unwrap())
            .unwrap()
            .to_str()
            .unwrap()
            .into()
    }

    fn write(path: &Path, version: u8) {
        fs::write(path, serde_json::to_vec(&configuration(version)).unwrap()).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
    }

    #[test]
    fn held_system_task_settings_open_only_data_and_refuse_same_byte_replacement() {
        let fixture = Fixture::create("task-config-tests", "system-task-data").unwrap();
        let path = fixture.join("system.json");
        write(&path, 3);
        let name = relative(&path);
        let held = GuestSystemTaskWorkerConfig::hold_file(&name).unwrap();
        held.check_source().unwrap();
        assert_eq!(held.config().lifetime(), Duration::from_secs(25));
        assert!(GuestSystemTaskWorkerConfig::load_file(&name).is_ok());
        assert!(GuestTaskWorkerConfig::hold_file(&name).is_err());
        assert!(GuestSystemContextTaskWorkerConfig::hold_file(&name).is_err());
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        assert!(!format!("{held:?}").contains(&name));
        fs::rename(&path, fixture.join("original.json")).unwrap();
        write(&path, 3);
        assert!(held.check_source().is_err());
        assert!(GuestSystemTaskWorkerConfig::load_file(&name).is_ok());
    }

    #[test]
    fn held_system_context_settings_keep_source_checks_and_file_protection() {
        let fixture = Fixture::create("task-config-tests", "system-context-data").unwrap();
        let path = fixture.join("context.json");
        write(&path, 4);
        let name = relative(&path);
        let held = GuestSystemContextTaskWorkerConfig::hold_file(&name).unwrap();
        held.check_source().unwrap();
        assert_eq!(held.config().call().lifetime_ms(), 5000);
        assert!(GuestSystemContextTaskWorkerConfig::load_file(&name).is_ok());
        assert!(GuestContextTaskWorkerConfig::hold_file(&name).is_err());
        assert!(GuestSystemTaskWorkerConfig::hold_file(&name).is_err());
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        assert!(!format!("{held:?}").contains(&name));
        symlink(&path, fixture.join("alias.json")).unwrap();
        assert!(GuestSystemContextTaskWorkerConfig::hold_file(&relative(
            &fixture.join("alias.json")
        ))
        .is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
        assert!(held.check_source().is_err());
        assert!(GuestSystemContextTaskWorkerConfig::hold_file(&name).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        fs::write(&path, serde_json::to_vec(&configuration(3)).unwrap()).unwrap();
        assert!(held.check_source().is_err());
    }
}
