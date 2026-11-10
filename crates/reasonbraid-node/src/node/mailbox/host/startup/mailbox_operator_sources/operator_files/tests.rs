use super::*;
use reasonbraid_core::fixture::Fixture;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};

fn private_write(path: &std::path::Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
fn setup() -> (Fixture, GuestMailboxProfile, Value, Value) {
    let fixture = Fixture::create("mailbox-operator-files", "private-inputs").unwrap();
    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let root = reasonbraid_core::repository_root().unwrap();
    let base = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let runtime = json!({"version":1,"profile":PROFILE,"assets":format!("{base}/unopened-assets"),"attempts":format!("{base}/runtime-attempts")});
    let provider = json!({"version":1,"profile":PROFILE,"endpoint":"https://provider.example.invalid/v1/responses","model":"reasonbraid-probe-model",
        "credential":{"path":format!("{base}/credentials/unopened.key"),"version":"v1"},"attempts":format!("{base}/provider-attempts"),"tls":{"minimum":"1.3","trust":"system"}});
    private_write(
        &fixture.join("runtime.json"),
        &serde_json::to_vec(&runtime).unwrap(),
    );
    private_write(
        &fixture.join("provider.json"),
        &serde_json::to_vec(&provider).unwrap(),
    );
    let profile=GuestMailboxProfile::parse(&serde_json::to_vec(&json!({"version":1,"profile":"darwin_arm64_serial_mailbox",
        "runtime_profile":format!("{base}/runtime.json"),"provider_profile":format!("{base}/provider.json"),"artifacts":format!("{base}/artifacts"),
        "certificate":format!("{base}/certificate.pem"),"host_control_port":4312,"fixture_port":4313,"startup_lifetime_ms":25000,"call_lifetime_ms":1000})).unwrap()).unwrap();
    (fixture, profile, runtime, provider)
}

#[test]
fn held_private_operator_files_validate_references_without_opening_them() {
    let (fixture, profile, runtime, provider) = setup();
    let files = OperatorFiles::open(&profile).unwrap();
    files.check().unwrap();
    files.check().unwrap();
    assert_eq!(
        files.runtime_attempts(),
        runtime["attempts"].as_str().unwrap()
    );
    assert_eq!(
        files.provider_attempts(),
        provider["attempts"].as_str().unwrap()
    );
    assert_eq!(
        files.credential_reference(),
        (provider["credential"]["path"].as_str().unwrap(), "v1")
    );
    for name in [
        "unopened-assets",
        "runtime-attempts",
        "provider-attempts",
        "credentials",
        "certificate.pem",
        "artifacts",
    ] {
        assert!(!fixture.join(name).exists());
    }
}

#[test]
fn operator_name_replacement_and_same_inode_edits_refuse_even_with_equal_bytes() {
    for name in ["runtime.json", "provider.json"] {
        for replace in [true, false] {
            let (fixture, profile, _, _) = setup();
            let files = OperatorFiles::open(&profile).unwrap();
            let path = fixture.join(name);
            let mut raw = fs::read(&path).unwrap();
            if replace {
                fs::rename(&path, fixture.join("original.json")).unwrap();
            } else {
                raw.push(b' ');
            }
            private_write(&path, &raw);
            assert!(files.check().is_err(), "{name}/{replace}");
        }
    }
}

#[test]
fn private_operator_modes_types_and_extents_refuse_with_default_reader_unchanged() {
    for case in [
        "file_mode",
        "parent_mode",
        "symlink",
        "hardlink",
        "fifo",
        "empty",
        "oversized",
        "directory",
    ] {
        let (fixture, profile, _, _) = setup();
        let path = fixture.join("provider.json");
        match case {
            "file_mode" => {
                fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
                HeldConfiguration::open(profile.provider_profile(), MAX_BYTES).unwrap();
            }
            "parent_mode" => {
                fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o755)).unwrap();
                HeldConfiguration::open(profile.provider_profile(), MAX_BYTES).unwrap();
            }
            "symlink" => {
                fs::rename(&path, fixture.join("original.json")).unwrap();
                symlink("original.json", &path).unwrap();
            }
            "hardlink" => fs::hard_link(&path, fixture.join("alias.json")).unwrap(),
            "fifo" => {
                fs::remove_file(&path).unwrap();
                assert!(std::process::Command::new("mkfifo")
                    .args(["-m", "600"])
                    .arg(&path)
                    .status()
                    .unwrap()
                    .success());
            }
            "empty" => private_write(&path, &[]),
            "oversized" => private_write(&path, &vec![b' '; MAX_BYTES + 1]),
            _ => {
                fs::remove_file(&path).unwrap();
                fs::create_dir(&path).unwrap();
            }
        }
        assert!(OperatorFiles::open(&profile).is_err(), "{case}");
    }
    let (fixture, profile, _, _) = setup();
    let held = OperatorFiles::open(&profile).unwrap();
    let ordinary = HeldConfiguration::open(profile.provider_profile(), MAX_BYTES).unwrap();
    // File bytes/stamp stay unchanged; only the final parent loses privacy.
    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(held.check().is_err());
    ordinary.check().unwrap();
}

#[test]
fn closed_fixed_operator_schemas_refs_and_duplicate_fields_refuse() {
    let (fixture, profile, runtime, provider) = setup();
    for (field, bad) in [
        ("version", json!(true)),
        ("version", json!(2)),
        ("profile", json!("foreign")),
        ("assets", runtime["attempts"].clone()),
        ("attempts", json!("../outside")),
        ("extra", json!(1)),
    ] {
        let mut value = runtime.clone();
        value[field] = bad;
        private_write(
            &fixture.join("runtime.json"),
            &serde_json::to_vec(&value).unwrap(),
        );
        assert!(OperatorFiles::open(&profile).is_err(), "runtime {field}");
    }
    private_write(
        &fixture.join("runtime.json"),
        &serde_json::to_vec(&runtime).unwrap(),
    );
    for (field, bad) in [
        ("version", json!(true)),
        ("profile", json!("foreign")),
        ("endpoint", json!("https://foreign.invalid/v1/responses")),
        ("model", json!("foreign")),
        ("tls", json!({"minimum":"1.2","trust":"system"})),
        (
            "credential",
            json!({"path":provider["attempts"],"version":"v1"}),
        ),
        ("credential", json!({"path":"target/key","version":""})),
        (
            "credential",
            json!({"path":"target/key","version":"v1","extra":1}),
        ),
        ("extra", json!(1)),
    ] {
        let mut value = provider.clone();
        value[field] = bad;
        private_write(
            &fixture.join("provider.json"),
            &serde_json::to_vec(&value).unwrap(),
        );
        assert!(OperatorFiles::open(&profile).is_err(), "provider {field}");
    }
    let raw = serde_json::to_vec(&provider).unwrap();
    let text = String::from_utf8(raw.clone()).unwrap();
    for bad in [
        text.replace("\"version\":1", "\"version\":1,\"version\":1")
            .into_bytes(),
        text.replace("\"version\":1", "\"version\":1,\"\\u0076ersion\":1")
            .into_bytes(),
        vec![0xff],
        b"[]".to_vec(),
    ] {
        private_write(&fixture.join("provider.json"), &bad);
        assert!(OperatorFiles::open(&profile).is_err());
    }
    let mut padded = raw;
    padded.resize(MAX_BYTES, b' ');
    private_write(&fixture.join("provider.json"), &padded);
    OperatorFiles::open(&profile).unwrap();
    padded.push(b' ');
    private_write(&fixture.join("provider.json"), &padded);
    assert!(OperatorFiles::open(&profile).is_err());
    println!("mailbox private-operator-file witness: actual two read-only protected files hold exact bytes/name identity and fixed closed settings; aliases/modes/types/extents/schema/namespace refuse, old nonprivate protected reader still accepts its valid modes. All referenced directories/key/certificate/assets stay unopened; file/data mechanics only, no original Node/Call/paid qualification");
}
