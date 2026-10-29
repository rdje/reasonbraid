//! Actual post-VM broker process exit and native consumed EPIPE, no fake owner.
use super::*;
use reasonbraid_node::{GuestSourceCall, HostGuestWorker};

#[tokio::test]
#[ignore = "actual serial Node/VM/source/TLS with labeled broker exit after VM cleanup; qualified serial-completion artifacts required"]
async fn bound_native_serial_consumed_transport_failure() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() {
        Ok("serial-transport") => {
            super::serial::native_serial(2, 1, super::serial::SerialEnd::BrokenControl).await;
        }
        Err(_) => native_clock_arm(
            "serial_transport::bound_native_serial_consumed_transport_failure",
            "serial-transport",
            false,
            ClockChild::Serial,
        ),
        Ok(_) => panic!("fixed serial transport native arm required"),
    }
}

pub(super) fn refuse_consumed(
    root: &Path,
    worker: &HostGuestWorker,
    source: &mut GuestSourceCall<'_>,
) {
    observe_owned_child_exit(
        original_clock_child_pid(root),
        Instant::now() + Duration::from_secs(8),
    );
    // The original Node still owns this unreaped Child; its PID cannot recycle.
    // Read-only observation grants no signal/wait or source-success authority.
    let path = root.join(std::env::var("REASONBRAID_NATIVE_TRANSPORT_FACTS").unwrap());
    let facts: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    for key in [
        "actual_vm_returned",
        "direct_child_reaped",
        "group_signals_confirmed",
        "output_complete",
        "input_reverified",
        "original_deadline_applied",
    ] {
        assert_eq!(facts[key], true, "actual pre-exit VM lifecycle {key}");
    }
    assert_eq!(facts["child_exit"], 0);
    assert_eq!(facts["injected_broker_exit"], 97);
    let original = match source.custody() {
        GuestSourceCallCustody::FactRecorded { owner, prior: None } => std::ptr::from_ref(&**owner),
        _ => panic!("actual known original source required"),
    };
    assert_eq!(
        source.publish_source_consumed(),
        GuestSourceCallPhase::SourceConsumptionFailed
    );
    let error = source.source_consumption_error().unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
    assert_eq!(
        error.raw_os_error(),
        Some(rustix::io::Errno::PIPE.raw_os_error())
    );
    let first_error = std::ptr::from_ref(error);
    assert_eq!(
        source.publish_source_consumed(),
        GuestSourceCallPhase::SourceConsumptionFailed
    );
    assert!(std::ptr::eq(
        source.source_consumption_error().unwrap(),
        first_error
    ));
    match source.custody() {
        GuestSourceCallCustody::FactRecorded { owner, prior: None } => {
            assert!(std::ptr::eq(&**owner, original));
            assert!(matches!(
                owner.resolved_fact().unwrap().event,
                HostCallEvent::Completed { .. }
            ));
        }
        _ => panic!("native publication failure replaced actual source custody"),
    }
    assert_eq!(worker.received_broker_call().unwrap().sequence(), 1);
    assert!(worker.received_execution_observation().is_none());
    assert!(worker.receive_serial_event().is_err());
    println!("actual known source after real VM cleanup/broker exit97: native consumed EPIPE, same original source/first error, no retry/advance/final");
}

pub(super) fn transfer_failed_source(source: GuestSourceCall<'_>) {
    let original = match source.custody() {
        GuestSourceCallCustody::FactRecorded { owner, prior: None } => std::ptr::from_ref(&**owner),
        _ => panic!("original source custody before transfer required"),
    };
    match source.into_custody() {
        GuestSourceCallCustody::SourceConsumptionFailed {
            error,
            owner,
            prior: None,
        } => {
            assert!(std::ptr::eq(&*owner, original));
            assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
            assert_eq!(
                error.raw_os_error(),
                Some(rustix::io::Errno::PIPE.raw_os_error())
            );
            assert!(owner.exit_status().unwrap().success() && owner.completion().is_some());
            assert!(matches!(
                owner.resolved_fact().unwrap().event,
                HostCallEvent::Completed { .. }
            ));
        }
        _ => panic!("original consumed failure/source/error transfer required"),
    }
}
