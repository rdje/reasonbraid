//! Fixed compiled guest fixture data/SDK bridge with original supervisor custody.
//!
//! Original host admission, runtime preparation and settlement remain separate.
//! Parsing this request neither checks the current host nor authorizes work.
use std::io;

use chrono::{DateTime, Utc};
use reasonbraid_adapter::{
    AdapterCapabilities, CancellationStrength, NormalizedUsage, PolicyInjectionMode, RunRequest,
    UsageConfidence,
};
use serde_json::Value;

mod execution;
#[cfg(unix)]
mod preparation;
#[cfg(unix)]
mod sdk;
#[cfg(unix)]
pub use sdk::{GuestFixtureAdapter, GuestFixtureSdkExecution, GuestFixtureSdkPrepareError};
#[cfg(unix)]
mod serial;
#[cfg(unix)]
pub use serial::{
    GuestFixtureSerialControl, GuestFixtureSerialCustody, GuestFixtureSerialError,
    GuestFixtureSerialExecution, GuestFixtureSerialObservation, GuestFixtureSerialResult,
    GuestFixtureSerialSpawnError,
};
mod start;
mod start_body;
#[cfg(unix)]
mod task_preparation;
#[cfg(unix)]
mod task_sdk;
#[cfg(unix)]
pub use task_sdk::{GuestTaskAdapter, GuestTaskSdkExecution, GuestTaskSdkPrepareError};
#[cfg(unix)]
mod system_task_sdk;
#[cfg(unix)]
mod system_task_serial;
#[cfg(unix)]
pub use system_task_sdk::{
    GuestSystemTaskAdapter, GuestSystemTaskSdkExecution, GuestSystemTaskSdkPrepareError,
};
#[cfg(unix)]
mod task_serial;
#[cfg(unix)]
pub use system_task_serial::{
    GuestSystemTaskFinishError, GuestSystemTaskSerialControl, GuestSystemTaskSerialCustody,
    GuestSystemTaskSerialError, GuestSystemTaskSerialExecution, GuestSystemTaskSerialObservation,
    GuestSystemTaskSerialResult, GuestSystemTaskSerialSpawnError,
};
#[cfg(unix)]
pub use task_serial::{
    GuestTaskFinishError, GuestTaskSerialControl, GuestTaskSerialCustody, GuestTaskSerialError,
    GuestTaskSerialExecution, GuestTaskSerialObservation, GuestTaskSerialResult,
    GuestTaskSerialSpawnError,
};
#[cfg(unix)]
mod task_config;
mod task_start;
#[cfg(unix)]
mod task_work;
#[cfg(unix)]
pub use preparation::{
    GuestFixturePreparationControl, GuestFixturePreparationCustody, GuestFixturePreparationError,
    GuestFixturePreparationExecution, GuestFixturePreparationReady, GuestFixturePreparationResult,
};
pub use start::{
    GuestFixtureStartControl, GuestFixtureStartError, GuestFixtureStartExecution,
    GuestFixtureStartResult,
};
#[cfg(unix)]
pub use task_config::{
    GuestContextTaskWorkerConfig, GuestSystemContextTaskWorkerConfig, GuestSystemTaskWorkerConfig,
    GuestTaskWorkerConfig, HeldGuestContextTaskWorkerConfig,
    HeldGuestSystemContextTaskWorkerConfig, HeldGuestSystemTaskWorkerConfig,
    HeldGuestTaskWorkerConfig, MAX_TASK_WORKER_CONFIG_BYTES,
};
#[cfg(unix)]
pub use task_preparation::{
    GuestTaskPreparationControl, GuestTaskPreparationCustody, GuestTaskPreparationError,
    GuestTaskPreparationExecution, GuestTaskPreparationReady, GuestTaskPreparationResult,
};
pub use task_start::{
    GuestTaskStartControl, GuestTaskStartError, GuestTaskStartExecution, GuestTaskStartResult,
};
#[cfg(unix)]
pub use task_work::{
    GuestContextTaskWorkCustody, GuestContextTaskWorkExecution, GuestContextTaskWorkResult,
    GuestSystemContextTaskWorkCustody, GuestSystemContextTaskWorkExecution,
    GuestSystemContextTaskWorkResult, GuestSystemTaskWorkCustody, GuestSystemTaskWorkExecution,
    GuestSystemTaskWorkResult, GuestTaskWorkControl, GuestTaskWorkCustody, GuestTaskWorkError,
    GuestTaskWorkExecution, GuestTaskWorkPhase, GuestTaskWorkResult,
};

/// The fixed synthetic profile, distinct from arbitrary model-task execution.
/// This label is not host qualification, model lineage or an incarnation ID.
pub const GUEST_FIXTURE_PROFILE: &str = "darwin_arm64_serial_fixture";

/// Validated fixture intent and caller deadline, never an original host owner.
/// Runtime paths, credentials and commands cannot enter through this request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestFixtureRun {
    deadline: DateTime<Utc>,
}

impl TryFrom<&RunRequest> for GuestFixtureRun {
    type Error = io::Error;

    /// Accept exactly the version1 fixed fixture payload and an explicit cut.
    /// Budget hints are unsupported; original budget/admission checks belong to
    /// the consuming supervisor. The deadline is data until bound to that owner.
    fn try_from(request: &RunRequest) -> io::Result<Self> {
        let refused = || {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "unsupported guest fixture request",
            )
        };
        let payload = request.payload.as_object().ok_or_else(refused)?;
        if payload.len() != 3
            || payload.get("kind").and_then(Value::as_str) != Some("guest_fixture")
            || payload.get("profile").and_then(Value::as_str) != Some(GUEST_FIXTURE_PROFILE)
            || payload.get("version").and_then(Value::as_u64) != Some(1)
            || request.budget_hint.is_some()
        {
            return Err(refused());
        }
        Ok(Self {
            deadline: request.deadline.ok_or_else(refused)?.into(),
        })
    }
}

impl GuestFixtureRun {
    /// Caller data only. Binding must preserve the original host deadline and
    /// perform fresh admission; parsing does not start or renew this clock.
    pub fn deadline(&self) -> DateTime<Utc> {
        self.deadline
    }

    /// Conservative SDK declarations for the fixed fixture profile. There is
    /// no implemented SDK cancellation or general tool/policy support yet.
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

    /// Raw SDK/provider-shaped data cannot establish trusted fixture usage.
    /// Original host call facts account independently; absent SDK evidence is
    /// unknown, including when untrusted data claims exact zero or a cost.
    pub fn normalize_usage(_raw_receipt: &Value) -> NormalizedUsage {
        NormalizedUsage {
            input_tokens: None,
            output_tokens: None,
            cost: None,
            confidence: UsageConfidence::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request() -> RunRequest {
        RunRequest {
            payload: json!({
                "kind": "guest_fixture", "profile": GUEST_FIXTURE_PROFILE, "version": 1,
            }),
            // Even a historical cut is only data here; admission is separate.
            deadline: Some("2026-10-01T00:00:00Z".parse().unwrap()),
            budget_hint: None,
        }
    }

    #[test]
    fn fixture_request_keeps_exact_deadline_and_refuses_other_run_intents() {
        let original = request();
        let run = GuestFixtureRun::try_from(&original).unwrap();
        assert_eq!(Some(run.deadline().into()), original.deadline);
        let mut missing_cut = original.clone();
        missing_cut.deadline = None;
        assert!(GuestFixtureRun::try_from(&missing_cut).is_err());
        let mut hint = original.clone();
        hint.budget_hint = Some(json!({"calls": 0}));
        assert!(GuestFixtureRun::try_from(&hint).is_err());

        for payload in [
            json!(null),
            json!([]),
            json!({"prompt": "solve the task"}),
            json!({"kind":"guest_fixture","profile":GUEST_FIXTURE_PROFILE}),
            json!({"kind":"model_task","profile":GUEST_FIXTURE_PROFILE,"version":1}),
            json!({"kind":"guest_fixture","profile":"claude","version":1}),
            json!({"kind":"guest_fixture","profile":GUEST_FIXTURE_PROFILE,"version":2}),
            json!({"kind":"guest_fixture","profile":GUEST_FIXTURE_PROFILE,"version":1.0}),
            json!({"kind":"guest_fixture","profile":GUEST_FIXTURE_PROFILE,"version":true}),
        ] {
            let mut changed = original.clone();
            changed.payload = payload;
            assert!(GuestFixtureRun::try_from(&changed).is_err());
        }
        for selector in [
            "prompt",
            "command",
            "script",
            "runtime_profile",
            "artifacts",
            "credential",
            "provider_request_id",
            "incarnation_id",
            "usage",
            "reservation",
        ] {
            let mut changed = original.clone();
            changed.payload[selector] = json!("untrusted selector");
            let error = GuestFixtureRun::try_from(&changed).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert!(!error.to_string().contains("untrusted selector"));
        }
    }

    #[test]
    fn fixture_metadata_never_promotes_claimed_usage_or_unimplemented_capabilities() {
        assert_eq!(reasonbraid_adapter::SDK_VERSION, "2");
        let capabilities = GuestFixtureRun::capabilities();
        assert!(!capabilities.streaming);
        assert_eq!(capabilities.cancellation, CancellationStrength::None);
        assert!(!capabilities.provider_idempotency);
        assert!(!capabilities.status_lookup);
        assert!(!capabilities.tool_support);
        assert_eq!(capabilities.policy_injection, PolicyInjectionMode::None);
        for raw in [
            Value::Null,
            json!({"input_tokens":0,"output_tokens":0,"cost":0,"confidence":"exact"}),
            json!({"input_tokens":123,"output_tokens":456,"cost":{"USD":1}}),
        ] {
            let usage = GuestFixtureRun::normalize_usage(&raw);
            assert_eq!(usage.input_tokens, None);
            assert_eq!(usage.output_tokens, None);
            assert_eq!(usage.cost, None);
            assert_eq!(usage.confidence, UsageConfidence::Unknown);
        }
    }
}
