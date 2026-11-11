//! Original-derived bounded preparation DATA. No write, owner or use grant.
use super::{native, MailboxHostError, PreparedMailboxHostConsumer};
use crate::{MailboxStartupCallData, HOST_CONTROL_FRAME_BYTES};
use std::sync::atomic::Ordering;

fn encode(
    provider_profile: &str,
    fixture_port: u16,
    lifetime_ms: u64,
    call: &MailboxStartupCallData,
) -> Result<Vec<u8>, MailboxHostError> {
    crate::configuration_path::relative(provider_profile)
        .map_err(|_| MailboxHostError::StartupData)?;
    if fixture_port == 0
        || !(1..=30000).contains(&lifetime_ms)
        || provider_profile == call.work()
        || provider_profile.starts_with(&format!("{}/", call.work()))
        || call.work().starts_with(&format!("{provider_profile}/"))
    {
        return Err(MailboxHostError::StartupData);
    }
    let call = call.source_labels()?;
    let payload = serde_json::to_vec(&serde_json::json!({"protocol":5,"kind":"prepare_mailbox_source",
        "provider_profile":provider_profile,"fixture_port":fixture_port,"lifetime_ms":lifetime_ms,"call":call}))
        .map_err(|_|MailboxHostError::StartupData)?;
    if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
        return Err(MailboxHostError::StartupData);
    }
    let mut frame = Vec::with_capacity(payload.len() + 4);
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}
impl PreparedMailboxHostConsumer {
    /// Bounded DATA from the same original clock/profile/Call and first cut.
    /// This writes nothing and grants no work/lease/query/provider permission.
    /// A real sender must derive fresh DATA and enforce that original cut.
    pub async fn preparation_frame(&self) -> Result<Vec<u8>, MailboxHostError> {
        self.check_local().await?;
        if !self
            .credential
            .slot
            .consumer_clock_held
            .load(Ordering::Acquire)
        {
            return Err(MailboxHostError::CredentialInputsIncomplete);
        }
        let lifetime_ms = self.jobs.remaining_lifetime_ms().map_err(native)?;
        let received = &self.credential.inputs.request.received;
        let startup = &received
            .ready
            .input
            .clock
            .child
            .launch
            .channel
            .environment
            .sources
            .startup;
        let profile = startup.profile();
        let frame = encode(
            profile.provider_profile(),
            profile.fixture_port(),
            lifetime_ms,
            received.data(),
        )?;
        self.check_local().await?;
        self.jobs.check_clock().map_err(native)?;
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    fn call() -> Value {
        json!({"protocol":5,"kind":"guest_mailbox_call","scope_id":"actual_data_scope","sequence":1,
            "work":"target/source-frame/attempts/call-1","request_bytes":2097152,"output_tokens":2048,
            "request_sha256":"a".repeat(64),"input_sha256":"b".repeat(64)})
    }
    #[test]
    fn source_preparation_data_preserves_closed_call_labels_and_rejects_unvalidated_fields() {
        let original = call();
        let data: MailboxStartupCallData = serde_json::from_value(original.clone()).unwrap();
        let frame = encode("target/source-frame/provider.json", 4313, 30000, &data).unwrap();
        let size = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
        assert_eq!(size, frame.len() - 4);
        assert!(size <= HOST_CONTROL_FRAME_BYTES);
        let payload: Value = serde_json::from_slice(&frame[4..]).unwrap();
        assert_eq!(payload["call"], original);
        assert_eq!(payload.as_object().unwrap().len(), 6);
        assert_eq!(payload["protocol"], 5);
        assert_eq!(payload["kind"], "prepare_mailbox_source");
        assert_eq!(payload["lifetime_ms"], 30000);
        assert_eq!(payload["fixture_port"], 4313);
        for (profile, port, lifetime) in [
            ("/foreign/provider.json", 4313, 1000),
            (
                "target/source-frame/attempts/call-1/provider.json",
                4313,
                1000,
            ),
            ("target/source-frame/attempts", 4313, 1000),
            ("target/source-frame/provider.json", 0, 1000),
            ("target/source-frame/provider.json", 4313, 0),
            ("target/source-frame/provider.json", 4313, 30001),
        ] {
            assert!(encode(profile, port, lifetime, &data).is_err());
        }
        for (field, value) in [
            ("protocol", json!(4)),
            ("sequence", json!(9)),
            ("request_bytes", json!(0)),
            ("output_tokens", json!(2049)),
            ("scope_id", json!("invalid scope")),
            ("work", json!("target/../foreign")),
            ("input_sha256", json!("f".repeat(63))),
        ] {
            let mut changed = original.clone();
            changed[field] = value;
            let data: MailboxStartupCallData = serde_json::from_value(changed).unwrap();
            assert!(encode("target/source-frame/provider.json", 4313, 1000, &data).is_err());
        }
        let encoded: String = frame.iter().map(|byte| format!("{byte:02x}")).collect();
        println!("mailbox source preparation DATA hex={encoded}");
    }
}
