//! One version-aware decoder. Domain projection and accounting stay separate so
//! projecting an answer never drops channel8's independent call dimension.
use reasonbraid_core::{
    BudgetDimensions, WorkDeadLettered, WorkFailure, WorkFailureV8, WorkReport, WorkReportV7,
    WorkReportV8, WorkResult, WorkUsage,
};
use serde::de::Error as _;
use serde_json::Value;

pub(super) enum Report {
    Result {
        result: Box<WorkResult>,
        reported: BudgetDimensions,
    },
    DeadLetter(WorkDeadLettered),
    Failed(Box<Failure>),
}

pub(super) struct Failure {
    pub command_id: String,
    pub attempt_id: String,
    pub reason: String,
    /// Exact typed failure body for its existing physical idempotency hash.
    pub hash_body: Value,
    pub reported: BudgetDimensions,
}

fn legacy_usage(usage: Option<&WorkUsage>) -> BudgetDimensions {
    let count = |field: fn(&WorkUsage) -> &Option<Value>| {
        usage.and_then(|usage| WorkUsage::count(field(usage)))
    };
    BudgetDimensions::attempt_usage(
        count(|usage| &usage.input_tokens),
        count(|usage| &usage.output_tokens),
        count(|usage| &usage.wall_clock_seconds),
    )
}

fn legacy_result(result: Box<WorkResult>) -> Report {
    let reported = legacy_usage(result.usage.as_ref());
    Report::Result { result, reported }
}

fn legacy_failure(failure: WorkFailure) -> Result<Report, serde_json::Error> {
    let hash_body = serde_json::to_value(&failure)?;
    let usage: Option<WorkUsage> = failure.usage.map(Into::into);
    Ok(Report::Failed(Box::new(Failure {
        command_id: failure.command_id,
        attempt_id: failure.attempt_id,
        reason: failure.reason,
        hash_body,
        reported: legacy_usage(usage.as_ref()),
    })))
}

fn counted_failure(failure: WorkFailureV8) -> Result<Report, serde_json::Error> {
    let hash_body = serde_json::to_value(&failure)?;
    let reported = failure
        .usage
        .as_ref()
        .map(|usage| usage.dimensions())
        .unwrap_or_default();
    Ok(Report::Failed(Box::new(Failure {
        command_id: failure.command_id,
        attempt_id: failure.attempt_id,
        reason: failure.reason,
        hash_body,
        reported,
    })))
}

/// The network boundary independently checks the served version window. Keeping
/// the version explicit here prevents a count-free v8 report acquiring v7's1.
pub(super) fn read(payload: &Value, version: u32) -> Result<Report, serde_json::Error> {
    match version {
        8 => match serde_json::from_value::<WorkReportV8>(payload.clone())? {
            WorkReportV8::WorkResult(result) => {
                let reported = result
                    .usage
                    .as_ref()
                    .map(|usage| usage.dimensions())
                    .unwrap_or_default();
                // Only non-accounting inputs enter the legacy domain fold.
                // All four accounting dimensions travel alongside it above.
                let result = Box::new(WorkResult {
                    command_id: result.command_id,
                    content: result.content,
                    attempt_id: result.attempt_id,
                    nul_positions: result.nul_positions,
                    ..Default::default()
                });
                Ok(Report::Result { result, reported })
            }
            WorkReportV8::WorkDeadLettered(dead) => Ok(Report::DeadLetter(dead)),
            WorkReportV8::WorkFailed(failure) => counted_failure(failure),
        },
        7 => match serde_json::from_value::<WorkReportV7>(payload.clone())? {
            WorkReportV7::WorkResult(result) => Ok(legacy_result(Box::new((*result).into()))),
            WorkReportV7::WorkDeadLettered(dead) => Ok(Report::DeadLetter(dead)),
            WorkReportV7::WorkFailed(failure) => legacy_failure(failure),
        },
        6 => match serde_json::from_value::<WorkReport>(payload.clone())? {
            WorkReport::WorkResult(result) => Ok(legacy_result(result)),
            WorkReport::WorkDeadLettered(dead) => Ok(Report::DeadLetter(dead)),
        },
        _ => Err(serde_json::Error::custom("unsupported work report version")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn counted_result_and_failure_keep_all_dimensions_and_the_failure_hash_body() {
        let usage = json!({"calls":3,"input_tokens":2,"output_tokens":0,"wall_clock_seconds":4});
        let expected = BudgetDimensions {
            calls: Some(3),
            input_tokens: Some(2),
            output_tokens: Some(0),
            wall_clock_seconds: Some(4),
        };
        let result = json!({"kind":"work_result","command_id":"physical_A","content":"answer","usage":usage});
        let Report::Result {
            result: domain,
            reported,
        } = read(&result, 8).unwrap()
        else {
            panic!("result")
        };
        assert_eq!(domain.command_id, "physical_A");
        assert_eq!(domain.content, "answer");
        assert_eq!(reported, expected);
        assert!(read(&result, 7).is_err());
        assert!(read(&result, 6).is_err());
        let failure = json!({"kind":"work_failed","command_id":"physical_A","attempt_id":"patt_A","reason":"known","usage":usage});
        let Report::Failed(parsed) = read(&failure, 8).unwrap() else {
            panic!("failure")
        };
        assert_eq!(parsed.reported, expected);
        let mut body = failure.clone();
        body.as_object_mut().unwrap().remove("kind");
        assert_eq!(
            parsed.hash_body, body,
            "calls must remain in the physical failure hash"
        );
        assert!(read(&failure, 7).is_err());
    }

    #[test]
    fn versioned_missing_calls_preserve_legacy_one_and_counted_unknown_semantics() {
        let payload = json!({"kind":"work_result","command_id":"physical_A","content":"answer"});
        for (version, calls) in [(6, Some(1)), (7, Some(1)), (8, None)] {
            let Report::Result { reported, .. } = read(&payload, version).unwrap() else {
                panic!("result")
            };
            assert_eq!(reported.calls, calls);
            assert_eq!(reported.input_tokens, None);
        }
        let failure = json!({"kind":"work_failed","command_id":"physical_A","attempt_id":"patt_A","reason":"known","usage":{"output_tokens":2}});
        let WorkReportV7::WorkFailed(original) = serde_json::from_value(failure.clone()).unwrap()
        else {
            panic!("failure")
        };
        let Report::Failed(parsed) = read(&failure, 7).unwrap() else {
            panic!("failure")
        };
        assert_eq!(parsed.hash_body, serde_json::to_value(original).unwrap());
        assert_eq!(parsed.reported.calls, Some(1));
        assert_eq!(parsed.reported.output_tokens, Some(2));
        assert!(read(&failure, 6).is_err());
        assert!(read(&payload, 99).is_err());
    }

    #[test]
    fn counted_unknown_zero_and_overrun_reach_conservative_parent_settlement() {
        let hold = BudgetDimensions {
            calls: Some(5),
            input_tokens: Some(10),
            output_tokens: Some(20),
            wall_clock_seconds: Some(30),
        };
        for (calls, expected) in [
            (Value::Null, 5),
            (json!(-1), 5),
            (json!("3"), 5),
            (json!(0), 0),
            (json!(3), 3),
            (json!(8), 8),
        ] {
            let payload = json!({"kind":"work_result","command_id":"physical_A","content":"answer","usage":{"calls":calls,"input_tokens":0}});
            let Report::Result { reported, .. } = read(&payload, 8).unwrap() else {
                panic!("result")
            };
            assert_eq!(
                reported.unknown_charged_at(&hold),
                BudgetDimensions {
                    calls: Some(expected),
                    input_tokens: Some(0),
                    ..hold
                }
            );
        }
    }
}
