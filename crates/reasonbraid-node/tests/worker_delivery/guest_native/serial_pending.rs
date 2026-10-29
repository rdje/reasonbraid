//! Labeled cleanup faults around actual original serial VM/source owners.
use super::*;

#[tokio::test]
#[ignore = "actual serial Node/VM/source pending cleanup with injected refusal/interruption; qualified default guest artifacts required"]
async fn bound_native_serial_pending_cleanup_retains_channels() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() {
        Ok("serial-pending-fault") => native_exchange(Some("serial-pending-fault")).await,
        Err(_) => native_clock_arm(
            "serial_pending::bound_native_serial_pending_cleanup_retains_channels",
            "serial-pending-fault",
            false,
            ClockChild::Serial,
        ),
        Ok(_) => panic!("fixed serial pending-cleanup native arm required"),
    }
}
