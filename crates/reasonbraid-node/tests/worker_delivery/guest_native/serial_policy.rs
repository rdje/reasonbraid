//! Actual serial canonical policy refusal, shared original normalization checks.
use super::*;

#[tokio::test]
#[ignore = "actual original serial VM canonical request/output ceilings before Call/source; qualified default guest artifacts required"]
async fn bound_native_serial_canonical_caps() {
    let modes = ["serial-cap-request", "serial-cap-output"];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            native_exchange(Some(&mode)).await;
            super::policy::check_caps_facts(mode.strip_prefix("serial-").unwrap());
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_policy::bound_native_serial_canonical_caps",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial canonical cap arm required"),
    }
}

#[tokio::test]
#[ignore = "actual serial selected-profile positive and fixed endpoint/model refusal; qualified serial-completion artifacts required"]
async fn bound_native_serial_model_endpoint_policy() {
    let modes = [
        "serial-selection-positive",
        "serial-selection-model",
        "serial-selection-endpoint",
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            native_exchange(Some(&mode)).await;
            super::policy::check_selection_facts(mode.strip_prefix("serial-").unwrap());
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_policy::bound_native_serial_model_endpoint_policy",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial endpoint/model policy arm required"),
    }
}
