//! Actual original serial inputs remain protected after queued execution grant.
use super::*;

#[tokio::test]
#[ignore = "actual serial Ready/queued execution and protected input churn; calibrated native runtime/default image required"]
async fn bound_native_serial_execution_input_custody() {
    let modes = [
        "serial-execution-custody-positive",
        "serial-execution-custody-runtime",
        "serial-execution-custody-provider",
        "serial-execution-custody-ca",
        "serial-execution-custody-mode",
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            let original = mode.strip_prefix("serial-").unwrap();
            super::authority::execution_case(original, GuestBrokerRoute::Serial).await;
            super::custody::check_execution_input_facts(original);
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_custody::bound_native_serial_execution_input_custody",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial execution input custody arm required"),
    }
}
