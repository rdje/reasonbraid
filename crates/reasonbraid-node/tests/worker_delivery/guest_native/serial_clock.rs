//! Actual serial original guest cut, not a shifted startup-local clock.
use super::*;

#[tokio::test]
#[ignore = "actual serial Node original guest cut/queued grant; calibrated Darwin VM runtime and qualified default image required"]
async fn bound_native_serial_original_guest_clock() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() {
        Ok("serial-guest-positive") => {
            native_preparation_case(false, Some(GuestClockArm::InCut), GuestBrokerRoute::Serial)
                .await
        }
        Ok("serial-guest-late") => {
            native_preparation_case(false, Some(GuestClockArm::Late), GuestBrokerRoute::Serial)
                .await
        }
        Err(_) => {
            for mode in ["serial-guest-positive", "serial-guest-late"] {
                native_clock_arm(
                    "serial_clock::bound_native_serial_original_guest_clock",
                    mode,
                    true,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial original guest clock arm required"),
    }
}
