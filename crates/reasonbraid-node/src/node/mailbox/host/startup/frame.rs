//! Finite original-bound startup labels; no channel receipt or launch authority.
use super::PreparedMailboxHostStartup;
use crate::{
    encode_mailbox_input_frames, MailboxHostError, GUEST_MAILBOX_PROFILE, HOST_CONTROL_FRAME_BYTES,
};
use serde::Deserialize;
use std::time::Instant;
mod mailbox_call_wire;
pub use mailbox_call_wire::MailboxStartupCallData;

/// Closed readiness DATA. A matching scope proves neither a receive nor source
/// provenance; the actual original channel/lifecycle must establish those.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailboxStartupReadyData {
    protocol: u8,
    kind: ReadyKind,
    scope_id: String,
}

#[derive(Deserialize)]
enum ReadyKind {
    #[serde(rename = "guest_mailbox_ready")]
    Mailbox,
}

impl MailboxStartupReadyData {
    pub fn scope_id(&self) -> &str {
        &self.scope_id
    }
}

impl std::fmt::Debug for MailboxStartupReadyData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxStartupReadyData { untrusted labels; no receive proof }")
    }
}

impl PreparedMailboxHostStartup {
    /// Copy bounded preparation DATA from the retained original; write nothing.
    /// Remaining whole milliseconds come from the first cut, never a new clock.
    /// An actual sender must derive fresh data and enforce that same cut through
    /// its send/receive and native cleanup; this frame grants no launch permit.
    pub async fn preparation_frame(&self) -> Result<Vec<u8>, MailboxHostError> {
        self.check_local().await?;
        let remaining = self
            .monotonic_deadline()
            .saturating_duration_since(Instant::now());
        let lifetime_ms =
            u64::try_from(remaining.as_millis()).map_err(|_| MailboxHostError::Expired)?;
        if lifetime_ms == 0 {
            return Err(MailboxHostError::Expired);
        }
        let profile = self.profile();
        let call_lifetime_ms = u64::try_from(profile.call_lifetime().as_millis())
            .map_err(|_| MailboxHostError::StartupData)?
            .min(lifetime_ms);
        let payload = serde_json::to_vec(&serde_json::json!({
            "protocol":5,"kind":"prepare_mailbox","profile":GUEST_MAILBOX_PROFILE,
            "scope_id":self.host.context.scope,
            "runtime_profile":profile.runtime_profile(),"artifacts":profile.artifacts(),
            "provider_profile":profile.provider_profile(),"certificate":profile.certificate(),
            "host_control_port":profile.host_control_port(),"fixture_port":profile.fixture_port(),
            "startup_lifetime_ms":lifetime_ms,"call_lifetime_ms":call_lifetime_ms,
        }))
        .map_err(|_| MailboxHostError::StartupData)?;
        if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(MailboxHostError::StartupData);
        }
        let mut frame = Vec::with_capacity(payload.len() + 4);
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&payload);
        self.check_local().await?;
        Ok(frame)
    }

    /// Encode the exact original run under its retained scope. This does not
    /// send a channel, claim delivery or authenticate a worker/Ready/Call.
    pub async fn input_frames(&self) -> Result<Vec<Vec<u8>>, MailboxHostError> {
        self.check_local().await?;
        let frames = encode_mailbox_input_frames(
            &self.host.context.scope,
            self.host.context.run.encoded_payload(),
        )
        .map_err(|_| MailboxHostError::StartupData)?;
        self.check_local().await?;
        Ok(frames)
    }

    /// Parse only one already bounded JSON payload, excluding its length prefix.
    /// No actual receive or once-only readiness transition occurs here.
    pub async fn parse_readiness(
        &self,
        payload: &[u8],
    ) -> Result<MailboxStartupReadyData, MailboxHostError> {
        self.check_local().await?;
        if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(MailboxHostError::StartupData);
        }
        let ready: MailboxStartupReadyData =
            serde_json::from_slice(payload).map_err(|_| MailboxHostError::StartupData)?;
        let ReadyKind::Mailbox = ready.kind;
        if ready.protocol != 5 || ready.scope_id != self.host.context.scope {
            return Err(MailboxHostError::StartupData);
        }
        self.check_local().await?;
        Ok(ready)
    }
}

#[cfg(test)]
pub(super) async fn assert_startup_wire(
    startup: &PreparedMailboxHostStartup,
    fixture: &reasonbraid_core::fixture::Fixture,
    writer: &sqlx::SqlitePool,
) {
    mailbox_call_wire::assert_original_call_wire(startup, fixture, writer).await;
    use sha2::{Digest, Sha256};
    use std::process::{Command, Stdio};
    let cut = startup.monotonic_deadline();
    let first = startup.preparation_frame().await.unwrap();
    let prefix = u32::from_be_bytes(first[..4].try_into().unwrap()) as usize;
    assert_eq!(prefix, first.len() - 4);
    assert!(prefix <= HOST_CONTROL_FRAME_BYTES);
    let initial: serde_json::Value = serde_json::from_slice(&first[4..]).unwrap();
    let mut combined = first;
    for frame in startup.input_frames().await.unwrap() {
        combined.extend(frame);
    }
    let path = fixture.join("startup-wire.bin");
    std::fs::write(&path, combined).unwrap();
    let scope = &startup.host.context.scope;
    let expected = format!(
        "{:x}",
        Sha256::digest(startup.host.context.run.encoded_payload())
    );
    let startup_max_ms = startup.profile().startup_lifetime().as_millis().to_string();
    let call_max_ms = startup.profile().call_lifetime().as_millis().to_string();
    let output = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args([
            "-B",
            "-c",
            r#"
import sys
sys.path.insert(0,'scripts')
sys.path.insert(0,'scripts/tests')
from test_harness_mailbox_startup_wire import cross_startup
from harness_mailbox_startup_wire import MAX_FRAME_BYTES
from harness_mailbox_input_wire import MAX_STREAM_BYTES
raw=sys.stdin.buffer.read(4+MAX_FRAME_BYTES+MAX_STREAM_BYTES+1)
sys.stdout.buffer.write(cross_startup(sys.argv[1],raw,sys.argv[2],int(sys.argv[3]),int(sys.argv[4])))
"#,
            scope,
            &expected,
            &startup_max_ms,
            &call_max_ms,
        ])
        .stdin(Stdio::from(std::fs::File::open(path).unwrap()))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "independent startup DATA decoder failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let length = u32::from_be_bytes(output.stdout[..4].try_into().unwrap()) as usize;
    assert_eq!(length, output.stdout.len() - 4);
    let ready = startup.parse_readiness(&output.stdout[4..]).await.unwrap();
    assert_eq!(ready.scope_id(), scope);
    let ready_data =
        serde_json::json!({"protocol":5,"kind":"guest_mailbox_ready","scope_id":scope});
    for (field, value) in [
        ("protocol", serde_json::json!(4)),
        ("protocol", serde_json::json!(true)),
        ("kind", serde_json::json!("guest_task_broker_ready")),
        ("scope_id", serde_json::json!("foreign_scope")),
        ("extra", serde_json::json!("private-marker")),
    ] {
        let mut changed = ready_data.clone();
        changed[field] = value;
        assert!(matches!(
            startup
                .parse_readiness(&serde_json::to_vec(&changed).unwrap())
                .await,
            Err(MailboxHostError::StartupData)
        ));
    }
    let original = serde_json::to_string(&ready_data).unwrap();
    for bad in [
        vec![],
        vec![b' '; HOST_CONTROL_FRAME_BYTES + 1],
        original
            .replacen("\"protocol\":5", "\"protocol\":5,\"protocol\":5", 1)
            .into_bytes(),
    ] {
        assert!(matches!(
            startup.parse_readiness(&bad).await,
            Err(MailboxHostError::StartupData)
        ));
    }
    let mut maximum_ready = original.into_bytes();
    maximum_ready.resize(HOST_CONTROL_FRAME_BYTES, b' ');
    assert_eq!(
        startup
            .parse_readiness(&maximum_ready)
            .await
            .unwrap()
            .scope_id(),
        scope
    );
    let later = startup.preparation_frame().await.unwrap();
    let remaining: serde_json::Value = serde_json::from_slice(&later[4..]).unwrap();
    assert!(
        remaining["startup_lifetime_ms"].as_u64().unwrap()
            <= initial["startup_lifetime_ms"].as_u64().unwrap()
    );
    assert!(
        remaining["call_lifetime_ms"].as_u64().unwrap()
            <= remaining["startup_lifetime_ms"].as_u64().unwrap()
    );
    assert_eq!(startup.monotonic_deadline(), cut);
}
