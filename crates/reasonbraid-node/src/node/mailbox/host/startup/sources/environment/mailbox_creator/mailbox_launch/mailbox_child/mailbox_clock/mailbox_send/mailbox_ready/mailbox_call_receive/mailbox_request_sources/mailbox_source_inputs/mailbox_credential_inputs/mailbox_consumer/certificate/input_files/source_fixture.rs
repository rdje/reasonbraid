//! Actual physical source inputs; deliberately no original Node/SQL/Call owner.
use super::super::super::super::super::mailbox_certificate::HeldMailboxCertificate;
use super::*;
use crate::GuestMailboxProfile;
use reasonbraid_core::fixture::Fixture;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
fn write(path: &std::path::Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
impl BoundInputs {
    pub(in super::super::super::super) fn source_preparation_for_control(
    ) -> (Fixture, Arc<Self>, Value, String) {
        let (fixture, request, call) = MailboxRequestFiles::source_preparation_for_control();
        fs::create_dir(fixture.join("credentials")).unwrap();
        fs::set_permissions(
            fixture.join("credentials"),
            fs::Permissions::from_mode(0o700),
        )
        .unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let base = fixture.path().strip_prefix(root).unwrap().to_str().unwrap();
        let key = format!("{base}/credentials/unopened.key");
        let profile = "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1";
        write(
            &fixture.join("runtime.json"),
            &serde_json::to_vec(&json!({
            "version":1,"profile":profile,"assets":format!("{base}/unopened-assets"),
            "attempts":format!("{base}/runtime-attempts")}))
            .unwrap(),
        );
        write(&fixture.join("provider.json"), &serde_json::to_vec(&json!({
            "version":1,"profile":profile,"endpoint":"https://provider.example.invalid/v1/responses",
            "model":"reasonbraid-probe-model","credential":{"path":key,"version":"v1"},
            "attempts":format!("{base}/attempts"),"tls":{"minimum":"1.3","trust":"system"}})).unwrap());
        let certificate = b"-----BEGIN CERTIFICATE-----\nphysical-native-dispatch-only\n";
        write(&fixture.join("selected.pem"), certificate);
        write(
            &fixture.join("attempts/call-one/certificate.pem"),
            certificate,
        );
        write(
            &fixture.join("credentials/unopened.key"),
            br#"{"version":"v1","kind":"api-key","value":"synthetic-mailbox-only"}"#,
        );
        let operator_profile = GuestMailboxProfile::parse(&serde_json::to_vec(&json!({
            "version":1,"profile":"darwin_arm64_serial_mailbox","runtime_profile":format!("{base}/runtime.json"),
            "provider_profile":format!("{base}/provider.json"),"artifacts":format!("{base}/unopened-artifacts"),
            "certificate":format!("{base}/selected.pem"),"host_control_port":4312,"fixture_port":4313,
            "startup_lifetime_ms":25000,"call_lifetime_ms":1000})).unwrap()).unwrap();
        let operator = Arc::new(OperatorFiles::open_for_control(&operator_profile).unwrap());
        let selected = Arc::new(
            HeldMailboxCertificate::open(
                &format!("{base}/selected.pem"),
                &format!("{base}/attempts"),
                &key,
            )
            .unwrap(),
        );
        let certificate = Arc::new(BoundCertificate::open(selected, &request).unwrap());
        let held = Arc::new(Self::open(certificate, operator, request).unwrap());
        (fixture, held, call, key)
    }
}
