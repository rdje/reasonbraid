//! The work a node is handed and the report it sends back (`PHASE-8.6.5.2`).
//!
//! Two payloads ride inside the node channel's messages: the work item a polled
//! command carries, and the report a node submits as an event's payload. Both were
//! built and read by hand as untyped JSON, so the channel's published schemas typed
//! each `payload` as any JSON and an implementation written without this
//! repository could not see either shape (`docs/decisions/2026-10-02_the-independent-node-census.md`).
//! They are types now: the server builds the work item and reads the report through
//! them, the Rust node builds its reports through them, and the server crate
//! publishes a schema generated from each, held to it by a test.
//!
//! ⚠️ The doc comments on these types ARE the published schemas' descriptions, so
//! they speak to someone without this repository; provenance stays in `//`
//! comments.
//!
//! ⛔ A report is strict, as every channel message is (ADR-036): a field the
//! server does not read is refused. Four are the exception, accepted and ignored
//! and never published: `work_kind` and `reservation_id` on a result, and `cost`
//! and `confidence` in its usage, which the Rust node sent before this module
//! existed and the server never read. A node built before 2026-10-02 still sends
//! them, and channel version 6 keeps serving it; the next channel version drops
//! them.

use crate::budget::ReservationReference;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What a work item asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkKind {
    /// Answer the thread: the result becomes the role's contribution.
    Contribute,
    /// Revise the role's challenged contribution. `target_event_id` names the
    /// challenge, whose own target names that contribution; the result is a revision.
    Revise,
}

impl WorkKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Contribute => "contribute",
            Self::Revise => "revise",
        }
    }
}

/// One unit of thread work the server hands a node: the `payload` of a command a
/// poll returns. The node acts as `agent_role`, and reports with a `work_result`
/// (or gives the work up with a `work_dead_lettered`) naming the command's
/// `command_id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkItem {
    pub kind: WorkKind,
    /// The agent role the work is for. The node acts as this role, and the
    /// result is that role's.
    pub agent_role: String,
    /// The thread's subject.
    pub subject: String,
    /// The thread's objective: what an answer is for.
    pub objective: String,
    /// The budget the server holds for this work. A node contacts no provider
    /// without one that is still held: null means the server refused to reserve,
    /// and `reservation_reason` says why.
    pub reservation: Option<ReservationReference>,
    /// Why there is no reservation; null when there is one.
    pub reservation_reason: Option<String>,
    /// Whether the node may run an attempt again when the outcome of an earlier
    /// one is unknown, at the risk of the provider running it twice. Ordinary
    /// dispatch sends `false`; an administrator's explicit possible-duplicate
    /// authorization sends `true` with a fresh command and reservation.
    pub allow_possible_duplicate: bool,
    /// For `revise`, the challenge event id; that challenge identifies the
    /// contribution to revise. Absent for `contribute`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_event_id: Option<String>,
}

/// What a node reports about a work item: the `payload` of an event it submits.
/// `kind` says which report it is. A report the server cannot read is answered
/// in the event's receipt, under `refused`, and changes nothing else, so a
/// corrected report can follow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkReport {
    // Boxed: a result carries its content, usage and runs, several times a dead
    // letter's size (`clippy::large_enum_variant`). The wire and the schema are
    // the same either way.
    WorkResult(Box<WorkResult>),
    WorkDeadLettered(WorkDeadLettered),
}

impl WorkReport {
    /// The command the report is about.
    pub fn command_id(&self) -> &str {
        match self {
            Self::WorkResult(result) => &result.command_id,
            Self::WorkDeadLettered(dead) => &dead.command_id,
        }
    }
}

/// The work's answer, sent once an attempt completed. The server folds `content`
/// into the thread as the role's contribution or revision, and settles the
/// reservation against `usage`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkResult {
    /// The `command_id` of the polled command whose work this is.
    pub command_id: String,
    /// The answer.
    pub content: String,
    /// What the attempt used. Absent or null means nothing was measured, and the
    /// server then charges the whole reservation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<WorkUsage>,
    /// The node's own id for the attempt, recorded with the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    /// Where the node replaced a U+0000 in `content`, which the server cannot
    /// store, with U+FFFD: runs of `[start, length]` over the content's Unicode
    /// scalars, in order, none empty or touching the one before, covering only
    /// U+FFFD. The server checks the runs against `content` and refuses a result
    /// whose runs do not hold. Absent when nothing was replaced.
    // Read as JSON and forwarded as the node stated it, so the command validates
    // it like any author's claim and a stored result's hash never changes with
    // how it was parsed (`SIGNOFF-REPAIR.4.4.10.3.1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<[u64; 2]>>")]
    pub nul_positions: Option<Value>,
    // Accepted and ignored, never published: see the module notes.
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub work_kind: Option<Value>,
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub reservation_id: Option<Value>,
}

/// The node gave the work up and will not run it again. The server takes the
/// command out of delivery, recording `reason`; it never does so for a command
/// whose result it already received.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkDeadLettered {
    /// The `command_id` of the polled command whose work this is.
    pub command_id: String,
    /// Why the node gave it up. `retry_requires_authorization` says an attempt's
    /// outcome is unknown, so the provider may have run it: the server then keeps
    /// the reservation counted.
    pub reason: String,
    /// The attempt the report is about, when there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
}

/// What an attempt used. Each count is a whole number; a count that is absent,
/// null or anything but a whole number is charged at the reserved amount, never
/// as nothing spent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkUsage {
    /// Tokens sent to the provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<u64>")]
    pub input_tokens: Option<Value>,
    /// Tokens the provider returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<u64>")]
    pub output_tokens: Option<Value>,
    /// Seconds the attempt took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<u64>")]
    pub wall_clock_seconds: Option<Value>,
    // `SIGNOFF-REPAIR.11.62`: the counts are read as JSON so a malformed one is
    // charged at the hold rather than refusing the whole result. The two below
    // are accepted and ignored, never published: see the module notes.
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub cost: Option<Value>,
    #[serde(default, skip_serializing)]
    #[schemars(skip)]
    pub confidence: Option<Value>,
}

impl WorkUsage {
    /// A count as a whole number, or `None` where it is unknown.
    pub fn count(value: &Option<Value>) -> Option<u64> {
        value.as_ref().and_then(Value::as_u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_report_is_read_by_its_kind_and_refuses_what_it_does_not_know() {
        let result: WorkReport = serde_json::from_value(json!({
            "kind": "work_result", "command_id": "work_1", "content": "an answer",
            "usage": {"input_tokens": 3, "output_tokens": 5, "wall_clock_seconds": 2},
            "attempt_id": "att_1"
        }))
        .unwrap();
        assert_eq!(result.command_id(), "work_1");
        let dead: WorkReport = serde_json::from_value(json!({
            "kind": "work_dead_lettered", "command_id": "work_2",
            "reason": "retry_requires_authorization"
        }))
        .unwrap();
        assert!(
            matches!(dead, WorkReport::WorkDeadLettered(ref d) if d.reason == "retry_requires_authorization")
        );
        for refused in [
            json!({"kind": "work_result", "command_id": "w", "content": "c", "colour": "red"}),
            json!({"kind": "work_result", "command_id": "w", "content": "c", "usage": {"tokens": 1}}),
            json!({"kind": "work_result", "command_id": "w"}),
            json!({"kind": "work_dead_lettered", "command_id": "w"}),
            json!({"kind": "work_finished", "command_id": "w"}),
        ] {
            assert!(
                serde_json::from_value::<WorkReport>(refused.clone()).is_err(),
                "accepted: {refused}"
            );
        }
    }

    /// The four fields the Rust node sent before the report was typed are
    /// accepted, ignored, and never written back out.
    #[test]
    fn an_older_nodes_extra_fields_are_accepted_and_never_sent() {
        let older = json!({
            "kind": "work_result", "work_kind": "contribute", "command_id": "work_1",
            "reservation_id": "res_1", "attempt_id": "att_1", "content": "an answer",
            "usage": {"input_tokens": 3, "output_tokens": 5, "cost": null,
                      "confidence": "exact", "wall_clock_seconds": 2}
        });
        let report: WorkReport = serde_json::from_value(older).unwrap();
        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            json!({
                "kind": "work_result", "command_id": "work_1", "attempt_id": "att_1",
                "content": "an answer",
                "usage": {"input_tokens": 3, "output_tokens": 5, "wall_clock_seconds": 2}
            })
        );
    }

    /// A count that is not a whole number does not refuse the result: it is
    /// unknown, and charged at the hold.
    #[test]
    fn a_malformed_count_is_unknown_not_refused() {
        let report: WorkReport = serde_json::from_value(json!({
            "kind": "work_result", "command_id": "w", "content": "c",
            "usage": {"input_tokens": -1, "output_tokens": "many", "wall_clock_seconds": 1.5}
        }))
        .unwrap();
        let WorkReport::WorkResult(result) = report else {
            panic!("a result")
        };
        let usage = result.usage.unwrap();
        assert_eq!(
            (
                WorkUsage::count(&usage.input_tokens),
                WorkUsage::count(&usage.output_tokens),
                WorkUsage::count(&usage.wall_clock_seconds)
            ),
            (None, None, None)
        );
    }
}
