//! Actual serial canonical policy refusal, shared original normalization checks.
use super::*;

#[tokio::test]
#[ignore = "actual serial capacity retirement and extra guest frames/fixed FIFO denial; qualified default artifacts required"]
async fn bound_native_serial_capacity_exhaustion() {
    let modes = ["serial-exhaustion-one", "serial-exhaustion-two"];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            let capacity = if mode == "serial-exhaustion-one" {
                1
            } else {
                2
            };
            super::serial::native_serial(
                capacity,
                capacity as usize,
                super::serial::SerialEnd::Observation,
            )
            .await;
            let root = reasonbraid_core::repository_root().unwrap();
            let bytes =
                std::fs::read(root.join(std::env::var("REASONBRAID_NATIVE_POLICY_FACTS").unwrap()))
                    .unwrap();
            assert!(bytes.len() <= 2048);
            let facts: Value = serde_json::from_slice(&bytes).unwrap();
            for field in [
                "serial_capacity",
                "retired",
                "call_entries",
                "staging_entries",
                "publish_entries",
                "first_frames",
                "first_responses",
            ] {
                assert_eq!(facts[field], capacity, "{mode}/{field}: {facts}");
            }
            assert_eq!(facts["exhaustion_entries"], 1, "{mode}: {facts}");
            assert!(facts["next_sequence"].is_null(), "{mode}: {facts}");
            for field in [
                "new_calls",
                "new_validations",
                "new_staging",
                "new_publications",
                "new_json_reads",
                "observer_errors",
                "main_exit",
            ] {
                assert_eq!(facts[field], 0, "{mode}/{field}: {facts}");
            }
            let frames = facts["additional_frames"].as_u64().unwrap();
            let responses = facts["fixed_refusals_written"].as_u64().unwrap();
            assert!((1..=16).contains(&frames), "{mode}: {facts}");
            assert!((1..=frames).contains(&responses), "{mode}: {facts}");
            let bytes = facts["fixed_write_bytes"].as_u64().unwrap();
            let refusal_bytes =
                b"RBOUT1 403 37\n{\"error\":\"source capacity exhausted\"}".len() as u64;
            assert!((refusal_bytes * responses..=refusal_bytes * frames).contains(&bytes));
            assert_eq!(facts["fixed_write_matches"], true, "{mode}: {facts}");
            assert_eq!(
                std::fs::read_to_string(
                    root.join(std::env::var("REASONBRAID_NATIVE_VM_MARKER").unwrap())
                )
                .unwrap(),
                "original-vm-entry\n"
            );
            println!("actual serial capacity exhaustion {mode}: {facts}; complete FIFO denial is not guest receipt or outer-goal proof");
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_policy::bound_native_serial_capacity_exhaustion",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial capacity exhaustion arm required"),
    }
}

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
