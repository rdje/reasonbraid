//! Channel-8 counted usage, separate from frozen legacy readers.
//! Versioned data shapes do not authenticate usage or grant dispatch authority.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{BudgetDimensions, WorkDeadLettered, WorkUsage};

/// A channel-8 report for one physical work command issued by the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkReportV8 {
    WorkResult(Box<WorkResultV8>),
    WorkDeadLettered(WorkDeadLettered),
    WorkFailed(WorkFailureV8),
}

impl WorkReportV8 {
    /// The physical command, never a caller-selected reservation/accounting id.
    pub fn command_id(&self) -> &str {
        match self {
            Self::WorkResult(result) => &result.command_id,
            Self::WorkDeadLettered(dead) => &dead.command_id,
            Self::WorkFailed(failure) => &failure.command_id,
        }
    }
}

/// An answer and measured usage with an independent call count. The physical
/// command identifies the server-owned reservation; the node supplies no
/// accounting identifier.
// No implicit conversion into legacy WorkResult: it would discard calls.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkResultV8 {
    pub command_id: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<WorkUsageV8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    /// Runs of replaced U+0000 scalars: ordered, nonempty, separate and covering
    /// only U+FFFD, with the same validation as an ordinary contribution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<[u64; 2]>>")]
    pub nul_positions: Option<Value>,
}

/// A known failed attempt reports measured usage without contributing an answer.
/// Failure itself neither establishes zero consumption nor enlarges authority.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkFailureV8 {
    pub command_id: String,
    pub attempt_id: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<WorkUsageV8>,
}

/// Independent measured counts. Producers publish whole nonnegative counts;
/// missing/null/non-whole input remains unknown for conservative settlement.
/// An estimate charged locally is not thereby a measured provider receipt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkUsageV8 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<u64>")]
    pub calls: Option<Value>,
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

impl WorkUsageV8 {
    /// Preserve each known/unknown dimension without the legacy one-call default.
    /// Callers apply the actual parent's conservative unknown-charge policy.
    /// Counts above a hold remain observable; they are never clamped here.
    pub fn dimensions(&self) -> BudgetDimensions {
        BudgetDimensions {
            calls: WorkUsage::count(&self.calls),
            input_tokens: WorkUsage::count(&self.input_tokens),
            output_tokens: WorkUsage::count(&self.output_tokens),
            wall_clock_seconds: WorkUsage::count(&self.wall_clock_seconds),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WorkReport, WorkReportV7};
    use serde_json::json;

    /// Channel8 adds only the independent optional call count to the authored
    /// channel7 report contract. No exported file is needed for this check.
    #[test]
    fn channel_8_schema_adds_only_optional_calls() {
        let previous = serde_json::to_value(schemars::schema_for!(WorkReportV7)).unwrap();
        let current = serde_json::to_value(schemars::schema_for!(WorkReportV8)).unwrap();
        let calls = &current["$defs"]["WorkUsageV8"]["properties"]["calls"];
        assert_eq!(calls["type"], json!(["integer", "null"]));
        assert_eq!(calls["minimum"], json!(0));
        assert!(!current["$defs"]["WorkUsageV8"]["required"]
            .as_array()
            .is_some_and(|fields| fields.contains(&json!("calls"))));

        fn wire(value: &Value) -> Value {
            match value {
                Value::Object(map) => Value::Object(
                    map.iter()
                        .filter(|(key, _)| key.as_str() != "description" && key.as_str() != "title")
                        .map(|(key, value)| {
                            (key.replace("WorkUsageV8", "WorkUsageV7"), wire(value))
                        })
                        .collect(),
                ),
                Value::Array(values) => Value::Array(values.iter().map(wire).collect()),
                Value::String(value) => {
                    Value::String(value.replace("#/$defs/WorkUsageV8", "#/$defs/WorkUsageV7"))
                }
                _ => value.clone(),
            }
        }
        let mut without_calls = current.clone();
        without_calls["$defs"]["WorkUsageV8"]["properties"]
            .as_object_mut()
            .unwrap()
            .remove("calls");
        assert_eq!(
            wire(&without_calls),
            wire(&previous),
            "only optional calls changes the wire vocabulary"
        );
    }

    /// Export just the current work pair without compiling the server or
    /// requiring its fourteen other current exports. The server's schema tests
    /// retain the envelope/historical comparisons.
    #[test]
    #[ignore = "writes the current work schemas; never stage these outputs"]
    fn write_channel_8_work_schemas() {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;

        let root = crate::repository_root().expect("run the exporter inside the repository");
        #[cfg(unix)]
        let source_device = std::fs::metadata(&root).unwrap().dev();
        let mut dir = root;
        for component in ["crates", "reasonbraid-server", "schema", "node-channel"] {
            dir.push(component);
            let metadata = match std::fs::symlink_metadata(&dir) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    std::fs::create_dir(&dir).unwrap();
                    std::fs::symlink_metadata(&dir).unwrap()
                }
                Err(error) => panic!("inspect schema directory: {error}"),
            };
            assert!(metadata.is_dir(), "schema directory must be real");
            match std::fs::symlink_metadata(dir.join(".git")) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                _ => panic!("schema directory crosses a Git repository boundary"),
            }
            #[cfg(unix)]
            assert_eq!(
                metadata.dev(),
                source_device,
                "schema directory left the volume"
            );
        }
        for (name, schema) in [
            ("work-report", schemars::schema_for!(WorkReportV8)),
            ("work-item", schemars::schema_for!(crate::WorkItem)),
        ] {
            let path = dir.join(format!("{name}.schema.json"));
            match std::fs::symlink_metadata(&path) {
                Ok(metadata) => {
                    assert!(metadata.is_file(), "schema output must be a regular file");
                    #[cfg(unix)]
                    assert_eq!(
                        metadata.dev(),
                        source_device,
                        "schema output left the volume"
                    );
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => panic!("inspect schema output: {error}"),
            }
            std::fs::write(
                path,
                format!("{}\n", serde_json::to_string_pretty(&schema).unwrap()),
            )
            .unwrap();
        }
    }

    #[test]
    fn counted_success_and_failure_preserve_calls_without_extending_old_readers() {
        let usage = json!({"calls":3,"input_tokens":7,"output_tokens":0,"wall_clock_seconds":2});
        let result = json!({"kind":"work_result","command_id":"physical_A","content":"answer","usage":usage});
        let failure = json!({"kind":"work_failed","command_id":"physical_A","attempt_id":"patt_A","reason":"failed after work","usage":usage});
        for payload in [result, failure] {
            let report: WorkReportV8 = serde_json::from_value(payload.clone()).unwrap();
            assert_eq!(report.command_id(), "physical_A");
            assert_eq!(serde_json::to_value(&report).unwrap(), payload);
            let dimensions = match report {
                WorkReportV8::WorkResult(result) => result.usage.unwrap().dimensions(),
                WorkReportV8::WorkFailed(failure) => failure.usage.unwrap().dimensions(),
                _ => panic!("usage report"),
            };
            assert_eq!(
                dimensions,
                BudgetDimensions {
                    calls: Some(3),
                    input_tokens: Some(7),
                    output_tokens: Some(0),
                    wall_clock_seconds: Some(2),
                }
            );
            assert!(serde_json::from_value::<WorkReportV7>(payload.clone()).is_err());
            assert!(serde_json::from_value::<WorkReport>(payload.clone()).is_err());
            for field in [
                "reservation_id",
                "cost",
                "confidence",
                "accounting_authority",
            ] {
                let mut forged = payload.clone();
                forged[field] = json!("not authority");
                assert!(serde_json::from_value::<WorkReportV8>(forged).is_err());
            }
        }
    }

    #[test]
    fn absent_invalid_zero_and_overrun_calls_stay_independent() {
        let hold = BudgetDimensions {
            calls: Some(5),
            input_tokens: Some(500),
            output_tokens: Some(600),
            wall_clock_seconds: Some(90),
        };
        for (calls, expected) in [
            (None, 5),
            (Some(Value::Null), 5),
            (Some(json!(-1)), 5),
            (Some(json!(1.5)), 5),
            (Some(json!("3")), 5),
            (Some(json!(true)), 5),
            (Some(json!({"count":3})), 5),
            (Some(json!(0)), 0),
            (Some(json!(3)), 3),
            (Some(json!(8)), 8),
            (Some(json!(u64::MAX)), u64::MAX),
        ] {
            let mut value = json!({"input_tokens":0,"wall_clock_seconds":2});
            if let Some(calls) = calls {
                value["calls"] = calls;
            }
            let usage: WorkUsageV8 = serde_json::from_value(value).unwrap();
            assert_eq!(
                usage.dimensions().unknown_charged_at(&hold),
                BudgetDimensions {
                    calls: Some(expected),
                    input_tokens: Some(0),
                    output_tokens: Some(600),
                    wall_clock_seconds: Some(2),
                }
            );
        }
        assert_eq!(
            WorkUsageV8::default()
                .dimensions()
                .unknown_charged_at(&hold),
            hold
        );
        for field in ["cost", "confidence", "reservation_id"] {
            assert!(serde_json::from_value::<WorkUsageV8>(json!({field:0})).is_err());
        }
    }
}
