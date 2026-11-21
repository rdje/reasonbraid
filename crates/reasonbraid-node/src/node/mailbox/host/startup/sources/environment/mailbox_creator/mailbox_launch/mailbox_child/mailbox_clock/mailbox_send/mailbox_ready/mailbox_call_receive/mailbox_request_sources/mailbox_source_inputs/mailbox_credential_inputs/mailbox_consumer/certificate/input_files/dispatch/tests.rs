//! Terminal claim/error/resource controls only; no original consumer or grant.
use super::super::super::super::super::{
    mailbox_credential_cell::CredentialCell, mailbox_credential_file::HeldMailboxCredential,
    WorkerSources,
};
use super::*;
use crate::node::host_admission::{
    MailboxChannel, MailboxSourceEndpoint, MailboxSourceEnvironment,
};
use crate::NodeChannel;
use reasonbraid_core::{
    fixture::Fixture, AgentRoleId, AuthorizationRecordId, MailboxCommandId, NodeId, TenantId,
};
use serde_json::json;
use std::time::{Duration, Instant};

fn physical() -> (
    Fixture,
    Arc<BoundInputs>,
    Arc<CredentialCell>,
    Arc<MailboxSourceJobs>,
    Arc<MailboxChannel>,
) {
    let (fixture, inputs, call, path) = BoundInputs::source_preparation_for_control();
    let cut = Instant::now() + Duration::from_secs(20);
    let root = reasonbraid_core::repository_root().unwrap();
    let raw = std::fs::read(
        root.join(call["work"].as_str().unwrap())
            .join("request.json"),
    )
    .unwrap();
    let key = Arc::new(CredentialCell::new());
    key.store(HeldMailboxCredential::open(&path, "v1", &raw, cut).unwrap())
        .unwrap();
    let files = Arc::new(WorkerSources::open_consumer(cut).unwrap());
    let env = Arc::new(MailboxSourceEnvironment::open(cut).unwrap());
    let (endpoint, pair) = MailboxSourceEndpoint::physical_for_control(cut).unwrap();
    let jobs =
        MailboxSourceJobs::prepare(env.prepare_builder().unwrap(), endpoint, files, key.clone())
            .unwrap();
    (fixture, inputs, key, jobs, pair)
}
fn inputs(physical: Arc<BoundInputs>, ready: bool) -> InputFilesSlot {
    let slot = InputFilesSlot {
        resource: OnceLock::new(),
        dispatch: OnceLock::new(),
        completed: OnceLock::new(),
        worker: OnceLock::new(),
        held: AtomicBool::new(true),
        ready_held: AtomicBool::new(ready),
    };
    slot.resource.set(physical).ok().unwrap();
    slot
}
fn metadata(result: serde_json::Value) -> Arc<MailboxWireMetadata> {
    Arc::new(
        MailboxWireMetadata::from_json_slice(
            &serde_json::to_vec(&json!({"channel_version":9,"result":result})).unwrap(),
        )
        .unwrap(),
    )
}
#[test]
fn mailbox_source_dispatch_claim_survives_alias_loss_once_and_releases_actual_jobs_without_cycle() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (_fixture, physical, key, jobs, _pair) = physical();
        // This is only an input-slot state control, not a fabricated original
        // PreparedMailboxHostConsumer or received Ready.
        let inputs = inputs(physical, false);
        assert!(matches!(
            inputs.claim_dispatch(&jobs),
            Err(MailboxHostError::SourceDispatchIncomplete)
        ));
        assert!(inputs.dispatch.get().is_none());
        inputs.ready_held.store(true, Ordering::Release);
        let claim = inputs.claim_dispatch(&jobs).unwrap();
        assert!(!claim.published.load(Ordering::Acquire));
        assert!(matches!(
            inputs.claim_dispatch(&jobs),
            Err(MailboxHostError::SourceDispatchClaimed)
        ));
        let weak = Arc::downgrade(&jobs);
        drop((claim, jobs)); // Canceled caller; actual input slot retains incomplete claim/jobs.
        let recovered = inputs.dispatch.get().unwrap();
        assert!(Arc::ptr_eq(&weak.upgrade().unwrap(), &recovered.jobs));
        assert!(recovered.metadata.get().is_none() && recovered.pin.get().is_none());
        recovered.jobs.cleanup().await.unwrap();
        assert!(recovered.jobs.cleanup_joined());
        key.close().unwrap();
        drop(inputs);
        assert!(
            weak.upgrade().is_none(),
            "no reverse input/claim/job ownership cycle"
        );
    });
}
#[test]
fn mailbox_source_dispatch_claim_rejects_actual_foreign_jobs_and_keeps_first_refusal_through_cleanup(
) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (_a, physical_a, key_a, jobs_a, _pair_a) = physical();
        let (_b, physical_b, key_b, jobs_b, _pair_b) = physical();
        let inputs_a = inputs(physical_a, true);
        let inputs_b = inputs(physical_b, true);
        let claim_a = inputs_a.claim_dispatch(&jobs_a).unwrap();
        let claim_b = inputs_b.claim_dispatch(&jobs_b).unwrap();
        inputs_a.check_dispatch_slot(&claim_a, &jobs_a).unwrap();
        assert!(matches!(
            inputs_a.check_dispatch_slot(&claim_a, &jobs_b),
            Err(MailboxHostError::ForeignOriginal)
        ));
        assert!(matches!(
            inputs_a.check_dispatch_slot(&claim_b, &jobs_a),
            Err(MailboxHostError::ForeignOriginal)
        ));
        claim_a
            .metadata
            .set(metadata(json!({"kind":"not_found"})))
            .ok()
            .unwrap();
        let first_returned = claim_a.fail(claim_a.check_metadata().unwrap_err());
        let first = claim_a.first().unwrap();
        assert!(matches!(&*first, MailboxHostError::SourceDispatchRefused));
        let later = claim_a.fail(MailboxHostError::Expired);
        for returned in [&first_returned, &later] {
            let MailboxHostError::SourceDispatchFailed(cause) = returned else {
                panic!("actual retained wrapper required");
            };
            assert!(Arc::ptr_eq(cause, &first));
            assert!(std::error::Error::source(returned)
                .unwrap()
                .is::<MailboxHostError>());
        }
        let native = jobs_a.process().first_error().unwrap();
        let root_cause = native
            .get_ref()
            .unwrap()
            .downcast_ref::<Arc<MailboxHostError>>()
            .unwrap();
        assert!(Arc::ptr_eq(root_cause, &first));
        assert!(jobs_a.cleanup().await.is_err() && jobs_a.cleanup_joined());
        assert!(Arc::ptr_eq(&first, &claim_a.first().unwrap()));
        assert!(Arc::ptr_eq(
            &native,
            &jobs_a.process().first_error().unwrap()
        ));
        assert!(matches!(
            inputs_a.claim_dispatch(&jobs_a),
            Err(MailboxHostError::SourceDispatchClaimed)
        ));
        jobs_b.cleanup().await.unwrap();
        key_a.close().unwrap();
        key_b.close().unwrap();
    });
}
#[test]
fn mailbox_source_dispatch_copied_start_metadata_and_current_pin_cannot_create_native_ready_or_use()
{
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (_fixture, physical, key, jobs, _pair) = physical();
        let inputs = inputs(physical, true);
        let claim = inputs.claim_dispatch(&jobs).unwrap();
        let node = NodeId::new(); let tenant = TenantId::new(); let role = AgentRoleId::new();
        let command = MailboxCommandId::new();
        let data = metadata(json!({"kind":"start_checked","command_id":command,
            "tenant_id":tenant,"recipient_role":role,"node_id":node,"lease_epoch":7,
            "checked_at":"2030-01-01T00:00:00Z","handle_authorization_id":AuthorizationRecordId::new(),
            "send_authorization_id":AuthorizationRecordId::new()}));
        // Explicitly copied untrusted DATA, never an actual server exchange.
        claim.metadata.set(Arc::new((*data).clone())).ok().unwrap();
        claim.check_metadata().unwrap();
        let channel = NodeChannel::for_enrollment("http://127.0.0.1:1", node.to_string());
        channel.install_mailbox_lease_for_test("controlled-private-source-claim-token".into(),7);
        let capture = channel.prepare_mailbox_exchange(MailboxWireOperation::CheckStart {command_id:command},tenant,role).unwrap();
        let pin = Arc::new(capture.lease_pin()); pin.check_current().unwrap();
        claim.pin.set(pin.clone()).ok().unwrap();
        let error = claim.jobs.start_dispatch(pin).unwrap_err();
        assert_eq!(error.kind(),std::io::ErrorKind::WouldBlock);
        // Inspect/cache an already retained native cause without stopping key
        // admission. Only the actual failed publication requests coordinated stop.
        claim.remember(native(error.clone()));
        key.check().unwrap();
        claim.fail(MailboxHostError::ForeignOriginal);
        assert!(!claim.published.load(Ordering::Acquire));
        assert!(!jobs.process().dispatch_written());
        assert!(jobs.cleanup().await.is_err() && jobs.cleanup_joined());
        assert!(Arc::ptr_eq(&error,&jobs.process().first_error().unwrap()));
        assert!(matches!(jobs.process().joined_status(),Some(None))); // No actual Child ever launched.
        key.close().unwrap();
    });
}
