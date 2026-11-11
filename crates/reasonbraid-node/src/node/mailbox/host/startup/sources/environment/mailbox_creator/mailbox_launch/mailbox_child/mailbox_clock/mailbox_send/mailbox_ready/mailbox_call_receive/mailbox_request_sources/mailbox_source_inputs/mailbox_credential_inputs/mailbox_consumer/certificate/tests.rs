use super::*;
use reasonbraid_core::fixture::Fixture;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
const BYTES: &[u8] = b"-----BEGIN CERTIFICATE-----\nsynthetic-binding-data-only\n";
fn write(path: &std::path::Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
fn setup() -> (
    Fixture,
    Arc<MailboxRequestFiles>,
    Arc<HeldMailboxCertificate>,
) {
    let (fixture, request) = MailboxRequestFiles::physical_for_control();
    let base = fixture
        .path()
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    write(&fixture.join("selected.pem"), BYTES);
    write(&fixture.join("attempts/call-one/certificate.pem"), BYTES);
    let original = Arc::new(
        HeldMailboxCertificate::open(
            &format!("{base}/selected.pem"),
            &format!("{base}/attempts"),
            &format!("{base}/unopened.key"),
        )
        .unwrap(),
    );
    (fixture, request, original)
}
#[test]
fn mailbox_work_certificate_binding_retains_actual_original_and_fixed_work_sources() {
    let (fixture, request, original) = setup();
    let bound = BoundCertificate::open(original.clone(), &request).unwrap();
    bound.check_original(&original, &request).unwrap();
    let (_foreign_fixture, foreign_request, foreign_source) = setup();
    assert!(bound.check_original(&foreign_source, &request).is_err());
    assert!(bound.check_original(&original, &foreign_request).is_err());
    drop(original);
    drop(request);
    bound.check().unwrap();
    bound.check().unwrap();
    assert!(!fixture.join("unopened.key").exists());
    assert_eq!(fs::read(fixture.join("selected.pem")).unwrap(), BYTES);
    assert_eq!(
        fs::read(fixture.join("attempts/call-one/certificate.pem")).unwrap(),
        BYTES
    );
    println!("mailbox work certificate witness: distinct actual selected original and fixed Call-work file held and compared; original request/source identity retained after caller aliases drop; no copy, key read, TLS qualification, eight-lease transfer or original Call/Node proof");
}
#[test]
fn mailbox_work_certificate_binding_refuses_same_byte_replacement_of_either_original() {
    for name in ["selected.pem", "attempts/call-one/certificate.pem"] {
        let (fixture, request, original) = setup();
        let bound = BoundCertificate::open(original, &request).unwrap();
        fs::rename(fixture.join(name), fixture.join("previous.pem")).unwrap();
        write(&fixture.join(name), BYTES);
        assert!(bound.check().is_err(), "same-byte replacement: {name}");
    }
}
#[test]
fn mailbox_work_certificate_binding_refuses_missing_mismatch_links_modes_and_changed_work() {
    for fault in [
        "missing",
        "different",
        "symlink",
        "hardlink",
        "mode",
        "nested_git",
        "request",
    ] {
        let (fixture, request, original) = setup();
        let path = fixture.join("attempts/call-one/certificate.pem");
        let bound = BoundCertificate::open(original.clone(), &request).unwrap();
        match fault {
            "missing" => fs::remove_file(&path).unwrap(),
            "different" => write(&path, b"-----BEGIN CERTIFICATE-----different"),
            "symlink" => {
                fs::rename(&path, fixture.join("old.pem")).unwrap();
                symlink("../../old.pem", &path).unwrap();
            }
            "hardlink" => fs::hard_link(&path, fixture.join("alias.pem")).unwrap(),
            "mode" => fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap(),
            "nested_git" => write(
                &fixture.join("attempts/call-one/.git"),
                b"boundary marker only; never inspect",
            ),
            _ => write(
                &fixture.join("attempts/call-one/request.json"),
                b"changed original request",
            ),
        }
        assert!(bound.check().is_err(), "retained binding: {fault}");
        assert!(
            BoundCertificate::open(original, &request).is_err(),
            "new binding: {fault}"
        );
    }
}
#[test]
fn mailbox_work_certificate_binding_preserves_existing_bounds_and_never_creates_missing_work_file()
{
    let (fixture, request, original) = setup();
    let path = fixture.join("attempts/call-one/certificate.pem");
    fs::remove_file(&path).unwrap();
    assert!(BoundCertificate::open(original, &request).is_err());
    assert!(!path.exists());
    for size in [0, 4096, 4097] {
        let mut bytes = BYTES.to_vec();
        bytes.resize(size, b' ');
        write(&path, &bytes);
        let bound = request.bind_certificate(&bytes);
        if size == 4096 {
            bound.unwrap().check().unwrap();
        } else {
            assert!(bound.is_err());
        }
    }
}
