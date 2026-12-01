use super::*;
use serde_json::{json, Value};

fn configuration() -> Value {
    json!({
        "version":1,"profile":"darwin_arm64_serial_mailbox",
        "runtime_profile":"target/mailbox-operator/runtime.json",
        "artifacts":"target/mailbox-operator/artifacts",
        "provider_profile":"target/mailbox-operator/provider.json",
        "certificate":"target/mailbox-operator/certificate.pem",
        "host_control_port":4312,"fixture_port":4313,
        "startup_lifetime_ms":25000,"call_lifetime_ms":5000
    })
}

fn system_configuration() -> Value {
    let mut value = configuration();
    value["version"] = json!(2);
    let fields = value.as_object_mut().unwrap();
    fields.remove("certificate");
    fields.remove("fixture_port");
    value
}

#[test]
fn mailbox_profile_families_require_named_fields() {
    let mut fixture = configuration();
    let mut system = system_configuration();
    let common = [
        "version",
        "profile",
        "runtime_profile",
        "artifacts",
        "provider_profile",
    ];
    let limits = ["startup_lifetime_ms", "call_lifetime_ms"];
    let fixture_fields = common
        .into_iter()
        .chain(["certificate", "host_control_port", "fixture_port"])
        .chain(limits);
    let system_fields = common
        .into_iter()
        .chain(["host_control_port"])
        .chain(limits);
    let fixture_array = fixture_fields
        .map(|field| fixture[field].take())
        .collect::<Vec<_>>();
    let system_array = system_fields
        .map(|field| system[field].take())
        .collect::<Vec<_>>();
    assert_eq!(
        (
            GuestMailboxProfile::parse(&serde_json::to_vec(&fixture_array).unwrap()).is_ok(),
            GuestSystemMailboxProfile::parse(&serde_json::to_vec(&system_array).unwrap()).is_ok(),
        ),
        (false, false),
        "both profile families require JSON objects"
    );
}

#[test]
fn closed_system_profile_checks_version_bounds_and_unused_selectors() {
    let value = system_configuration();
    let bytes = serde_json::to_vec(&value).unwrap();
    let profile = GuestSystemMailboxProfile::parse(&bytes).unwrap();
    assert_eq!(
        profile.runtime_profile(),
        "target/mailbox-operator/runtime.json"
    );
    assert_eq!(profile.artifacts(), "target/mailbox-operator/artifacts");
    assert_eq!(
        profile.provider_profile(),
        "target/mailbox-operator/provider.json"
    );
    assert_eq!(profile.host_control_port(), 4312);
    assert_eq!(profile.startup_lifetime(), Duration::from_secs(25));
    assert_eq!(profile.call_lifetime(), Duration::from_secs(5));
    assert!(!format!("{profile:?}").contains("target/"));
    assert!(GuestMailboxProfile::parse(&bytes).is_err());
    assert!(
        GuestSystemMailboxProfile::parse(&serde_json::to_vec(&configuration()).unwrap()).is_err()
    );

    for (field, invalid) in [
        ("version", json!(1)),
        ("profile", json!("darwin_arm64_serial_task")),
        ("certificate", json!("target/fixture.pem")),
        ("fixture_port", json!(4313)),
        ("endpoint", json!("unused")),
        ("model", json!("unused")),
        ("credential", json!("unused")),
        ("host_control_port", json!(0)),
        ("host_control_port", json!(true)),
        ("startup_lifetime_ms", json!(30_001)),
        ("call_lifetime_ms", json!(25_001)),
        ("provider_profile", json!("/provider.json")),
        (
            "provider_profile",
            json!("target/mailbox-operator/artifacts/provider.json"),
        ),
        (
            "provider_profile",
            json!("target/mailbox-operator/runtime.json"),
        ),
    ] {
        let mut candidate = value.clone();
        candidate[field] = invalid;
        assert!(
            GuestSystemMailboxProfile::parse(&serde_json::to_vec(&candidate).unwrap()).is_err(),
            "{field}"
        );
    }
    let duplicate = String::from_utf8(bytes.clone()).unwrap().replacen(
        "\"version\":2",
        "\"version\":2,\"version\":2",
        1,
    );
    assert_ne!(duplicate.as_bytes(), bytes);
    assert!(GuestSystemMailboxProfile::parse(duplicate.as_bytes()).is_err());
    let mut max = bytes;
    max.resize(MAX_MAILBOX_PROFILE_JSON_BYTES, b' ');
    assert!(GuestSystemMailboxProfile::parse(&max).is_ok());
    max.push(b' ');
    assert!(GuestSystemMailboxProfile::parse(&max).is_err());
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn held_system_profile_refuses_a_same_byte_replacement() {
    use reasonbraid_core::fixture::Fixture;
    use std::{fs, os::unix::fs::PermissionsExt};

    let fixture = Fixture::create("mailbox-profile-held", "system-replacement").unwrap();
    let root = reasonbraid_core::repository_root().unwrap();
    let path = fixture.join("system.json");
    let relative = path.strip_prefix(&root).unwrap().to_str().unwrap();
    let bytes = serde_json::to_vec(&system_configuration()).unwrap();
    let write = || {
        fs::write(&path, &bytes).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    };
    write();
    let held = GuestSystemMailboxProfile::hold_file(relative).unwrap();
    held.check_source().unwrap();
    assert!(!format!("{held:?}").contains(relative));
    assert_eq!(fs::read_dir(fixture.path()).unwrap().count(), 1);
    fs::rename(&path, fixture.join("original.json")).unwrap();
    write();
    assert!(held.check_source().is_err());
    GuestSystemMailboxProfile::hold_file(relative)
        .unwrap()
        .check_source()
        .unwrap();
}

#[test]
fn closed_profile_retains_only_operator_data_and_fixed_full_capacity_requirements() {
    let mut bytes = serde_json::to_vec(&configuration()).unwrap();
    let profile = GuestMailboxProfile::parse(&bytes).unwrap().clone();
    assert_eq!(
        profile.runtime_profile(),
        "target/mailbox-operator/runtime.json"
    );
    assert_eq!(profile.artifacts(), "target/mailbox-operator/artifacts");
    assert_eq!(
        profile.provider_profile(),
        "target/mailbox-operator/provider.json"
    );
    assert_eq!(
        profile.certificate(),
        "target/mailbox-operator/certificate.pem"
    );
    assert_eq!(profile.host_control_port(), 4312);
    assert_eq!(profile.fixture_port(), 4313);
    assert_eq!(profile.startup_lifetime(), Duration::from_secs(25));
    assert_eq!(profile.call_lifetime(), Duration::from_secs(5));
    assert!(!format!("{profile:?}").contains("target/"));
    bytes.resize(MAX_MAILBOX_PROFILE_JSON_BYTES, b' ');
    assert!(GuestMailboxProfile::parse(&bytes).is_ok());
    bytes.push(b' ');
    assert!(GuestMailboxProfile::parse(&bytes).is_err());

    assert_eq!(super::super::MAX_MAILBOX_RUN_JSON_BYTES, 413136);
    assert_eq!(MAX_MAILBOX_BODY_BYTES, 65536);
    assert_eq!(super::super::MAX_MAILBOX_SOURCE_REQUEST_BYTES, 2097152);
    assert_eq!(MAILBOX_CLI_OTHER_BYTES, 131072);
    assert_eq!(MAX_MAILBOX_CLI_CAPTURE_BYTES, 524288);
    // A complete valid body witnessing sixfold JSON expansion. The two string
    // quotes and every other event/console byte use the separate other budget.
    let body = reasonbraid_core::MailboxBody::new("\u{1}".repeat(65536)).unwrap();
    let encoded = serde_json::to_vec(&body).unwrap();
    assert_eq!(encoded.len() - 2, 393216);
    let event = serde_json::to_vec(&json!({"type":"item.completed",
        "item":{"id":"final","type":"agent_message","text":body}}))
    .unwrap();
    let other = event.len() - (encoded.len() - 2);
    assert!(other < MAILBOX_CLI_OTHER_BYTES);
    assert!(event.len() > 65536); // The old combined capture cannot carry it.
    assert_eq!(
        event.len() + (MAILBOX_CLI_OTHER_BYTES - other),
        MAX_MAILBOX_CLI_CAPTURE_BYTES
    );
    // Check the byte-wise premise on controls, quotes, slashes, UTF-8 widths
    // and supplementary scalars; NUL is deliberately not a valid mailbox body.
    for character in [
        '\u{1}', '\n', '\r', '\t', '"', '\\', '/', 'a', 'é', '雪', '🙂',
    ] {
        let text = character.to_string();
        let json = serde_json::to_vec(&text).unwrap();
        assert!(json.len() - 2 <= 6 * text.len());
    }
}

#[test]
fn closed_profile_refuses_selectors_coercion_duplicate_fields_and_incompatible_names() {
    let original = configuration();
    let bytes = serde_json::to_string(&original).unwrap();
    for invalid in [
        Vec::new(),
        b"[]".to_vec(),
        b"null".to_vec(),
        bytes
            .replacen("\"version\":1", "\"version\":1,\"version\":1", 1)
            .into_bytes(),
        bytes
            .replacen("\"version\":1", "\"version\":1,\"\\u0076ersion\":1", 1)
            .into_bytes(),
        bytes
            .replace("\"version\":1", "\"version\":1.0")
            .into_bytes(),
        bytes
            .replace("\"version\":1", "\"version\":NaN")
            .into_bytes(),
        bytes
            .replace(
                "\"call_lifetime_ms\":5000",
                "\"call_lifetime_ms\":18446744073709551616",
            )
            .into_bytes(),
        [bytes.as_bytes(), b"true"].concat(),
        vec![b' '; MAX_MAILBOX_PROFILE_JSON_BYTES + 1],
    ] {
        assert!(GuestMailboxProfile::parse(&invalid).is_err());
    }
    for selector in [
        "script",
        "limits",
        "task",
        "serial_mailbox",
        "capture_bytes",
        "input_bytes",
    ] {
        let mut value = original.clone();
        value[selector] = json!(true);
        assert!(GuestMailboxProfile::parse(&serde_json::to_vec(&value).unwrap()).is_err());
    }
    for field in original.as_object().unwrap().keys() {
        let mut missing = original.clone();
        missing.as_object_mut().unwrap().remove(field);
        assert!(GuestMailboxProfile::parse(&serde_json::to_vec(&missing).unwrap()).is_err());
    }
    for (field, replacement) in [
        ("version", json!(2)),
        ("profile", json!("darwin_arm64_serial_task")),
        ("host_control_port", json!(0)),
        ("fixture_port", json!(4312)),
        ("fixture_port", json!(65536)),
        ("fixture_port", json!(true)),
        ("fixture_port", json!("4313")),
        ("fixture_port", json!(4313.0)),
        ("fixture_port", json!(-1)),
        ("startup_lifetime_ms", json!(0)),
        ("startup_lifetime_ms", json!(30001)),
        ("call_lifetime_ms", json!(0)),
        ("call_lifetime_ms", json!(25001)),
        ("runtime_profile", json!("/runtime.json")),
        ("provider_profile", json!("target/../provider.json")),
        ("certificate", json!("target/.git/cert.pem")),
        ("certificate", json!("target//cert.pem")),
        ("certificate", json!("target/config name.pem")),
        ("artifacts", json!("target/mailbox-operator/runtime.json")),
        (
            "artifacts",
            json!("target/mailbox-operator/runtime.json/child"),
        ),
        (
            "provider_profile",
            json!("target/mailbox-operator/artifacts/provider.json"),
        ),
        ("runtime_profile", json!("target/mailbox-operator")),
    ] {
        let mut value = original.clone();
        value[field] = replacement;
        assert!(
            GuestMailboxProfile::parse(&serde_json::to_vec(&value).unwrap()).is_err(),
            "{field}"
        );
    }
    for field in [
        "runtime_profile",
        "artifacts",
        "provider_profile",
        "certificate",
    ] {
        for invalid in ["x".repeat(1025), "x".repeat(256), vec!["x"; 17].join("/")] {
            let mut value = original.clone();
            value[field] = json!(invalid);
            assert!(GuestMailboxProfile::parse(&serde_json::to_vec(&value).unwrap()).is_err());
        }
    }
    let mut boundary = original;
    boundary["startup_lifetime_ms"] = json!(30000);
    boundary["call_lifetime_ms"] = json!(30000);
    boundary["fixture_port"] = json!(65535);
    assert!(GuestMailboxProfile::parse(&serde_json::to_vec(&boundary).unwrap()).is_ok());
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn protected_profile_reads_only_snapshot_data_and_refuses_untrusted_sources() {
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};
    let fixture = Fixture::create("mailbox-profile-tests", "protected-data").unwrap();
    let relative = |path: &std::path::Path| {
        path.strip_prefix(reasonbraid_core::repository_root().unwrap())
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned()
    };
    let path = fixture.join("profile.json");
    let bytes = serde_json::to_vec(&configuration()).unwrap();
    fs::write(&path, &bytes).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let loaded = GuestMailboxProfile::load_file(&relative(&path)).unwrap();
    assert_eq!(loaded.fixture_port(), 4313);
    // Referenced files were not required, opened or created by this DATA load.
    assert_eq!(fs::read_dir(fixture.path()).unwrap().count(), 1);
    symlink(&path, fixture.join("alias.json")).unwrap();
    assert!(GuestMailboxProfile::load_file(&relative(&fixture.join("alias.json"))).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
    assert!(GuestMailboxProfile::load_file(&relative(&path)).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    fs::hard_link(&path, fixture.join("hardlink.json")).unwrap();
    assert!(GuestMailboxProfile::load_file(&relative(&path)).is_err());
    fs::remove_file(fixture.join("hardlink.json")).unwrap();
    for invalid in [
        Vec::new(),
        vec![b' '; MAX_MAILBOX_PROFILE_JSON_BYTES + 1],
        b"{}".to_vec(),
    ] {
        fs::write(&path, invalid).unwrap();
        assert!(GuestMailboxProfile::load_file(&relative(&path)).is_err());
    }
    fs::write(&path, bytes).unwrap();
    assert!(GuestMailboxProfile::load_file(&relative(&path)).is_ok());
    // A loaded snapshot neither follows nor attests subsequent file changes.
    fs::write(&path, b"{}").unwrap();
    assert!(GuestMailboxProfile::load_file(&relative(&path)).is_err());
    assert_eq!(loaded.fixture_port(), 4313);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn held_profile_keeps_exact_operator_source_separate_from_cloneable_data() {
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::create("mailbox-profile-held", "original").unwrap();
    let path = fixture.join("profile.json");
    let root = reasonbraid_core::repository_root().unwrap();
    let relative = path.strip_prefix(&root).unwrap().to_str().unwrap();
    let mut bytes = serde_json::to_vec(&configuration()).unwrap();
    bytes.resize(MAX_MAILBOX_PROFILE_JSON_BYTES, b' ');
    fs::write(&path, &bytes).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let held = GuestMailboxProfile::hold_file(relative).unwrap();
    let copied_data = held.profile().clone();
    held.check_source().unwrap();
    held.check_source().unwrap();
    assert_eq!(held.profile().fixture_port(), 4313);
    assert!(!format!("{held:?}").contains(relative));
    assert_eq!(fs::read_dir(fixture.path()).unwrap().count(), 1);

    // A replacement with identical bytes is a valid fresh snapshot, but it is
    // not the file this owner retained. Neither DATA clone restores custody.
    fs::rename(&path, fixture.join("original.json")).unwrap();
    fs::write(&path, &bytes).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        GuestMailboxProfile::load_file(relative)
            .unwrap()
            .fixture_port(),
        copied_data.fixture_port()
    );
    assert!(held.check_source().is_err());
    assert_eq!(held.profile().fixture_port(), copied_data.fixture_port());
    drop(held);
    let current = GuestMailboxProfile::hold_file(relative).unwrap();
    current.check_source().unwrap();
    bytes.push(b' ');
    fs::write(&path, bytes).unwrap();
    assert!(current.check_source().is_err());
    assert!(GuestMailboxProfile::hold_file(relative).is_err());
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn held_profile_rechecks_bytes_names_links_and_protected_parent_chain() {
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};

    for case in [
        "edit",
        "permissions",
        "hardlink",
        "symlink",
        "parent-replaced",
        "parent-permissions",
        "nested-repository",
        "removed",
    ] {
        let fixture = Fixture::create("mailbox-profile-held", case).unwrap();
        let directory = fixture.join("operator");
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let path = directory.join("profile.json");
        let bytes = serde_json::to_vec(&configuration()).unwrap();
        fs::write(&path, &bytes).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let relative = path.strip_prefix(&root).unwrap().to_str().unwrap();
        let held = GuestMailboxProfile::hold_file(relative).unwrap();
        held.check_source().unwrap();
        match case {
            "edit" => {
                let changed = String::from_utf8(bytes.clone())
                    .unwrap()
                    .replace("4313", "4314");
                assert_eq!(changed.len(), bytes.len());
                fs::write(&path, changed).unwrap();
            }
            "permissions" => fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap(),
            "hardlink" => fs::hard_link(&path, directory.join("alias.json")).unwrap(),
            "symlink" => {
                fs::rename(&path, directory.join("original.json")).unwrap();
                symlink("original.json", &path).unwrap();
            }
            "parent-replaced" => {
                fs::rename(&directory, fixture.join("old-operator")).unwrap();
                fs::create_dir(&directory).unwrap();
                fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
                fs::write(&path, &bytes).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            }
            "parent-permissions" => {
                fs::set_permissions(&directory, fs::Permissions::from_mode(0o777)).unwrap()
            }
            "nested-repository" => fs::write(directory.join(".git"), b"marker\n").unwrap(),
            _ => fs::remove_file(&path).unwrap(),
        }
        assert!(held.check_source().is_err(), "{case}");
        assert_eq!(held.profile().fixture_port(), 4313, "snapshot stays DATA");
        // Restore only this fixture's parent permissions for its own cleanup.
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    }
}
