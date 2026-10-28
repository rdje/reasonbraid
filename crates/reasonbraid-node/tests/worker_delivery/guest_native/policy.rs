//! Original configured policy boundaries, no meter/unknown-to-known promotion.
use super::*;

#[tokio::test]
#[ignore = "actual completed original VM/source/TLS plus extra guest frames/fixed refusal with no second Call/provider work; native runtime required"]
async fn bound_guest_native_one_call_exhaustion() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if mode == "exhaustion" => {
            native_exchange(Some(&mode)).await;
            let root = reasonbraid_core::repository_root().unwrap();
            let bytes =
                std::fs::read(root.join(std::env::var("REASONBRAID_NATIVE_POLICY_FACTS").unwrap()))
                    .unwrap();
            assert!(bytes.len() <= 1024);
            let facts: Value = serde_json::from_slice(&bytes).unwrap();
            for field in [
                "maximum_calls",
                "call_entries",
                "staging_entries",
                "publish_entries",
                "exhaustion_entries",
                "first_frames",
                "first_responses",
            ] {
                assert_eq!(facts[field], 1, "{field}: {facts}");
            }
            for field in [
                "new_calls",
                "new_validations",
                "new_staging",
                "new_publications",
                "cap_refusals",
                "typed_refusals",
                "endpoint_refusals",
                "observer_errors",
                "main_exit",
            ] {
                assert_eq!(facts[field], 0, "{field}: {facts}");
            }
            let frames = facts["additional_frames"].as_u64().unwrap();
            let responses = facts["fixed_refusals_written"].as_u64().unwrap();
            assert!(
                (1..=16).contains(&frames),
                "actual later frame required: {facts}"
            );
            assert!(
                (1..=frames).contains(&responses),
                "actual complete fixed FIFO refusal required: {facts}"
            );
            assert_eq!(
                std::fs::read_to_string(
                    root.join(std::env::var("REASONBRAID_NATIVE_VM_MARKER").unwrap())
                )
                .unwrap(),
                "original-vm-entry\n"
            );
            println!("actual original one-call exhaustion: {facts}; complete fixed FIFO write, not guest receipt or outer-goal proof");
        }
        Err(_) => native_clock_arm(
            "policy::bound_guest_native_one_call_exhaustion",
            "exhaustion",
            false,
            ClockChild::Guest,
        ),
        Ok(_) => panic!("fixed original one-call exhaustion arm required"),
    }
}

#[tokio::test]
#[ignore = "actual original endpoint/model refusal before source/provider work, with valid native VM/TLS positive required"]
async fn bound_guest_native_model_endpoint_policy() {
    let modes = [
        "selection-positive",
        "selection-model",
        "selection-endpoint",
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            native_exchange(Some(&mode)).await;
            let root = reasonbraid_core::repository_root().unwrap();
            let bytes =
                std::fs::read(root.join(std::env::var("REASONBRAID_NATIVE_POLICY_FACTS").unwrap()))
                    .unwrap();
            assert!(bytes.len() <= 1024);
            let facts: Value = serde_json::from_slice(&bytes).unwrap();
            let positive = mode == "selection-positive";
            let endpoint = mode == "selection-endpoint";
            assert_eq!(facts["observer_errors"], 0, "{mode}: {facts}");
            assert_eq!(facts["main_exit"], u64::from(!positive), "{mode}: {facts}");
            assert_eq!(
                facts["guest_entries"],
                u64::from(!endpoint),
                "{mode}: {facts}"
            );
            assert_eq!(
                facts["call_entries"],
                u64::from(!endpoint),
                "{mode}: {facts}"
            );
            assert_eq!(
                facts["endpoint_refusals"],
                u64::from(endpoint),
                "{mode}: {facts}"
            );
            assert_eq!(facts["cap_refusals"], 0, "{mode}: {facts}");
            for field in ["staging_entries", "publish_entries"] {
                assert_eq!(facts[field], u64::from(positive), "{mode}: {facts}");
            }
            let model = mode == "selection-model";
            assert_eq!(facts["typed_refusals"], u64::from(model), "{mode}: {facts}");
            assert_eq!(
                facts["model_mismatches"],
                u64::from(model),
                "{mode}: {facts}"
            );
            if positive {
                assert!(
                    facts["validated_requests"].as_u64().unwrap() > 0,
                    "{mode}: {facts}"
                );
            } else {
                assert_eq!(
                    facts["validation_attempts"],
                    u64::from(model),
                    "{mode}: {facts}"
                );
                assert_eq!(facts["validated_requests"], 0, "{mode}: {facts}");
            }
            let marker = root.join(std::env::var("REASONBRAID_NATIVE_VM_MARKER").unwrap());
            if endpoint {
                assert!(
                    !marker.try_exists().unwrap(),
                    "fixed endpoint refusal precedes VM entry"
                );
            } else {
                assert_eq!(
                    std::fs::read_to_string(marker).unwrap(),
                    "original-vm-entry\n"
                );
            }
            println!("actual original endpoint/model policy {mode}: {facts}");
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "policy::bound_guest_native_model_endpoint_policy",
                    mode,
                    false,
                    ClockChild::Guest,
                );
            }
        }
        Ok(_) => panic!("fixed original endpoint/model arm required"),
    }
}

#[tokio::test]
#[ignore = "actual original VM canonical request/output ceilings before Call, with valid native source/TLS positive required"]
async fn bound_guest_native_canonical_caps() {
    let modes = ["cap-positive", "cap-request", "cap-output"];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            native_exchange(Some(&mode)).await;
            let root = reasonbraid_core::repository_root().unwrap();
            let bytes =
                std::fs::read(root.join(std::env::var("REASONBRAID_NATIVE_POLICY_FACTS").unwrap()))
                    .unwrap();
            assert!(bytes.len() <= 1024);
            let facts: Value = serde_json::from_slice(&bytes).unwrap();
            let positive = mode == "cap-positive";
            assert_eq!(facts["call_entries"], 1, "{mode}: {facts}");
            assert!(
                facts["validated_requests"].as_u64().unwrap() > 0,
                "{mode}: {facts}"
            );
            assert_eq!(facts["output_tokens"], 2048, "{mode}: {facts}");
            for field in ["staging_entries", "publish_entries"] {
                assert_eq!(facts[field], u64::from(positive), "{mode}: {facts}");
            }
            assert_eq!(
                facts["cap_refusals"],
                u64::from(!positive),
                "{mode}: {facts}"
            );
            assert_eq!(facts["main_exit"], u64::from(!positive), "{mode}: {facts}");
            if mode == "cap-request" {
                assert_eq!(facts["maximum_request_bytes"], 1);
                assert!(facts["request_bytes"].as_u64().unwrap() > 1);
            } else if mode == "cap-output" {
                assert_eq!(facts["maximum_output_tokens"], 2047);
            }
            let marker = std::fs::read_to_string(
                root.join(std::env::var("REASONBRAID_NATIVE_VM_MARKER").unwrap()),
            )
            .unwrap();
            assert_eq!(
                marker, "original-vm-entry\n",
                "actual VM reached canonical request policy"
            );
            println!("actual original canonical cap {mode}: {facts}");
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "policy::bound_guest_native_canonical_caps",
                    mode,
                    false,
                    ClockChild::Guest,
                );
            }
        }
        Ok(_) => panic!("fixed original canonical cap arm required"),
    }
}
