use super::*;
use serde_json::{json, Value};

fn configuration() -> Value {
    json!({"version":1,"policy":"target/mailbox-operator/policy.json",
        "startup_profile":"target/mailbox-operator/mailbox-profile.json","max_calls":2,
        "call_maximum":{"calls":1,"input_tokens":4096,"output_tokens":4096,
            "wall_clock_seconds":10,"request_bytes":2097152,"response_bytes":2097152}})
}

#[test]
fn bounded_settings_preserve_explicit_operator_limits_without_execution() {
    let mut bytes = serde_json::to_vec(&configuration()).unwrap();
    let config = MailboxWorkerConfig::parse(&bytes).unwrap().clone();
    assert_eq!(config.policy(), "target/mailbox-operator/policy.json");
    assert_eq!(
        config.startup_profile(),
        "target/mailbox-operator/mailbox-profile.json"
    );
    assert_eq!(config.max_calls(), 2);
    assert_eq!(config.call_maximum().dimensions().calls, Some(1));
    assert_eq!(config.call_maximum().request_bytes(), 2097152);
    assert_eq!(config.call_maximum().response_bytes(), 2097152);
    assert!(!format!("{config:?}").contains("target/"));
    bytes.resize(MAX_MAILBOX_WORKER_CONFIG_BYTES, b' ');
    assert!(MailboxWorkerConfig::parse(&bytes).is_ok());
    bytes.push(b' ');
    assert!(MailboxWorkerConfig::parse(&bytes).is_err());
    for capacity in [1, 8] {
        let mut value = configuration();
        value["max_calls"] = json!(capacity);
        for key in [
            "input_tokens",
            "output_tokens",
            "request_bytes",
            "response_bytes",
        ] {
            value["call_maximum"][key] = json!(0);
        }
        let config = MailboxWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(config.max_calls(), capacity);
        assert_eq!(config.call_maximum().dimensions().input_tokens, Some(0));
        assert_eq!(config.call_maximum().dimensions().output_tokens, Some(0));
        assert_eq!(config.call_maximum().request_bytes(), 0);
        assert_eq!(config.call_maximum().response_bytes(), 0);
    }
}

#[test]
fn worker_versions_select_original_trust_family_and_require_named_settings() {
    for version in [1, 2] {
        let mut value = configuration();
        value["version"] = json!(version);
        let config = MailboxWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(config.version(), version);
        assert_eq!(config.system_trust(), version == 2);
        assert_eq!(config.max_calls(), 2);

        let positional = json!([
            version,
            value["policy"],
            value["startup_profile"],
            value["max_calls"],
            value["call_maximum"],
        ]);
        assert!(MailboxWorkerConfig::parse(&serde_json::to_vec(&positional).unwrap()).is_err());
        value["call_maximum"] = json!([1, 4096, 4096, 10, 2097152, 2097152]);
        assert!(MailboxWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).is_err());
    }
}

#[test]
fn closed_settings_refuse_ambiguous_fields_types_names_and_impossible_maxima() {
    let original = configuration();
    let encoded = serde_json::to_string(&original).unwrap();
    for bytes in [
        vec![],
        b"[]".to_vec(),
        b"null".to_vec(),
        b"{}".to_vec(),
        encoded
            .replacen("\"version\":1", "\"version\":1,\"\\u0076ersion\":1", 1)
            .into_bytes(),
        encoded
            .replacen("\"calls\":1", "\"calls\":1,\"calls\":1", 1)
            .into_bytes(),
        encoded
            .replacen("\"calls\":1", "\"calls\":18446744073709551616", 1)
            .into_bytes(),
        [encoded.as_bytes(), b" true"].concat(),
    ] {
        assert!(MailboxWorkerConfig::parse(&bytes).is_err());
    }
    for pointer in ["", "/call_maximum"] {
        let object = original.pointer(pointer).unwrap().as_object().unwrap();
        for key in object.keys() {
            let mut value = original.clone();
            value
                .pointer_mut(pointer)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key);
            assert!(MailboxWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).is_err());
        }
        let mut value = original.clone();
        value
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("untrusted-canary".into(), json!(true));
        let error = MailboxWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(
            error.to_string(),
            "invalid bounded mailbox worker configuration"
        );
    }
    for (pointer, replacement) in [
        ("/version", json!(0)),
        ("/version", json!(3)),
        ("/version", json!(1.0)),
        ("/max_calls", json!(0)),
        ("/max_calls", json!(9)),
        ("/max_calls", json!(256)),
        ("/max_calls", json!(true)),
        ("/call_maximum/calls", json!(0)),
        ("/call_maximum/calls", json!(2)),
        ("/call_maximum/input_tokens", json!(null)),
        ("/call_maximum/input_tokens", json!(-1)),
        ("/call_maximum/output_tokens", json!("1")),
        ("/call_maximum/output_tokens", json!(1.0)),
        ("/call_maximum/wall_clock_seconds", json!(0)),
        ("/call_maximum/input_tokens", json!(u64::MAX)),
        (
            "/call_maximum/request_bytes",
            json!(crate::MAX_MAILBOX_SOURCE_REQUEST_BYTES + 1),
        ),
        ("/call_maximum/response_bytes", json!(2097153)),
        ("/policy", json!("/policy.json")),
        ("/policy", json!("target/../policy.json")),
        ("/startup_profile", json!("target/.git/profile.json")),
        ("/startup_profile", original["policy"].clone()),
    ] {
        let mut value = original.clone();
        *value.pointer_mut(pointer).unwrap() = replacement;
        assert!(
            MailboxWorkerConfig::parse(&serde_json::to_vec(&value).unwrap()).is_err(),
            "{pointer}: {value}"
        );
    }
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
    fn write(path: &Path, bytes: &[u8]) {
        fs::write(path, bytes).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }

    #[test]
    fn held_configuration_detects_source_loss_without_opening_referenced_paths() {
        let fixture = Fixture::create("mailbox-worker-config", "held-source").unwrap();
        let path = fixture.join("worker.json");
        let mut value = configuration();
        let unopened = fixture.join("unopened");
        value["policy"] = json!(relative(&unopened.join("policy.json")));
        value["startup_profile"] = json!(relative(&unopened.join("profile.json")));
        let bytes = serde_json::to_vec(&value).unwrap();
        write(&path, &bytes);
        let held = MailboxWorkerConfig::hold_file(&relative(&path)).unwrap();
        let snapshot = held.config().clone();
        held.check_source().unwrap();
        assert_eq!(
            MailboxWorkerConfig::load_file(&relative(&path))
                .unwrap()
                .max_calls(),
            2
        );
        assert!(!unopened.exists());
        assert_eq!(fs::read_dir(fixture.path()).unwrap().count(), 1);
        value["max_calls"] = json!(3);
        write(&path, &serde_json::to_vec(&value).unwrap());
        assert!(held.check_source().is_err());
        assert_eq!(snapshot.max_calls(), 2);
        assert_eq!(
            MailboxWorkerConfig::load_file(&relative(&path))
                .unwrap()
                .max_calls(),
            3
        );
        write(&path, &bytes);
        let held = MailboxWorkerConfig::hold_file(&relative(&path)).unwrap();
        let replacement = fixture.join("replacement.json");
        write(&replacement, &bytes);
        fs::rename(replacement, &path).unwrap();
        assert!(
            held.check_source().is_err(),
            "equal bytes on another inode are not the original source"
        );
        let held = MailboxWorkerConfig::hold_file(&relative(&path)).unwrap();
        fs::remove_file(&path).unwrap();
        assert!(held.check_source().is_err());
        assert!(MailboxWorkerConfig::hold_file(&relative(&path)).is_err());
        assert!(!unopened.exists());
    }

    #[test]
    fn protected_configuration_refuses_untrusted_names_links_modes_and_extent() {
        let fixture = Fixture::create("mailbox-worker-config", "refusals").unwrap();
        let path = fixture.join("worker.json");
        let bytes = serde_json::to_vec(&configuration()).unwrap();
        write(&path, &bytes);
        for name in [
            "",
            "/worker.json",
            "../worker.json",
            "target//worker.json",
            "target/.git/worker.json",
        ] {
            assert!(MailboxWorkerConfig::hold_file(name).is_err());
        }
        symlink(&path, fixture.join("alias.json")).unwrap();
        assert!(MailboxWorkerConfig::hold_file(&relative(&fixture.join("alias.json"))).is_err());
        fs::hard_link(&path, fixture.join("hardlink.json")).unwrap();
        assert!(MailboxWorkerConfig::hold_file(&relative(&path)).is_err());
        fs::remove_file(fixture.join("hardlink.json")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
        assert!(MailboxWorkerConfig::hold_file(&relative(&path)).is_err());
        write(&path, &bytes);
        assert!(MailboxWorkerConfig::hold_file(&relative(&path)).is_ok());
        for bytes in [
            vec![],
            vec![b' '; MAX_MAILBOX_WORKER_CONFIG_BYTES + 1],
            b"{}".to_vec(),
        ] {
            write(&path, &bytes);
            assert!(MailboxWorkerConfig::load_file(&relative(&path)).is_err());
        }
    }
}
