//! Bounded lifecycle data from original preparation, never a dispatch grant.
use std::io;

use serde::Deserialize;

use super::PreparedHostGuest;
use crate::node::host_admission::control::HOST_CONTROL_FRAME_BYTES;

/// Fixed guest preparation readiness data. Labels authenticate neither worker
/// origin nor admission; the actual original launch/channel remains mandatory.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuestControlReady {
    protocol: u8,
    kind: ReadyKind,
    scope_id: String,
}
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum ReadyKind {
    #[serde(rename = "guest_ready")]
    Guest,
    #[serde(rename = "guest_broker_ready")]
    Broker,
    #[serde(rename = "guest_serial_broker_ready")]
    SerialBroker,
    #[serde(rename = "guest_task_broker_ready")]
    TaskBroker,
    #[serde(rename = "guest_system_task_broker_ready")]
    SystemTaskBroker,
}
impl std::fmt::Debug for GuestControlReady {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestControlReady { private lifecycle data }")
    }
}
impl GuestControlReady {
    pub fn scope_id(&self) -> &str {
        &self.scope_id
    }

    pub(super) fn parse(payload: &[u8], expected_scope: &str, kind: ReadyKind) -> io::Result<Self> {
        if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(refused());
        }
        let ready: Self = serde_json::from_slice(payload).map_err(|_| refused())?;
        let protocol = match kind {
            ReadyKind::Guest => 1,
            ReadyKind::Broker => 2,
            ReadyKind::SerialBroker => 3,
            ReadyKind::TaskBroker => 4,
            ReadyKind::SystemTaskBroker => 5,
        };
        if ready.protocol != protocol || ready.kind != kind || ready.scope_id != expected_scope {
            return Err(refused());
        }
        Ok(ready)
    }
}

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "fixed guest lifecycle data refused",
    )
}

impl PreparedHostGuest {
    /// Encode one bounded length-prefixed preparation object from original
    /// scope/config. This copies data, writes nothing and consumes no grant.
    pub fn preparation_frame(&self) -> io::Result<Vec<u8>> {
        self.preparation_frame_with_lifetime(self.config().lifetime_ms())
    }

    /// Managed launch supplies remaining time only after the original child's
    /// fixed preface. The public data constructor keeps its explicit full frame.
    pub(super) fn preparation_frame_with_lifetime(&self, lifetime_ms: u64) -> io::Result<Vec<u8>> {
        self.check()?;
        let config = self.config();
        if lifetime_ms == 0 || lifetime_ms > config.lifetime_ms() {
            return Err(refused());
        }
        let payload = serde_json::to_vec(&serde_json::json!({
            "protocol": 1, "kind": "prepare_guest", "scope_id": self.scope().scope_id,
            "runtime_profile": config.runtime_profile(), "artifacts": config.artifacts(),
            "port": config.host_control_port(), "lifetime_ms": lifetime_ms,
        }))
        .map_err(|_| refused())?;
        if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(refused());
        }
        let mut frame = Vec::with_capacity(4 + payload.len());
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&payload);
        self.check()?;
        Ok(frame)
    }

    /// Decode only a bounded JSON payload matching this original scope.
    /// No channel receive, source-origin authentication, readiness consumption,
    /// execution grant, usage or task outcome is established by parsing data.
    pub fn parse_readiness(&self, payload: &[u8]) -> io::Result<GuestControlReady> {
        self.parse_selected_readiness(payload, ReadyKind::Guest)
    }

    /// Decode protocol2 broker readiness labels for this original scope only.
    /// Parsing is not a receive, source authentication or execution grant.
    pub fn parse_broker_readiness(&self, payload: &[u8]) -> io::Result<GuestControlReady> {
        self.parse_selected_readiness(payload, ReadyKind::Broker)
    }

    /// Decode strict serial readiness matching this original scope: protocol4
    /// for the selected task source, protocol3 for other serial sources.
    /// Parsing labels is not actual receipt, execution or cleanup authority.
    pub fn parse_serial_broker_readiness(&self, payload: &[u8]) -> io::Result<GuestControlReady> {
        let kind = if self.config().requires_task_input() {
            ReadyKind::TaskBroker
        } else {
            ReadyKind::SerialBroker
        };
        self.parse_selected_readiness(payload, kind)
    }

    fn parse_selected_readiness(
        &self,
        payload: &[u8],
        kind: ReadyKind,
    ) -> io::Result<GuestControlReady> {
        self.check()?;
        let ready = GuestControlReady::parse(payload, &self.scope().scope_id, kind)?;
        self.check()?;
        Ok(ready)
    }
}
