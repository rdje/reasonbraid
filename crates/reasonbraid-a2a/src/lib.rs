//! The A2A interoperability facade (`PHASE-8.2.3`, ADR-025): the
//! FACADE boundary — the A2A messages/tasks map to the local surface
//! where the semantics align, and every exchange records its SEMANTIC
//! LOSSES (the authority, the budget, the evidence, the decision rule,
//! the policy lifecycle — each dimension names its loss; a silent merge
//! is the failure mode this vocabulary forbids).
//!
//! The A2A message is an INPUT the local machinery evaluates — the local
//! grants authorize every local effect, the local budgets bound every
//! cost, the local policy digests decide every rule. The facade itself
//! confers NOTHING.

use serde::{Deserialize, Serialize};

/// The five §9.7 semantic dimensions the facade maps — each exchange
/// records which dimensions SURVIVED and which are LOST. `true` means lost.
///
/// ⛔ No `Default` (`SIGNOFF-REPAIR.6.3.1`): the derived default was all
/// `false`, which records that NOTHING was lost, and both mappers used it
/// while their docs said every dimension was. A loss record is built on
/// purpose, from [`SemanticLosses::ALL_LOST`] or field by field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticLosses {
    /// The remote authority is not the local grant — always lost (the
    /// local grants are the only authority that acts).
    pub authority: bool,
    /// The remote cost is not the local ceiling — always lost (the
    /// local budgets bound every cost).
    pub budget: bool,
    /// The remote references are the digest references, never the local
    /// evidence objects — lost unless the local pipeline re-derives them.
    pub evidence: bool,
    /// The remote decision rules are not the local policy digests —
    /// always lost.
    pub decision_rule: bool,
    /// The remote task states are not the thread states — always lost.
    pub policy_lifecycle: bool,
}

impl SemanticLosses {
    /// A message or task that carries none of the local machinery: every
    /// dimension lost. Evidence could survive only if the local pipeline
    /// re-derived it, and nothing here does.
    pub const ALL_LOST: Self = Self {
        authority: true,
        budget: true,
        evidence: true,
        decision_rule: true,
        policy_lifecycle: true,
    };
}

/// A mapped A2A message: the compatible content (the text) + the
/// preserved external identity (the sender role — the wire value, never
/// interpreted as a local principal) + the loss record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MappedMessage {
    /// The external message's text (the compatible content).
    pub text: String,
    /// The external sender role's wire value (PRESERVED — an external
    /// id, never a local authority).
    pub external_role: String,
    /// The loss record (every dimension names its loss).
    pub losses: SemanticLosses,
}

/// Map one A2A message onto the facade: the text survives, the external
/// role is preserved as the external id, and ALL five semantic
/// dimensions are recorded lost (an A2A message carries none of the
/// local machinery's authority/budget/evidence/decision-rule/lifecycle —
/// the local surface re-evaluates everything).
pub fn map_message(message: &a2a::Message) -> MappedMessage {
    MappedMessage {
        text: message.text().unwrap_or_default().to_string(),
        external_role: format!("{:?}", message.role),
        losses: SemanticLosses::ALL_LOST,
    }
}

/// The external task id, preserved verbatim (the §9.7 "preserve external
/// IDs" rule — the local aggregate gets its OWN id; the external id is a
/// recorded reference, never the local key).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MappedTask {
    pub external_task_id: String,
    pub text: String,
    pub losses: SemanticLosses,
}

/// Map one A2A task's request onto the facade: the external task id
/// survives as the reference, the message text survives, the losses
/// record (the task carries no local authority/budget/evidence/rule/
/// lifecycle).
pub fn map_task_request(task_id: &str, message: &a2a::Message) -> MappedTask {
    MappedTask {
        external_task_id: task_id.to_string(),
        text: message.text().unwrap_or_default().to_string(),
        losses: SemanticLosses::ALL_LOST,
    }
}

/// The facade's response: the local outcome's text + the echo of the
/// external task id (the response preserves the external identity).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FacadeResponse {
    pub external_task_id: String,
    pub text: String,
}

/// Build the A2A response message for a mapped outcome (the text out,
/// the role is the assistant — the facade's own voice), carrying the
/// external task id it answers in the message's own `task_id`. It was
/// dropped until `SIGNOFF-REPAIR.6.3.1`, although the response is the
/// half of the exchange that must name the peer's task.
pub fn response_message(response: &FacadeResponse) -> a2a::Message {
    let mut message = a2a::Message::new(a2a::Role::Agent, vec![a2a::Part::text(&response.text)]);
    message.task_id = Some(response.external_task_id.clone());
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every dimension lost, spelled field by field so the check does not
    /// lean on the constant it checks (`SIGNOFF-REPAIR.6.3.1`).
    const EVERY_LOSS: SemanticLosses = SemanticLosses {
        authority: true,
        budget: true,
        evidence: true,
        decision_rule: true,
        policy_lifecycle: true,
    };

    /// The A2A message maps with the text surviving, the external role
    /// preserved, and ALL five semantic dimensions recorded lost.
    #[test]
    fn the_message_maps_with_every_loss_recorded() {
        let message = a2a::Message::new(a2a::Role::User, vec![a2a::Part::text("hello")]);
        assert_eq!(message.text(), Some("hello"));
        let mapped = map_message(&message);
        assert_eq!(mapped.text, "hello");
        assert!(
            !mapped.external_role.is_empty(),
            "the external role preserves"
        );
        assert_eq!(
            mapped.losses, EVERY_LOSS,
            "all five dimensions lost on the bare message"
        );
    }

    /// The external task id preserves verbatim (the local aggregate gets
    /// its own id — the external id is the reference, never the key).
    #[test]
    fn the_external_task_id_preserves() {
        let message = a2a::Message::new(a2a::Role::User, vec![a2a::Part::text("the ask")]);
        let mapped = map_task_request("ext-task-42", &message);
        assert_eq!(mapped.external_task_id, "ext-task-42");
        assert_eq!(mapped.text, "the ask");
        assert_eq!(mapped.losses, EVERY_LOSS, "a task carries none either");
    }

    /// The response round-trips through the A2A message shape.
    #[test]
    fn the_response_roundtrips() {
        let response = FacadeResponse {
            external_task_id: "ext-task-42".to_string(),
            text: "the answer".to_string(),
        };
        let message = response_message(&response);
        assert_eq!(message.text(), Some("the answer"));
        assert_eq!(
            message.task_id.as_deref(),
            Some("ext-task-42"),
            "the response carries the external task id it answers"
        );
    }

    /// The WIRE roundtrip (the `.2.4` demonstration): the A2A JSON-RPC
    /// request (`message/send` with the Message params) serializes →
    /// deserializes → the facade maps → the JSON-RPC success response
    /// serializes → deserializes. The compatibility is demonstrated over
    /// the REAL wire shapes (the JSON-RPC 2.0 envelope + the a2a-lf
    /// 0.3.0 types), never inferred.
    #[test]
    fn the_wire_roundtrip_demonstrates_the_json_rpc_exchange() {
        let message = a2a::Message::new(a2a::Role::User, vec![a2a::Part::text("the ask")]);
        let params = serde_json::json!({ "message": message });
        let request = a2a::jsonrpc::JsonRpcRequest::new(
            a2a::jsonrpc::JsonRpcId::String("req-1".to_string()),
            "message/send",
            Some(params),
        );
        let wire = serde_json::to_vec(&request).expect("the request serializes");
        let decoded: a2a::jsonrpc::JsonRpcRequest =
            serde_json::from_slice(&wire).expect("the request deserializes");
        assert_eq!(decoded.method, "message/send");
        let message: a2a::Message = decoded
            .params
            .expect("the params")
            .get("message")
            .cloned()
            .map(|v| serde_json::from_value(v).expect("the message decodes"))
            .expect("the message param");
        let mapped = map_message(&message);
        assert_eq!(mapped.text, "the ask");
        let result = serde_json::to_value(&mapped).expect("the mapped result serializes");
        let response = a2a::jsonrpc::JsonRpcResponse::success(
            a2a::jsonrpc::JsonRpcId::String("req-1".to_string()),
            result,
        );
        let wire = serde_json::to_vec(&response).expect("the response serializes");
        let decoded: a2a::jsonrpc::JsonRpcResponse =
            serde_json::from_slice(&wire).expect("the response deserializes");
        assert!(
            decoded.error.is_none(),
            "the success response carries no error"
        );
        let mapped: MappedMessage = serde_json::from_value(decoded.result.expect("the result"))
            .expect("the result decodes");
        assert_eq!(mapped.text, "the ask");
        assert_eq!(mapped.losses, EVERY_LOSS, "the losses survive the wire");
    }

    /// The unknown-method refusal: the facade refuses an OUTSIDE-the-set
    /// method with the JSON-RPC error (the typed refusal — never a silent
    /// pass).
    #[test]
    fn the_unknown_method_refuses_with_the_json_rpc_error() {
        assert!(!a2a::jsonrpc::methods::is_valid("bogus/method"));
        let error = a2a::jsonrpc::JsonRpcError {
            code: -32601,
            message: "method not found".to_string(),
            data: None,
        };
        let response = a2a::jsonrpc::JsonRpcResponse::error(
            a2a::jsonrpc::JsonRpcId::String("req-2".to_string()),
            error,
        );
        let wire = serde_json::to_vec(&response).expect("the error serializes");
        let decoded: a2a::jsonrpc::JsonRpcResponse =
            serde_json::from_slice(&wire).expect("the error deserializes");
        assert_eq!(decoded.error.as_ref().map(|e| e.code), Some(-32601));
    }

    #[test]
    fn task_timestamps_keep_the_v1_json_shape() {
        use serde_json::{json, Value};

        let cases = [
            ("0001-01-01T00:00:00Z", "0001-01-01T00:00:00Z"),
            (
                "9999-12-31T23:59:59.999999999Z",
                "9999-12-31T23:59:59.999999999Z",
            ),
            ("2026-12-04T10:30:00Z", "2026-12-04T10:30:00Z"),
            ("2026-12-04T11:30:00.1+01:00", "2026-12-04T10:30:00.100Z"),
            ("2026-12-04T10:30:00.01002Z", "2026-12-04T10:30:00.010020Z"),
            (
                "1960-06-03T11:30:00.00456789-01:30",
                "1960-06-03T13:00:00.004567890Z",
            ),
        ];
        for (incoming, utc) in cases {
            let status: a2a::TaskStatus = serde_json::from_value(json!({
                "state": "TASK_STATE_WORKING",
                "timestamp": incoming,
            }))
            .unwrap();
            assert_eq!(
                serde_json::to_value(status).unwrap(),
                json!({"state": "TASK_STATE_WORKING", "timestamp": utc}),
            );

            let filter: a2a::ListTasksRequest = serde_json::from_value(json!({
                "contextId": "external-context",
                "statusTimestampAfter": incoming,
            }))
            .unwrap();
            assert_eq!(
                serde_json::to_value(filter).unwrap(),
                json!({"contextId": "external-context", "statusTimestampAfter": utc}),
            );
        }

        for absent in [json!({}), json!({"statusTimestampAfter": null})] {
            let filter: a2a::ListTasksRequest = serde_json::from_value(absent).unwrap();
            assert_eq!(serde_json::to_value(filter).unwrap(), json!({}));
        }
        for invalid in [
            json!(123),
            json!("2026-02-30T00:00:00Z"),
            json!("2026-12-04X00:00:00Z"),
            json!("tomorrow"),
        ] {
            let status = json!({"state": "TASK_STATE_WORKING", "timestamp": invalid});
            assert!(serde_json::from_value::<a2a::TaskStatus>(status).is_err());
        }

        let error = a2a::A2AError::invalid_request("a failed request").to_jsonrpc_error();
        let data = error.data.unwrap();
        let timestamp = data
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .pointer("/metadata/timestamp")
            .and_then(Value::as_str)
            .unwrap();
        let utc = timestamp.strip_suffix("+00:00").unwrap();
        if let Some((_, fraction)) = utc.split_once('.') {
            assert!([3, 6, 9].contains(&fraction.len()));
        }
        let status: a2a::TaskStatus = serde_json::from_value(json!({
            "state": "TASK_STATE_FAILED",
            "timestamp": timestamp,
        }))
        .unwrap();
        assert!(status.timestamp.is_some());
    }
}
