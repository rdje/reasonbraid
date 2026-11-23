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
fn context_config_is_separate_closed_version2_with_unchanged_finite_bounds() {
    let mut value = configuration();
    let legacy = serde_json::to_vec(&value).unwrap();
    assert!(GuestContextTaskWorkerConfig::parse(&legacy).is_err());
    value["version"] = json!(2);
    let bytes = serde_json::to_vec(&value).unwrap();
    assert!(GuestTaskWorkerConfig::parse(&bytes).is_err());
    let config = GuestContextTaskWorkerConfig::parse(&bytes).unwrap();
    let copy = config.clone();
    assert_eq!(copy.limits().dimensions().calls, Some(2));
    assert_eq!(copy.lifetime(), Duration::from_secs(25));
    assert_eq!(copy.preparation().policy().fixture_port(), 4313);
    assert!(!format!("{copy:?}").contains("target/"));
    for (path, replacement) in [
        ("/version", json!(1)),
        ("/version", json!(3)),
        ("/version", json!(2.0)),
        ("/turn/limits/calls", json!(9)),
        ("/call/limits/calls", json!(2)),
        ("/call/limits/output_tokens", json!(4097)),
        ("/turn/lifetime_ms", json!(30001)),
        ("/guest/lifetime_ms", json!(25000)),
        ("/call/lifetime_ms", json!(18001)),
        ("/call/fixture_port", json!(4312)),
        ("/certificate", json!("../ca.pem")),
    ] {
        let mut wrong = value.clone();
        *wrong.pointer_mut(path).unwrap() = replacement;
        assert!(
            GuestContextTaskWorkerConfig::parse(&serde_json::to_vec(&wrong).unwrap()).is_err(),
            "{path}"
        );
    }
    for path in [
        "",
        "/turn",
        "/guest",
        "/call",
        "/turn/limits",
        "/call/limits",
    ] {
        let mut wrong = value.clone();
        wrong
            .pointer_mut(path)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("context".into(), json!({}));
        assert!(GuestContextTaskWorkerConfig::parse(&serde_json::to_vec(&wrong).unwrap()).is_err());
    }
    let encoded = String::from_utf8(bytes).unwrap();
    for wrong in [
        encoded
            .replacen("\"version\":2", "\"version\":2,\"version\":2", 1)
            .into_bytes(),
        encoded
            .replacen("\"calls\":1", "\"calls\":1,\"calls\":1", 1)
            .into_bytes(),
        vec![b' '; MAX_TASK_WORKER_CONFIG_BYTES + 1],
    ] {
        assert!(GuestContextTaskWorkerConfig::parse(&wrong).is_err());
    }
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

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod files {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};
    use std::path::Path;

    fn relative(path: &Path) -> String {
        path.strip_prefix(reasonbraid_core::repository_root().unwrap())
            .unwrap()
            .to_str()
            .unwrap()
            .into()
    }

    fn write(path: &Path) {
        fs::write(path, serde_json::to_vec(&configuration()).unwrap()).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
    }

    #[test]
    fn context_settings_hold_only_version2_data_and_detect_source_change() {
        let fixture = Fixture::create("task-config-tests", "context-data-only").unwrap();
        let path = fixture.join("context.json");
        let mut value = configuration();
        value["version"] = json!(2);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        let name = relative(&path);
        assert!(GuestTaskWorkerConfig::load_file(&name).is_err());
        assert!(GuestTaskWorkerConfig::hold_file(&name).is_err());
        let held = GuestContextTaskWorkerConfig::hold_file(&name).unwrap();
        held.check_source().unwrap();
        assert_eq!(held.config().lifetime(), Duration::from_secs(25));
        assert!(GuestContextTaskWorkerConfig::load_file(&name).is_ok());
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        assert!(!format!("{held:?}").contains(&name));
        value["turn"]["lifetime_ms"] = json!(26000);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(held.check_source().is_err());
        assert!(GuestContextTaskWorkerConfig::load_file(&name).is_ok());
        let alias = fixture.join("alias.json");
        symlink(&path, &alias).unwrap();
        assert!(GuestContextTaskWorkerConfig::hold_file(&relative(&alias)).is_err());
    }

    #[test]
    fn protected_config_file_loads_only_data_and_reuses_closed_parser() {
        let fixture = Fixture::create("task-config-tests", "data-only").unwrap();
        let path = fixture.join("config.json");
        let absent = relative(&fixture.join("unopened"));
        let mut value = configuration();
        value["guest"]["runtime_profile"] = json!(format!("{absent}/runtime.json"));
        value["guest"]["artifacts"] = json!(format!("{absent}/artifacts"));
        value["call"]["provider_profile"] = json!(format!("{absent}/provider.json"));
        value["certificate"] = json!(format!("{absent}/certificate.pem"));
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        let config = GuestTaskWorkerConfig::load_file(&relative(&path)).unwrap();
        assert_eq!(config.limits().dimensions().calls, Some(2));
        assert_eq!(config.lifetime(), Duration::from_secs(25));
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);

        value["call"]["unexpected"] = json!(true);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(GuestTaskWorkerConfig::load_file(&relative(&path)).is_err());
    }

    #[test]
    fn protected_config_file_refuses_noncanonical_links_and_nested_repositories() {
        let fixture = Fixture::create("task-config-tests", "names").unwrap();
        let file = fixture.join("config.json");
        write(&file);
        for path in [
            "",
            "/config.json",
            "../config.json",
            "target//config.json",
            "target/./config.json",
            "target/.git/config.json",
            "target/config name.json",
        ] {
            assert!(GuestTaskWorkerConfig::load_file(path).is_err(), "{path}");
        }
        symlink(&file, fixture.join("alias.json")).unwrap();
        assert!(GuestTaskWorkerConfig::load_file(&relative(&fixture.join("alias.json"))).is_err());
        let child = fixture.join("child");
        fs::create_dir(&child).unwrap();
        write(&child.join("config.json"));
        symlink(&child, fixture.join("alias")).unwrap();
        assert!(
            GuestTaskWorkerConfig::load_file(&relative(&fixture.join("alias/config.json")))
                .is_err()
        );
        // A marker is enough: never inspect or enter a nested Git repository.
        fs::write(child.join(".git"), b"test boundary marker").unwrap();
        assert!(GuestTaskWorkerConfig::load_file(&relative(&child.join("config.json"))).is_err());
        fs::hard_link(&file, fixture.join("hardlink.json")).unwrap();
        assert!(GuestTaskWorkerConfig::load_file(&relative(&file)).is_err());
    }

    #[test]
    fn protected_config_file_refuses_extent_special_files_and_writable_storage() {
        let fixture = Fixture::create("task-config-tests", "storage").unwrap();
        let path = fixture.join("config.json");
        for bytes in [
            vec![],
            vec![b' '; MAX_TASK_WORKER_CONFIG_BYTES + 1],
            b"{}".to_vec(),
        ] {
            fs::write(&path, bytes).unwrap();
            assert!(GuestTaskWorkerConfig::load_file(&relative(&path)).is_err());
        }
        let child = fixture.join("child");
        fs::create_dir(&child).unwrap();
        assert!(GuestTaskWorkerConfig::load_file(&relative(&child)).is_err());
        let fifo = fixture.join("fifo");
        assert!(std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        assert!(GuestTaskWorkerConfig::load_file(&relative(&fifo)).is_err());
        write(&path);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
        assert!(GuestTaskWorkerConfig::load_file(&relative(&path)).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        write(&child.join("config.json"));
        fs::set_permissions(&child, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(GuestTaskWorkerConfig::load_file(&relative(&child.join("config.json"))).is_err());
        fs::set_permissions(&child, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(GuestTaskWorkerConfig::load_file(&relative(&child.join("config.json"))).is_ok());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn protected_config_file_refuses_extended_acl() {
        let fixture = Fixture::create("task-config-tests", "acl").unwrap();
        let path = fixture.join("config.json");
        write(&path);
        // Native macOS chmod is the same read-only OS executable dependency as
        // the identity controls; GNU chmod on PATH has no Darwin ACL interface.
        assert!(std::process::Command::new("/bin/chmod")
            .args(["+a", "everyone allow read"])
            .arg(&path)
            .status()
            .unwrap()
            .success());
        let result = GuestTaskWorkerConfig::load_file(&relative(&path));
        assert!(std::process::Command::new("/bin/chmod")
            .arg("-N")
            .arg(&path)
            .status()
            .unwrap()
            .success());
        assert!(result.is_err());
    }
}
