//! Original configured policy boundaries, no meter/unknown-to-known promotion.
use super::*;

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
