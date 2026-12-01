use super::*;
use crate::{GuestMailboxProfile, GuestSystemMailboxProfile};
use reasonbraid_core::fixture::Fixture;
use serde_json::json;
use std::fs;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};

fn write(path: &std::path::Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
pub(super) fn setup() -> (
    Fixture,
    Arc<OperatorFiles>,
    Arc<MailboxRequestFiles>,
    Arc<MailboxWorkCertificate>,
) {
    let (fixture, request) = MailboxRequestFiles::physical_for_control();
    let operator = operator_for(&fixture, ProfileKind::Fixture);
    write(
        &fixture.join("attempts/call-one/certificate.pem"),
        b"bound certificate bytes",
    );
    let certificate = Arc::new(
        request
            .bind_certificate(b"bound certificate bytes")
            .unwrap(),
    );
    (fixture, operator, request, certificate)
}

pub(super) fn setup_system() -> (Fixture, Arc<OperatorFiles>, Arc<MailboxRequestFiles>) {
    let (fixture, request) = MailboxRequestFiles::physical_for_control();
    let operator = operator_for(&fixture, ProfileKind::System);
    (fixture, operator, request)
}

fn operator_for(fixture: &Fixture, kind: ProfileKind) -> Arc<OperatorFiles> {
    fs::create_dir(fixture.join("credentials")).unwrap();
    fs::set_permissions(
        fixture.join("credentials"),
        fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let root = reasonbraid_core::repository_root().unwrap();
    let base = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let runtime = json!({"version":1,"profile":super::super::PROFILE,
        "assets":format!("{base}/unopened-assets"),"attempts":format!("{base}/runtime-attempts")});
    let endpoint = match kind {
        ProfileKind::Fixture => "https://provider.example.invalid/v1/responses",
        ProfileKind::System => "https://system.example.invalid/v1/responses",
    };
    let provider = json!({"version":1,"profile":super::super::PROFILE,
        "endpoint":endpoint,"model":"reasonbraid-probe-model",
        "credential":{"path":format!("{base}/credentials/unopened.key"),"version":"v1"},
        "attempts":format!("{base}/attempts"),"tls":{"minimum":"1.3","trust":"system"}});
    write(
        &fixture.join("runtime.json"),
        &serde_json::to_vec(&runtime).unwrap(),
    );
    write(
        &fixture.join("provider.json"),
        &serde_json::to_vec(&provider).unwrap(),
    );
    let mut profile = json!({
        "version":2,
        "profile":"darwin_arm64_serial_mailbox",
        "runtime_profile":format!("{base}/runtime.json"),
        "provider_profile":format!("{base}/provider.json"),
        "artifacts":format!("{base}/unopened-artifacts"),
        "host_control_port":4312,
        "startup_lifetime_ms":25000,
        "call_lifetime_ms":1000
    });
    let operator = match kind {
        ProfileKind::Fixture => {
            profile["version"] = json!(1);
            profile["certificate"] = json!(format!("{base}/selected.pem"));
            profile["fixture_port"] = json!(4313);
            let profile =
                GuestMailboxProfile::parse(&serde_json::to_vec(&profile).unwrap()).unwrap();
            OperatorFiles::open(&profile)
        }
        ProfileKind::System => {
            let profile =
                GuestSystemMailboxProfile::parse(&serde_json::to_vec(&profile).unwrap()).unwrap();
            OperatorFiles::open_system(&profile)
        }
    };
    Arc::new(operator.unwrap())
}

#[test]
fn mailbox_eight_source_files_retain_actual_owners_and_fixed_order_without_key_read() {
    let (fixture, operator, request, certificate) = setup();
    let weak_operator = Arc::downgrade(&operator);
    let weak_request = Arc::downgrade(&request);
    let weak_certificate = Arc::downgrade(&certificate);
    let files = operator
        .bind_input_files(request.clone(), certificate.clone())
        .unwrap();
    drop((operator, request, certificate));
    let metadata = files.source_metadata().unwrap();
    let paths = [
        fixture.join("attempts/call-one"),
        fixture.join("attempts/call-one/request.json"),
        fixture.join("attempts/call-one/certificate.pem"),
        fixture.join("provider.json"),
        fixture.path().to_owned(),
        fixture.join("credentials"),
        fixture.join("attempts"),
        reasonbraid_core::repository_root().unwrap(),
    ];
    for (held, path) in metadata.iter().zip(paths) {
        let named = fs::metadata(path).unwrap();
        assert_eq!(
            (held.dev(), held.ino(), held.mode(), held.uid()),
            (named.dev(), named.ino(), named.mode(), named.uid())
        );
        assert_eq!(held.is_file(), named.is_file());
    }
    assert!(!fixture.join("credentials/unopened.key").exists());
    assert!(weak_operator.upgrade().is_some());
    assert!(weak_request.upgrade().is_some());
    assert!(weak_certificate.upgrade().is_some());
    drop(files);
    assert!(weak_operator.upgrade().is_none());
    assert!(weak_request.upgrade().is_none());
    assert!(weak_certificate.upgrade().is_none());
}

#[test]
fn mailbox_eight_source_files_refuse_foreign_request_certificate_and_attempts() {
    let (_fixture, operator, request, certificate) = setup();
    let (_other_fixture, other_operator, other_request, other_certificate) = setup();
    assert!(operator
        .bind_input_files(request.clone(), other_certificate)
        .is_err());
    assert!(operator
        .bind_input_files(other_request, certificate.clone())
        .is_err());
    assert!(other_operator
        .bind_input_files(request, certificate)
        .is_err());
}

#[test]
fn mailbox_eight_source_files_refuse_replaced_files_directories_and_unsafe_names() {
    for name in [
        "provider.json",
        "attempts/call-one/request.json",
        "attempts/call-one/certificate.pem",
        "credentials",
        "attempts",
        "attempts/call-one",
    ] {
        let (fixture, operator, request, certificate) = setup();
        let files = operator.bind_input_files(request, certificate).unwrap();
        let path = fixture.join(name);
        let backup = fixture.join("retained-original");
        fs::rename(&path, &backup).unwrap();
        if backup.is_dir() {
            fs::create_dir(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        } else {
            write(&path, &fs::read(&backup).unwrap());
        }
        assert!(files.check().is_err(), "equal replacement {name}");
    }
    for name in [
        "provider.json",
        "attempts/call-one/request.json",
        "attempts/call-one/certificate.pem",
    ] {
        let (fixture, operator, request, certificate) = setup();
        let files = operator.bind_input_files(request, certificate).unwrap();
        fs::hard_link(fixture.join(name), fixture.join("second-link")).unwrap();
        assert!(files.check().is_err(), "hard link {name}");
    }
    for case in ["mode", "git", "symlink"] {
        let (fixture, operator, request, certificate) = setup();
        let files = operator.bind_input_files(request, certificate).unwrap();
        let path = fixture.join("credentials");
        match case {
            "mode" => fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap(),
            "git" => {
                fs::write(path.join(".git"), b"boundary").unwrap();
            }
            _ => {
                fs::rename(&path, fixture.join("original-credentials")).unwrap();
                symlink("original-credentials", &path).unwrap();
            }
        }
        assert!(files.check().is_err(), "{case}");
    }
}

#[test]
fn mailbox_seven_system_sources_hold_the_original_files_without_ca_or_key() {
    let (fixture, operator, request) = setup_system();
    let (_other_fixture, other_operator, other_request, _other_certificate) = setup();
    assert!(other_operator
        .bind_system_input_files(other_request.clone())
        .is_err());
    assert!(operator
        .bind_system_input_files(other_request.clone())
        .is_err());

    let files = operator.bind_system_input_files(request.clone()).unwrap();
    files.check_system_original(&operator, &request).unwrap();
    assert!(files
        .check_system_original(&other_operator, &request)
        .is_err());
    assert!(files
        .check_system_original(&operator, &other_request)
        .is_err());
    assert!(files.source_metadata().is_err());

    let paths = [
        fixture.join("attempts/call-one"),
        fixture.join("attempts/call-one/request.json"),
        fixture.join("provider.json"),
        fixture.path().to_owned(),
        fixture.join("credentials"),
        fixture.join("attempts"),
        reasonbraid_core::repository_root().unwrap(),
    ];
    for (held, path) in files.system_source_metadata().unwrap().iter().zip(paths) {
        let named = fs::metadata(path).unwrap();
        assert_eq!(
            (held.dev(), held.ino(), held.mode(), held.uid()),
            (named.dev(), named.ino(), named.mode(), named.uid())
        );
    }
    assert!(!fixture.join("attempts/call-one/certificate.pem").exists());
    assert!(!fixture.join("credentials/unopened.key").exists());

    let certificate = fixture.join("attempts/call-one/certificate.pem");
    write(&certificate, b"bound certificate bytes");
    let same_request_ca = Arc::new(
        request
            .bind_certificate(b"bound certificate bytes")
            .unwrap(),
    );
    assert!(operator
        .bind_input_files(request.clone(), same_request_ca)
        .is_err());
    fs::remove_file(certificate).unwrap();

    let provider = fixture.join("provider.json");
    let retired = fixture.join("retained-provider.json");
    fs::rename(&provider, &retired).unwrap();
    write(&provider, &fs::read(&retired).unwrap());
    assert!(files.check_system_original(&operator, &request).is_err());
}
