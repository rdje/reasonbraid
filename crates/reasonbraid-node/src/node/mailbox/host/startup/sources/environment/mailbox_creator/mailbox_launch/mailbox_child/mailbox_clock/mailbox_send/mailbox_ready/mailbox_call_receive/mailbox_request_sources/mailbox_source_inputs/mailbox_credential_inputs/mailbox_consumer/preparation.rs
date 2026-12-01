//! Original preparation DATA and fixed once sender; no source-use grant.
use super::{
    native, BoundInputs, MailboxHostError, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs,
};
use crate::node::mailbox::host::startup::StartupProfile;
use crate::{MailboxStartupCallData, HOST_CONTROL_FRAME_BYTES};
use std::io;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Original terminal guards and immutable labels for the native writer.
pub(in super::super) struct PreparationData {
    provider_profile: String,
    family: PreparationFamily,
    call: serde_json::Value,
}

enum PreparationFamily {
    Fixture(u16),
    System(Arc<BoundInputs>),
}

impl PreparationData {
    #[cfg(test)]
    pub(in super::super) fn capture(
        provider_profile: &str,
        fixture_port: u16,
        call: &MailboxStartupCallData,
    ) -> Result<Self, MailboxHostError> {
        Self::with_family(
            provider_profile,
            PreparationFamily::Fixture(fixture_port),
            call,
        )
    }

    fn capture_original(
        credential: &PreparedMailboxHostCredentialInputs,
    ) -> Result<Self, MailboxHostError> {
        let received = &credential.inputs.request.received;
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
        let profile = startup
            .startup
            .profile
            .get()
            .ok_or(MailboxHostError::StartupIncomplete)?;
        match profile {
            StartupProfile::Fixture(held) => Self::with_family(
                held.profile().provider_profile(),
                PreparationFamily::Fixture(held.profile().fixture_port()),
                received.data(),
            ),
            StartupProfile::System(held) => Self::with_family(
                held.profile().provider_profile(),
                PreparationFamily::System(credential.held_system_input_files()?.clone()),
                received.data(),
            ),
        }
    }

    fn with_family(
        provider_profile: &str,
        family: PreparationFamily,
        call: &MailboxStartupCallData,
    ) -> Result<Self, MailboxHostError> {
        crate::configuration_path::relative(provider_profile)
            .map_err(|_| MailboxHostError::StartupData)?;
        if matches!(family, PreparationFamily::Fixture(0))
            || provider_profile == call.work()
            || provider_profile.starts_with(&format!("{}/", call.work()))
            || call.work().starts_with(&format!("{provider_profile}/"))
        {
            return Err(MailboxHostError::StartupData);
        }
        Ok(Self {
            provider_profile: provider_profile.into(),
            family,
            call: call.source_labels()?,
        })
    }

    pub(in super::super) fn check_system_files(&self) -> io::Result<()> {
        match &self.family {
            PreparationFamily::Fixture(_) => Ok(()),
            PreparationFamily::System(files) => files.check().map_err(|error| match error {
                MailboxHostError::Source(cause) => cause,
                other => io::Error::other(other),
            }),
        }
    }

    pub(in super::super) fn frame(&self, lifetime_ms: u64) -> Result<Vec<u8>, MailboxHostError> {
        let fixture_port = match &self.family {
            PreparationFamily::Fixture(port) => Some(*port),
            PreparationFamily::System(_) => None,
        };
        encode_frame(
            &self.provider_profile,
            fixture_port,
            &self.call,
            lifetime_ms,
        )
    }
}

fn encode_frame(
    provider_profile: &str,
    fixture_port: Option<u16>,
    call: &serde_json::Value,
    lifetime_ms: u64,
) -> Result<Vec<u8>, MailboxHostError> {
    if !(1..=30000).contains(&lifetime_ms) {
        return Err(MailboxHostError::StartupData);
    }
    let kind = if fixture_port.is_some() {
        "prepare_mailbox_source"
    } else {
        "prepare_mailbox_source_system"
    };
    let mut labels = serde_json::json!({
        "protocol": 5,
        "kind": kind,
        "provider_profile": provider_profile,
        "lifetime_ms": lifetime_ms,
        "call": call,
    });
    if let Some(port) = fixture_port {
        labels["fixture_port"] = port.into();
    }
    let payload = serde_json::to_vec(&labels).map_err(|_| MailboxHostError::StartupData)?;
    if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
        return Err(MailboxHostError::StartupData);
    }
    let mut frame = Vec::with_capacity(payload.len() + 4);
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

#[cfg(test)]
fn encode(
    profile: &str,
    port: u16,
    lifetime: u64,
    call: &MailboxStartupCallData,
) -> Result<Vec<u8>, MailboxHostError> {
    PreparationData::capture(profile, port, call)?.frame(lifetime)
}
impl PreparedMailboxHostConsumer {
    /// Send freshly derived original preparation once. Claim before SQL waits;
    /// cancellation retains actual native jobs and never reissues this stage.
    /// This prepares no leases, Ready, source-use grant or provider dispatch.
    pub async fn send_preparation(&self) -> Result<(), MailboxHostError> {
        let child = &self
            .credential
            .inputs
            .request
            .received
            .ready
            .input
            .clock
            .child;
        let startup = &child.launch.channel.environment.sources.startup;
        let claim = {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::open(&child.slot)?;
            super::check_started(&self.credential, &self.jobs)?;
            if !self
                .credential
                .slot
                .consumer_clock_held
                .load(Ordering::Acquire)
            {
                return Err(MailboxHostError::CredentialInputsIncomplete);
            }
            self.jobs.claim_preparation().map_err(native)?
        };
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::open(&child.slot)?;
            super::check_started(&self.credential, &self.jobs)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            let data = PreparationData::capture_original(&self.credential)?;
            claim.start(data).map_err(native)?;
        }
        self.jobs.wait_preparation().await.map_err(native)?;
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::open(&child.slot)?;
            super::check_started(&self.credential, &self.jobs)?;
            self.jobs.check_preparation().map_err(native)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            super::super::current(self.monotonic_deadline())?;
            self.credential
                .slot
                .consumer_preparation_held
                .store(true, Ordering::Release);
        }
        Ok(())
    }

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
        let frame = PreparationData::capture_original(&self.credential)?.frame(lifetime_ms)?;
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
    fn system_source_preparation_frame_has_exact_call_profile_and_no_fixture_port() {
        let call = call();
        let profile = "target/source-frame/provider.json";
        for lifetime in [1, 1500, 30000] {
            let frame = encode_frame(profile, None, &call, lifetime).unwrap();
            let size = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
            assert_eq!(size, frame.len() - 4);
            assert!(size <= HOST_CONTROL_FRAME_BYTES);
            let payload: Value = serde_json::from_slice(&frame[4..]).unwrap();
            assert_eq!(
                payload,
                json!({
                    "protocol": 5,
                    "kind": "prepare_mailbox_source_system",
                    "provider_profile": profile,
                    "lifetime_ms": lifetime,
                    "call": call,
                }),
            );
        }
        for lifetime in [0, 30001] {
            assert!(encode_frame(profile, None, &call, lifetime).is_err());
        }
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
