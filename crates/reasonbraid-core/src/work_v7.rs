//! The channel-7 work vocabulary, separate from the channel-6 compatibility
//! types. Defining these types does not enable the protocol on a server.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{WorkDeadLettered, WorkResult, WorkUsage};

/// A channel-7 report about one physical work command. A failed attempt reports
/// its terminal fact and usage without contributing an answer. A failure alone
/// is never proof of zero consumption.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkReportV7 {
    WorkResult(Box<WorkResultV7>),
    WorkDeadLettered(WorkDeadLettered),
    WorkFailed(WorkFailure),
}

impl WorkReportV7 {
    /// The physical command this report is about, as issued by the server.
    pub fn command_id(&self) -> &str {
        match self {
            Self::WorkResult(result) => &result.command_id,
            Self::WorkDeadLettered(dead) => &dead.command_id,
            Self::WorkFailed(failure) => &failure.command_id,
        }
    }
}

/// An answer produced by a channel-7 attempt. The physical command identifies
/// the server-owned reservation; no accounting identifier is supplied by a node.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkResultV7 {
    pub command_id: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<WorkUsageV7>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    /// Runs of replaced U+0000 scalars, with the same validation as an ordinary
    /// contribution: ordered, nonempty, separate and covering only U+FFFD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<[u64; 2]>>")]
    pub nul_positions: Option<Value>,
}

/// A definitive failed attempt after dispatch, including a failure proven by
/// status lookup. An unknown outcome stays unknown and sends a dead letter;
/// an unused pre-dispatch allowance is a separate case. The reason does not
/// establish a provider charge or an operator's zero-charge adjudication.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkFailure {
    /// The physical command the attempt ran.
    pub command_id: String,
    /// The node's durable attempt identifier.
    pub attempt_id: String,
    /// The known failure's explanation, not an accounting decision.
    pub reason: String,
    /// Measured dimensions only. Missing counts remain unknown and are charged
    /// conservatively against the server's own reservation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<WorkUsageV7>,
}

/// Measured counts in a channel-7 report. Missing, null or non-whole counts
/// remain unknown, never zero. Nodes publish whole counts. Cost and confidence
/// fields are outside this vocabulary.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkUsageV7 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<u64>")]
    pub input_tokens: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<u64>")]
    pub output_tokens: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<u64>")]
    pub wall_clock_seconds: Option<Value>,
}

impl From<WorkUsageV7> for WorkUsage {
    fn from(usage: WorkUsageV7) -> Self {
        Self {
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            wall_clock_seconds: usage.wall_clock_seconds,
            ..Default::default()
        }
    }
}

impl From<WorkResultV7> for WorkResult {
    fn from(result: WorkResultV7) -> Self {
        Self {
            command_id: result.command_id,
            content: result.content,
            usage: result.usage.map(Into::into),
            attempt_id: result.attempt_id,
            nul_positions: result.nul_positions,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BudgetDimensions, WorkReport};
    use serde_json::json;

    /// Generate the work publications without compiling the server runtime.
    #[test]
    #[ignore]
    fn write_channel_7_work_schemas() {
        let dir = crate::repository_root()
            .expect("repository root")
            .join("crates/reasonbraid-server/schema/node-channel");
        for (name, schema) in [
            ("work-report", schemars::schema_for!(WorkReportV7)),
            ("work-item", schemars::schema_for!(crate::WorkItem)),
        ] {
            std::fs::write(
                dir.join(format!("{name}.schema.json")),
                format!("{}\n", serde_json::to_string_pretty(&schema).unwrap()),
            )
            .unwrap();
        }
    }

    #[test]
    fn known_failure_requires_identity_and_reason_without_extending_version_6() {
        let payload = json!({"kind":"work_failed", "command_id":"work_retry_A",
            "attempt_id":"patt_A", "reason":"definitive provider rejection"});
        let report: WorkReportV7 = serde_json::from_value(payload.clone()).unwrap();
        assert_eq!(report.command_id(), "work_retry_A");
        assert_eq!(serde_json::to_value(&report).unwrap(), payload);
        assert!(serde_json::from_value::<WorkReport>(payload.clone()).is_err());
        for field in ["command_id", "attempt_id", "reason"] {
            let mut missing = payload.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(
                serde_json::from_value::<WorkReportV7>(missing).is_err(),
                "{field}"
            );
        }
        for field in ["reservation_id", "content", "cost", "confidence"] {
            let mut forged = payload.clone();
            forged[field] = json!("not authority");
            assert!(
                serde_json::from_value::<WorkReportV7>(forged).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn old_ignored_fields_stay_in_version_6_and_are_refused_in_version_7() {
        let result = json!({"kind":"work_result", "command_id":"work_A", "content":"answer"});
        for field in ["work_kind", "reservation_id"] {
            let mut old = result.clone();
            old[field] = json!("legacy");
            assert!(serde_json::from_value::<WorkReport>(old.clone()).is_ok());
            assert!(serde_json::from_value::<WorkReportV7>(old).is_err());
        }
        for field in ["cost", "confidence"] {
            let mut old = result.clone();
            old["usage"] = json!({field:42});
            assert!(serde_json::from_value::<WorkReport>(old.clone()).is_ok());
            assert!(serde_json::from_value::<WorkReportV7>(old).is_err());
        }
        let dead = json!({"kind":"work_dead_lettered", "command_id":"work_A", "reason":"retry_requires_authorization"});
        assert!(serde_json::from_value::<WorkReport>(dead.clone()).is_ok());
        assert!(serde_json::from_value::<WorkReportV7>(dead).is_ok());
    }

    #[test]
    fn a_version_7_answer_keeps_the_existing_domain_inputs() {
        let payload = json!({"kind":"work_result", "command_id":"work_A", "content":"a\u{fffd}b",
            "attempt_id":"patt_A", "nul_positions":[[1,1]],
            "usage":{"input_tokens":7,"output_tokens":0,"wall_clock_seconds":2}});
        let WorkReportV7::WorkResult(result) = serde_json::from_value(payload.clone()).unwrap()
        else {
            panic!("a result");
        };
        let converted = WorkReport::WorkResult(Box::new(WorkResult::from(*result)));
        assert_eq!(serde_json::to_value(converted).unwrap(), payload);
    }

    #[test]
    fn reason_only_and_partial_failure_usage_do_not_become_zero_spend() {
        let base = json!({"kind":"work_failed", "command_id":"work_A", "attempt_id":"patt_A", "reason":"failed after output"});
        let hold = BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(500),
            output_tokens: Some(600),
            wall_clock_seconds: Some(90),
        };
        for (usage, expected_in, expected_out, expected_time) in [
            (Value::Null, 500, 600, 90),
            (
                json!({"input_tokens":0,"output_tokens":17,"wall_clock_seconds":2}),
                0,
                17,
                2,
            ),
            (
                json!({"input_tokens":-1,"output_tokens":"unknown","wall_clock_seconds":1.5}),
                500,
                600,
                90,
            ),
        ] {
            let mut payload = base.clone();
            payload["usage"] = usage;
            let WorkReportV7::WorkFailed(failure) = serde_json::from_value(payload).unwrap() else {
                panic!("a failure");
            };
            let usage: WorkUsage = failure.usage.unwrap_or_default().into();
            let charge = BudgetDimensions::attempt_usage(
                WorkUsage::count(&usage.input_tokens),
                WorkUsage::count(&usage.output_tokens),
                WorkUsage::count(&usage.wall_clock_seconds),
            )
            .unknown_charged_at(&hold);
            assert_eq!(
                charge,
                BudgetDimensions {
                    calls: Some(1),
                    input_tokens: Some(expected_in),
                    output_tokens: Some(expected_out),
                    wall_clock_seconds: Some(expected_time)
                }
            );
        }
        for field in ["cost", "confidence", "reservation_id"] {
            let mut payload = base.clone();
            payload["usage"] = json!({field:0});
            assert!(serde_json::from_value::<WorkReportV7>(payload).is_err());
        }
    }
}
