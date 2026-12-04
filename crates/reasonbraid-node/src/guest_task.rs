//! Bounded task intent data, separate from original journal/admission ownership.
use std::io;

use chrono::{DateTime, Utc};
use reasonbraid_adapter::{
    AdapterCapabilities, CancellationStrength, NormalizedUsage, PolicyInjectionMode, RunRequest,
    UsageConfidence,
};
use reasonbraid_core::{WorkItem, WorkKind};
use serde::Serialize;
use serde_json::Value;

mod answer;
mod context;
mod source;
pub use answer::{GuestTaskAnswer, MAX_TASK_ANSWER_BYTES};
pub use context::GuestTaskContextRun;

/// Internal task identity, not a runtime profile or qualified model lineage.
pub const GUEST_TASK_PROFILE: &str = "darwin_arm64_serial_task";
pub const MAX_TASK_ROLE_BYTES: usize = 1024;
pub const MAX_TASK_SUBJECT_BYTES: usize = 4096;
pub const MAX_TASK_OBJECTIVE_BYTES: usize = 16384;
pub const MAX_TASK_PAYLOAD_BYTES: usize = 32768;
/// Original command JSON retained for task binding; larger generic host work
/// keeps its existing behavior but is ineligible for this task profile.
pub const MAX_TASK_COMMAND_BYTES: usize = 65536;

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "unsupported bounded guest task intent",
    )
}

fn text<'a>(work: &'a Value, field: &str, maximum: usize) -> io::Result<&'a str> {
    work.get(field)
        .and_then(Value::as_str)
        .filter(|value| value.len() <= maximum)
        .ok_or_else(refused)
}

// Fixed serialization order and fields; task text is serialized as JSON data.
#[derive(Serialize)]
struct TaskText<'a> {
    kind: &'static str,
    agent_role: &'a str,
    subject: &'a str,
    objective: &'a str,
}
#[derive(Serialize)]
struct TaskEnvelope<'a> {
    kind: &'static str,
    profile: &'static str,
    version: u8,
    work: TaskText<'a>,
}

/// Validated, copyable untrusted work data and caller deadline.
/// This opens no runtime or journal and creates no original owner, admission,
/// provider permission, completion proof or settlement capability.
#[derive(Clone, PartialEq, Eq)]
pub struct GuestTaskRun {
    payload: Value,
    encoded: Vec<u8>,
    deadline: DateTime<Utc>,
}
impl std::fmt::Debug for GuestTaskRun {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("GuestTaskRun { bounded untrusted work data }")
    }
}
impl GuestTaskRun {
    /// Private common DATA projection. Only an actual owning context turn can
    /// supply execution origin; this copy itself supplies none. Public request
    /// parsing remains version1 only.
    #[cfg(unix)]
    pub(crate) fn from_context_data(context: &GuestTaskContextRun) -> Self {
        Self {
            payload: context.request().payload,
            encoded: context.encoded_payload().to_vec(),
            deadline: context.deadline(),
        }
    }
    #[cfg(unix)]
    pub(crate) fn is_context_data(&self) -> bool {
        self.payload["version"] == 2
    }
    /// Consistency with already retained DATA, never original-owner proof.
    /// Public request parsing remains version1 only.
    #[cfg(unix)]
    pub(crate) fn matches_context_request_data(&self, request: &RunRequest) -> bool {
        self.is_context_data()
            && request.deadline == Some(self.deadline.into())
            && request.budget_hint.is_none()
            && request.payload == self.payload
    }
    fn new(
        role: &str,
        subject: &str,
        objective: &str,
        deadline: DateTime<Utc>,
    ) -> io::Result<Self> {
        if role.len() > MAX_TASK_ROLE_BYTES
            || subject.len() > MAX_TASK_SUBJECT_BYTES
            || objective.len() > MAX_TASK_OBJECTIVE_BYTES
        {
            return Err(refused());
        }
        // Field bounds precede serialization, bounding even the rejected escaped
        // representation. Check its actual encoded extent before retaining it.
        let envelope = TaskEnvelope {
            kind: "guest_task",
            profile: GUEST_TASK_PROFILE,
            version: 1,
            work: TaskText {
                kind: "contribute",
                agent_role: role,
                subject,
                objective,
            },
        };
        let encoded = serde_json::to_vec(&envelope).map_err(|_| refused())?;
        if encoded.len() > MAX_TASK_PAYLOAD_BYTES {
            return Err(refused());
        }
        let payload = serde_json::from_slice(&encoded).map_err(|_| refused())?;
        Ok(Self {
            payload,
            encoded,
            deadline,
        })
    }

    /// Copy only bounded contribution text from existing public work data.
    /// Revision/target data is unsupported until its context is implemented.
    /// Reservation, retry and authorization metadata remain with original host
    /// admission; this function neither checks nor transfers their authority.
    pub fn from_work(work: &WorkItem, deadline: DateTime<Utc>) -> io::Result<Self> {
        if work.kind != WorkKind::Contribute || work.target_event_id.is_some() {
            return Err(refused());
        }
        Self::new(&work.agent_role, &work.subject, &work.objective, deadline)
    }

    /// Conservative SDK declarations with answer delivery buffered until join.
    /// No SDK stop confirmation, lookup, tool or policy support is promised.
    pub fn capabilities() -> AdapterCapabilities {
        AdapterCapabilities {
            streaming: false,
            cancellation: CancellationStrength::None,
            provider_idempotency: false,
            status_lookup: false,
            tool_support: false,
            policy_injection: PolicyInjectionMode::None,
        }
    }

    /// Untrusted task/provider data never establishes original host usage.
    pub fn normalize_usage(_raw_receipt: &Value) -> NormalizedUsage {
        NormalizedUsage {
            input_tokens: None,
            output_tokens: None,
            cost: None,
            confidence: UsageConfidence::Unknown,
        }
    }

    /// Task-text comparison only. A caller's WorkItem may be fabricated or
    /// edited; even a match cannot establish original journal/admission custody.
    pub fn matches_work_data(&self, work: &WorkItem) -> bool {
        let data = &self.payload["work"];
        let kind_and_target = if self.payload["version"] == 2 {
            data["kind"].as_str() == Some(work.kind.as_str())
                && match work.target_event_id.as_deref() {
                    Some(target) => data["target_event_id"].as_str() == Some(target),
                    None => data["target_event_id"].is_null(),
                }
        } else {
            work.kind == WorkKind::Contribute && work.target_event_id.is_none()
        };
        kind_and_target
            && data["agent_role"].as_str() == Some(work.agent_role.as_str())
            && data["subject"].as_str() == Some(work.subject.as_str())
            && data["objective"].as_str() == Some(work.objective.as_str())
    }

    pub fn deadline(&self) -> DateTime<Utc> {
        self.deadline
    }

    /// Fixed-field JSON bytes containing untrusted text; never shell/source.
    pub fn encoded_payload(&self) -> &[u8] {
        &self.encoded
    }

    /// Adapter SDK data without a path, credential, capability or budget hint.
    pub fn request(&self) -> RunRequest {
        RunRequest {
            payload: self.payload.clone(),
            deadline: Some(self.deadline.into()),
            budget_hint: None,
        }
    }
}
impl TryFrom<&RunRequest> for GuestTaskRun {
    type Error = io::Error;

    fn try_from(request: &RunRequest) -> io::Result<Self> {
        let root = request.payload.as_object().ok_or_else(refused)?;
        let work = request.payload.get("work").ok_or_else(refused)?;
        if root.len() != 4
            || root.get("kind").and_then(Value::as_str) != Some("guest_task")
            || root.get("profile").and_then(Value::as_str) != Some(GUEST_TASK_PROFILE)
            || root.get("version").and_then(Value::as_u64) != Some(1)
            || work.as_object().map(|value| value.len()) != Some(4)
            || work.get("kind").and_then(Value::as_str) != Some("contribute")
            || request.budget_hint.is_some()
        {
            return Err(refused());
        }
        Self::new(
            text(work, "agent_role", MAX_TASK_ROLE_BYTES)?,
            text(work, "subject", MAX_TASK_SUBJECT_BYTES)?,
            text(work, "objective", MAX_TASK_OBJECTIVE_BYTES)?,
            request.deadline.ok_or_else(refused)?.into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn deadline() -> DateTime<Utc> {
        "2026-10-01T00:00:00Z".parse().unwrap()
    }
    fn work() -> WorkItem {
        WorkItem {
            kind: WorkKind::Contribute,
            agent_role: "role-one".into(),
            subject: "Unicode 雪; keep $(untrusted) literally".into(),
            objective: "quoted \"text\"\nNUL:\0; never execute it".into(),
            reservation: None,
            reservation_reason: None,
            allow_possible_duplicate: false,
            target_event_id: None,
        }
    }

    #[test]
    fn task_text_roundtrips_as_data_with_no_authority_or_interpretation() {
        let work = work();
        let run = GuestTaskRun::from_work(&work, deadline()).unwrap();
        let request = run.request();
        assert_eq!(request.payload["work"]["subject"], work.subject);
        assert_eq!(request.payload["work"]["objective"], work.objective);
        assert_eq!(request.deadline, Some(deadline().into())); // Parsing does not renew an old cut.
        assert!(request.budget_hint.is_none());
        assert_eq!(GuestTaskRun::try_from(&request).unwrap(), run);
        assert_eq!(
            serde_json::from_slice::<Value>(run.encoded_payload()).unwrap(),
            request.payload
        );
        assert!(!format!("{run:?}").contains(&work.subject));
        assert!(run.matches_work_data(&work));
        let mut copy = request;
        copy.payload["work"]["subject"] = json!("edited");
        assert_eq!(run.request().payload["work"]["subject"], work.subject);
        assert_ne!(GuestTaskRun::try_from(&copy).unwrap(), run);
    }

    #[test]
    fn strict_intent_refuses_wrong_types_missing_fields_and_selectors() {
        let original = GuestTaskRun::from_work(&work(), deadline())
            .unwrap()
            .request();
        for payload in [
            Value::Null,
            json!([]),
            json!({"kind":"guest_fixture","profile":GUEST_TASK_PROFILE,"version":1}),
        ] {
            let mut request = original.clone();
            request.payload = payload;
            assert!(GuestTaskRun::try_from(&request).is_err());
        }
        for (field, values) in [
            ("version", vec![json!(true), json!(1.0), json!(2)]),
            (
                "profile",
                vec![json!("darwin_arm64_serial_fixture"), Value::Null],
            ),
            ("kind", vec![json!("contribute"), json!(false)]),
            ("work", vec![json!([]), Value::Null]),
        ] {
            for value in values {
                let mut request = original.clone();
                request.payload[field] = value;
                assert!(GuestTaskRun::try_from(&request).is_err());
            }
        }
        for field in ["kind", "profile", "version", "work"] {
            let mut request = original.clone();
            request.payload.as_object_mut().unwrap().remove(field);
            assert!(GuestTaskRun::try_from(&request).is_err());
        }
        for field in ["agent_role", "subject", "objective", "kind"] {
            for value in [Value::Null, json!(false), json!(42), json!([])] {
                let mut request = original.clone();
                request.payload["work"][field] = value;
                assert!(GuestTaskRun::try_from(&request).is_err());
            }
            let mut request = original.clone();
            request.payload["work"]
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert!(GuestTaskRun::try_from(&request).is_err());
        }
        for field in [
            "command",
            "runtime_profile",
            "credential",
            "usage",
            "provider",
            "target_event_id",
        ] {
            for nested in [false, true] {
                let mut request = original.clone();
                let data = if nested {
                    &mut request.payload["work"]
                } else {
                    &mut request.payload
                };
                data[field] = json!("untrusted selector");
                let error = GuestTaskRun::try_from(&request).unwrap_err();
                assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
                assert!(!error.to_string().contains("untrusted selector"));
            }
        }
        let mut request = original.clone();
        request.deadline = None;
        assert!(GuestTaskRun::try_from(&request).is_err());
        let mut request = original;
        request.budget_hint = Some(json!({"calls":0}));
        assert!(GuestTaskRun::try_from(&request).is_err());
    }

    #[test]
    fn utf8_fields_and_actual_encoded_extent_have_both_boundary_controls() {
        for (field, maximum) in [
            ("agent_role", MAX_TASK_ROLE_BYTES),
            ("subject", MAX_TASK_SUBJECT_BYTES),
            ("objective", MAX_TASK_OBJECTIVE_BYTES),
        ] {
            let mut request = GuestTaskRun::from_work(&work(), deadline())
                .unwrap()
                .request();
            request.payload["work"][field] = json!("é".repeat(maximum / 2));
            assert!(GuestTaskRun::try_from(&request).is_ok());
            request.payload["work"][field] = json!("é".repeat(maximum / 2) + "é");
            assert!(GuestTaskRun::try_from(&request).is_err());
        }
        let mut original = work();
        original.objective.clear();
        let base = GuestTaskRun::from_work(&original, deadline())
            .unwrap()
            .encoded_payload()
            .len();
        let remaining = MAX_TASK_PAYLOAD_BYTES - base;
        original.objective = "\0".repeat(remaining / 6) + &"x".repeat(remaining % 6);
        assert!(original.objective.len() < MAX_TASK_OBJECTIVE_BYTES);
        let exact = GuestTaskRun::from_work(&original, deadline()).unwrap();
        assert_eq!(exact.encoded_payload().len(), MAX_TASK_PAYLOAD_BYTES);
        original.objective.push('x');
        assert!(GuestTaskRun::from_work(&original, deadline()).is_err());
    }

    #[test]
    fn work_comparison_is_exact_text_data_and_rejects_revision_targets() {
        let original = work();
        let run = GuestTaskRun::from_work(&original, deadline()).unwrap();
        for field in ["role", "subject", "objective", "target", "kind"] {
            let mut changed = original.clone();
            match field {
                "role" => changed.agent_role.push('x'),
                "subject" => changed.subject.push('x'),
                "objective" => changed.objective.push('x'),
                "target" => changed.target_event_id = Some("event-one".into()),
                _ => changed.kind = WorkKind::Revise,
            }
            assert!(!run.matches_work_data(&changed));
            if matches!(field, "target" | "kind") {
                assert!(GuestTaskRun::from_work(&changed, deadline()).is_err());
            }
        }
        let mut metadata = original;
        metadata.allow_possible_duplicate = true;
        metadata.reservation_reason = Some("untrusted admission claim".into());
        // Task data comparison intentionally cannot authenticate this metadata.
        assert!(run.matches_work_data(&metadata));
    }
}
