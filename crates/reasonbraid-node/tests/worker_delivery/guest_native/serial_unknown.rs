//! Actual dispatched Unknown source, not a constructor from uncertain labels.
use super::*;

#[tokio::test]
#[ignore = "actual original serial Node/VM/source held POST cancellation and Unknown consumed refusal; qualified default guest artifacts required"]
async fn bound_native_serial_unknown_source_cannot_advance() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() {
        Ok("serial-unknown") => native_exchange(Some("serial-unknown")).await,
        Err(_) => native_clock_arm(
            "serial_unknown::bound_native_serial_unknown_source_cannot_advance",
            "serial-unknown",
            false,
            ClockChild::Serial,
        ),
        Ok(_) => panic!("fixed serial Unknown native arm required"),
    }
}
