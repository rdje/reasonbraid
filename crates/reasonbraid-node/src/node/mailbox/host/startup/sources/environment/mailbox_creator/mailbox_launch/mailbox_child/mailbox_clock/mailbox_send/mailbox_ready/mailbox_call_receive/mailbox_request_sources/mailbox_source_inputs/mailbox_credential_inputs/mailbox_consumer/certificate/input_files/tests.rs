use super::super::HeldMailboxCertificate;
use super::*;
use crate::node::mailbox::host::startup::mailbox_operator_sources::operator_files::input_files::physical_for_control;
use reasonbraid_core::fixture::Fixture;
use std::fs;
use std::os::unix::fs::PermissionsExt;
const CERT: &[u8] = b"-----BEGIN CERTIFICATE-----\nphysical-input-binding-only\n";
fn write(path: &std::path::Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
pub(super) fn setup() -> (
    Fixture,
    Arc<OperatorFiles>,
    Arc<MailboxRequestFiles>,
    Arc<BoundCertificate>,
) {
    let (fixture, operator, request, previous_work) = physical_for_control();
    drop(previous_work);
    write(&fixture.join("selected.pem"), CERT);
    write(&fixture.join("attempts/call-one/certificate.pem"), CERT);
    let root = reasonbraid_core::repository_root().unwrap();
    let base = fixture.path().strip_prefix(root).unwrap().to_str().unwrap();
    let original = Arc::new(
        HeldMailboxCertificate::open(
            &format!("{base}/selected.pem"),
            &format!("{base}/attempts"),
            &format!("{base}/credentials/unopened.key"),
        )
        .unwrap(),
    );
    let certificate = Arc::new(BoundCertificate::open(original, &request).unwrap());
    (fixture, operator, request, certificate)
}
#[test]
fn mailbox_consumer_input_files_bind_exact_terminal_owners_and_retain_selected_certificate() {
    let (fixture, operator, request, certificate) = setup();
    let inputs = BoundInputs::open(certificate.clone(), operator.clone(), request.clone()).unwrap();
    inputs
        .check_original(&certificate, &operator, &request)
        .unwrap();
    let again = Arc::new(BoundCertificate::open(certificate.original.clone(), &request).unwrap());
    assert!(inputs.check_original(&again, &operator, &request).is_err());
    let (_other_fixture, other_operator, other_request, other_certificate) = setup();
    assert!(inputs
        .check_original(&certificate, &other_operator, &request)
        .is_err());
    assert!(inputs
        .check_original(&certificate, &operator, &other_request)
        .is_err());
    assert!(BoundInputs::open(other_certificate, operator.clone(), request.clone()).is_err());
    drop((again, certificate, operator, request));
    inputs.check().unwrap();
    assert_eq!(inputs.physical.source_metadata().unwrap().len(), 8);
    assert!(!fixture.join("credentials/unopened.key").exists());
    fs::rename(
        fixture.join("selected.pem"),
        fixture.join("old-selected.pem"),
    )
    .unwrap();
    write(&fixture.join("selected.pem"), CERT);
    assert!(
        inputs.check().is_err(),
        "same-byte selected certificate replacement"
    );
}
#[test]
fn mailbox_consumer_input_files_retain_incomplete_and_completed_claims_without_ownership_cycle() {
    let (fixture, operator, request, certificate) = setup();
    let slot = InputFilesSlot::new();
    let owner = CertificateSlot {
        inputs: OnceLock::new(),
        resource: OnceLock::new(),
        held: AtomicBool::new(true),
    };
    owner.resource.set(certificate.clone()).ok().unwrap();
    owner.inputs.set(slot.clone()).ok().unwrap();
    assert!(owner.inputs.set(slot.clone()).is_err());
    assert!(!slot.held.load(Ordering::Acquire));
    let weak_certificate = Arc::downgrade(&certificate);
    slot.resource
        .set(Arc::new(
            BoundInputs::open(certificate, operator, request).unwrap(),
        ))
        .ok()
        .unwrap();
    drop(slot); // Canceled caller; original certificate slot keeps incomplete resource.
    let recovered = owner.inputs.get().unwrap();
    recovered.resource.get().unwrap().check().unwrap();
    assert!(!recovered.held.load(Ordering::Acquire));
    recovered.held.store(true, Ordering::Release); // Terminal state control only, no original factory claim.
    assert!(recovered.held.load(Ordering::Acquire));
    drop(owner);
    assert!(
        weak_certificate.upgrade().is_none(),
        "terminal owners must have no parent cycle"
    );
    assert!(!fixture.join("credentials/unopened.key").exists());
}

#[test]
fn mailbox_consumer_input_files_bind_system_ready_to_original_endpoint_and_file_set() {
    use crate::node::mailbox::host::startup::mailbox_operator_sources::operator_files::input_files::system_physical_for_control;
    use std::time::{Duration, Instant};

    let (fixture, operator, request) = system_physical_for_control();
    let cut = Instant::now() + Duration::from_secs(5);
    let (endpoint, _channel) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
    let (foreign, _foreign_channel) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
    let inputs = BoundInputs::open_system(&operator, request.clone(), endpoint.clone()).unwrap();
    inputs.check().unwrap();
    inputs
        .check_system_original(&operator, &request, &endpoint)
        .unwrap();
    assert!(matches!(
        inputs.check_system_original(&operator, &request, &foreign),
        Err(MailboxHostError::ForeignOriginal)
    ));
    let (_fixture_ca, fixture_operator, fixture_request, certificate) = setup();
    assert!(
        BoundInputs::open_system(&fixture_operator, fixture_request, endpoint.clone()).is_err()
    );
    assert!(matches!(
        inputs.check_original(&certificate, &operator, &request),
        Err(MailboxHostError::ForeignOriginal)
    ));

    let path = fixture.join("attempts/call-one/request.json");
    let previous = fixture.join("original-request.json");
    fs::rename(&path, &previous).unwrap();
    write(&path, &fs::read(previous).unwrap());
    assert!(inputs.check().is_err());
}
