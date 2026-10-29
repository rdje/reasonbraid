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

#[tokio::test]
#[ignore = "actual serial Call/source input churn before source runtime/key; calibrated TLS and qualified completion image required"]
async fn bound_native_serial_source_input_preparation() {
    let modes = [
        "serial-input-custody-positive",
        "serial-input-custody-profile",
        "serial-input-custody-body",
        "serial-input-custody-ca",
        "serial-input-custody-mode",
        "serial-input-custody-version",
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            native_exchange(Some(&mode)).await;
            super::custody::check_source_input_facts(mode.strip_prefix("serial-").unwrap());
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_custody::bound_native_serial_source_input_preparation",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial opened source input arm required"),
    }
}

#[tokio::test]
#[ignore = "actual serial Ready source paused across queued Dispatch and input churn; calibrated TLS/completion image required"]
async fn bound_native_serial_source_queued_input_custody() {
    let modes = [
        "serial-queued-custody-positive",
        "serial-queued-custody-profile",
        "serial-queued-custody-body",
        "serial-queued-custody-ca",
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            native_exchange(Some(&mode)).await;
            super::custody::check_queued_input_facts(mode.strip_prefix("serial-").unwrap());
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_custody::bound_native_serial_source_queued_input_custody",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial queued source input arm required"),
    }
}

#[tokio::test]
#[ignore = "actual serial source Ready/work identity and mode churn; calibrated TLS/completion image required"]
async fn bound_native_serial_source_work_custody() {
    let modes = [
        "serial-work-custody-positive",
        "serial-work-custody-replaced",
        "serial-work-custody-mode",
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => native_exchange(Some(&mode)).await,
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_custody::bound_native_serial_source_work_custody",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial source work custody arm required"),
    }
}

#[tokio::test]
#[ignore = "actual source-work exchange Ready timeout and original guest/TLS cleanup; fixed labeled preparation latency/default image required"]
async fn bound_native_serial_source_readiness_failure_custody() {
    let modes = [
        "serial-work-custody-ready-timeout",
        "serial-work-custody-unexpected-ready-timeout",
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => native_exchange(Some(&mode)).await,
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_custody::bound_native_serial_source_readiness_failure_custody",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed source-work Ready timeout arm required"),
    }
}
