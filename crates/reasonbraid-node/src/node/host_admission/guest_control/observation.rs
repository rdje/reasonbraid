//! Bounded received host lifecycle data; never source cleanup or settlement.
use std::io;

use serde::Deserialize;

use crate::node::host_admission::control::HOST_CONTROL_FRAME_BYTES;

/// Data received on an original fixed worker's control channel. This retains
/// no console text and authenticates no Node admission, provider usage, remote
/// process cleanup, task outcome or budget settlement. False/absent lifecycle
/// facts stay uncertain; only actual original owners can resolve their work.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuestExecutionObservation {
    protocol: u8,
    kind: ObservationKind,
    scope_id: String,
    sequence: u64,
    child_outcome: String,
    child_exit: i32,
    direct_child_reaped: bool,
    group_signals_confirmed: bool,
    output_complete: bool,
    input_reverified: bool,
    original_deadline_applied: bool,
    stdout_bytes: u32,
    stderr_bytes: u32,
    broker_response_delivered: bool,
    #[serde(rename = "provider_usage")]
    _provider_usage: (),
    #[serde(rename = "outer_outcome")]
    _outer_outcome: (),
    launch_qualified: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ObservationKind {
    GuestExecutionObserved,
}

impl std::fmt::Debug for GuestExecutionObservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestExecutionObservation { bounded lifecycle data }")
    }
}

impl GuestExecutionObservation {
    pub(super) fn parse(scope: &str, payload: &[u8]) -> io::Result<Self> {
        Self::parse_selected(scope, 1, 2, payload)
    }

    pub(super) fn parse_serial(scope: &str, sequence: u64, payload: &[u8]) -> io::Result<Self> {
        if !(1..=i64::MAX as u64).contains(&sequence) {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        }
        let value = Self::parse_selected(scope, sequence, 3, payload)?;
        if !value.broker_response_delivered {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        }
        Ok(value)
    }

    fn parse_selected(
        scope: &str,
        sequence: u64,
        protocol: u8,
        payload: &[u8],
    ) -> io::Result<Self> {
        let refused = || io::Error::new(io::ErrorKind::InvalidData, "guest observation refused");
        if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
            return Err(refused());
        }
        let value: Self = serde_json::from_slice(payload).map_err(|_| refused())?;
        if value.protocol != protocol
            || !matches!(value.kind, ObservationKind::GuestExecutionObserved)
            || value.scope_id != scope
            || value.sequence != sequence
            || value.child_outcome.is_empty()
            || value.child_outcome.len() > 64
            || !value
                .child_outcome
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'_')
            || !value.direct_child_reaped
            || !value.original_deadline_applied
            || value.stdout_bytes > 65536
            || value.stderr_bytes > 65536 - value.stdout_bytes
            || value.launch_qualified
        {
            return Err(refused());
        }
        Ok(value)
    }

    pub fn scope_id(&self) -> &str {
        &self.scope_id
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    pub fn child_outcome(&self) -> &str {
        &self.child_outcome
    }
    pub fn child_exit(&self) -> i32 {
        self.child_exit
    }
    pub fn direct_child_reaped(&self) -> bool {
        self.direct_child_reaped
    }
    pub fn group_signals_confirmed(&self) -> bool {
        self.group_signals_confirmed
    }
    pub fn output_complete(&self) -> bool {
        self.output_complete
    }
    pub fn input_reverified(&self) -> bool {
        self.input_reverified
    }
    pub fn original_deadline_applied(&self) -> bool {
        self.original_deadline_applied
    }
    pub fn stdout_bytes(&self) -> u32 {
        self.stdout_bytes
    }
    pub fn stderr_bytes(&self) -> u32 {
        self.stderr_bytes
    }
    /// Local FIFO full-write observation, not guest consumption or usage.
    pub fn broker_response_delivered(&self) -> bool {
        self.broker_response_delivered
    }
    pub fn launch_qualified(&self) -> bool {
        self.launch_qualified
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn payload() -> Value {
        json!({"protocol":2,"kind":"guest_execution_observed","scope_id":"original",
            "sequence":1,"child_outcome":"completed","child_exit":0,
            "direct_child_reaped":true,"group_signals_confirmed":false,
            "output_complete":false,"input_reverified":false,
            "original_deadline_applied":true,"stdout_bytes":20,"stderr_bytes":0,
            "broker_response_delivered":true,"provider_usage":null,
            "outer_outcome":null,"launch_qualified":false})
    }

    #[test]
    fn original_serial_execution_observation_keeps_exact_family_sequence_and_uncertainty() {
        for sequence in [1, 2, 8] {
            let mut data = payload();
            data["protocol"] = json!(3);
            data["sequence"] = json!(sequence);
            let bytes = serde_json::to_vec(&data).unwrap();
            let observed =
                GuestExecutionObservation::parse_serial("original", sequence, &bytes).unwrap();
            assert_eq!(observed.sequence(), sequence);
            assert!(!observed.group_signals_confirmed());
            assert!(!observed.output_complete());
            assert!(!observed.input_reverified());
            assert!(!observed.launch_qualified());
            assert!(GuestExecutionObservation::parse("original", &bytes).is_err());
            for (scope, expected) in [
                ("foreign", sequence),
                ("original", 0),
                ("original", sequence + 1),
            ] {
                assert!(GuestExecutionObservation::parse_serial(scope, expected, &bytes).is_err());
            }
            for (field, invalid) in [
                ("protocol", json!(2)),
                ("sequence", json!(true)),
                ("broker_response_delivered", json!(false)),
                ("provider_usage", json!(0)),
                ("outer_outcome", json!("success")),
                ("launch_qualified", json!(true)),
                ("extra", json!(null)),
            ] {
                let mut bad = data.clone();
                bad[field] = invalid;
                assert!(
                    GuestExecutionObservation::parse_serial(
                        "original",
                        sequence,
                        &serde_json::to_vec(&bad).unwrap()
                    )
                    .is_err(),
                    "{field}"
                );
            }
            let mut duplicate = bytes[..bytes.len() - 1].to_vec();
            duplicate.extend_from_slice(b",\"protocol\":3}");
            assert!(
                GuestExecutionObservation::parse_serial("original", sequence, &duplicate).is_err()
            );
        }
        let legacy = serde_json::to_vec(&payload()).unwrap();
        assert!(GuestExecutionObservation::parse("original", &legacy).is_ok());
        assert!(GuestExecutionObservation::parse_serial("original", 1, &legacy).is_err());
        let frame = super::super::serial_wire::execution_frame("original").unwrap();
        assert_eq!(
            u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
            frame.len() - 4
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&frame[4..]).unwrap(),
            json!({"protocol":3,"kind":"execute_guest","scope_id":"original"})
        );
    }

    #[test]
    fn guest_observation_preserves_uncertainty_and_rejects_authority_or_bad_shapes() {
        let bytes = serde_json::to_vec(&payload()).unwrap();
        let value = GuestExecutionObservation::parse("original", &bytes).unwrap();
        assert_eq!(value.scope_id(), "original");
        assert_eq!(value.sequence(), 1);
        assert_eq!(value.child_outcome(), "completed");
        assert_eq!(value.child_exit(), 0);
        assert!(value.direct_child_reaped());
        assert!(!value.group_signals_confirmed());
        assert!(!value.output_complete());
        assert!(!value.input_reverified());
        assert!(value.original_deadline_applied());
        assert_eq!((value.stdout_bytes(), value.stderr_bytes()), (20, 0));
        assert!(value.broker_response_delivered());
        assert!(!value.launch_qualified());
        assert!(GuestExecutionObservation::parse("foreign", &bytes).is_err());
        for (key, invalid) in [
            ("protocol", json!(1)),
            ("protocol", json!(true)),
            ("kind", json!("guest_ready")),
            ("sequence", json!(2)),
            ("sequence", json!(true)),
            ("child_outcome", json!("goal success")),
            ("child_outcome", json!("a".repeat(65))),
            ("child_exit", json!(true)),
            ("child_exit", json!(2147483648_i64)),
            ("direct_child_reaped", json!(false)),
            ("original_deadline_applied", json!(false)),
            ("stdout_bytes", json!(65537)),
            ("stderr_bytes", json!(65517)),
            ("provider_usage", json!(0)),
            ("outer_outcome", json!("success")),
            ("launch_qualified", json!(true)),
            ("stdout", json!("untrusted console")),
            ("extra", json!(null)),
        ] {
            let mut changed = payload();
            changed[key] = invalid;
            assert!(
                GuestExecutionObservation::parse(
                    "original",
                    &serde_json::to_vec(&changed).unwrap()
                )
                .is_err(),
                "{key}"
            );
        }
        for key in payload().as_object().unwrap().keys() {
            let mut missing = payload();
            missing.as_object_mut().unwrap().remove(key);
            assert!(
                GuestExecutionObservation::parse(
                    "original",
                    &serde_json::to_vec(&missing).unwrap()
                )
                .is_err(),
                "{key}"
            );
        }
        let mut duplicate = bytes[..bytes.len() - 1].to_vec();
        duplicate.extend_from_slice(b",\"sequence\":1}");
        assert!(GuestExecutionObservation::parse("original", &duplicate).is_err());
        for bad in [
            Vec::new(),
            vec![b' '; HOST_CONTROL_FRAME_BYTES + 1],
            b"null".to_vec(),
            b"[]".to_vec(),
        ] {
            assert!(GuestExecutionObservation::parse("original", &bad).is_err());
        }
    }
}
