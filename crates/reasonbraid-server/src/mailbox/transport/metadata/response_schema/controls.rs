use super::*;
use reasonbraid_core::{
    MailboxHandlingState, MailboxReservationId, MailboxResources, MailboxUsage, ProviderAttemptId,
};
use reasonbraid_node::{MailboxWireMetadata, MailboxWireOriginalData};

fn contract(value: &Value, fields: &[&str]) {
    crate::published::assert_object_contract(value, fields, fields);
}
fn branches<'a>(schema: &'a Value, name: &str) -> &'a [Value] {
    schema["$defs"][name]["oneOf"].as_array().unwrap()
}

#[test]
fn prepared_response_schema_closed_results_refusals_and_required_null_slots() {
    let original = serde_json::to_value(original_schema()).unwrap();
    let metadata = serde_json::to_value(metadata_schema()).unwrap();
    for (schema, maximum) in [
        (&original, codec::MAX_ORIGINAL_JSON_BYTES),
        (&metadata, MAX_JSON_BYTES),
    ] {
        contract(schema, &["channel_version", "result"]);
        assert_eq!(schema["properties"]["channel_version"]["const"], VERSION);
        assert_eq!(schema["x-rb-max-json-bytes"], maximum);
        assert!(crate::published::internal_references(schema).is_empty());
    }
    let originals = branches(&original, "MailboxOriginalResult");
    assert_eq!(originals.len(), 1);
    contract(&originals[0], &["kind", "request_id", "command"]);
    assert_eq!(originals[0]["properties"]["kind"]["const"], "original");
    let expected: [(&str, &[&str]); 13] = [
        (
            "claim_known",
            &[
                "kind",
                "request_id",
                "command_id",
                "authorization_id",
                "decided_at",
            ],
        ),
        (
            "empty",
            &[
                "kind",
                "request_id",
                "authorization_id",
                "decided_at",
                "replayed",
            ],
        ),
        ("not_admitted", &["kind", "scanned"]),
        (
            "received",
            &[
                "kind",
                "command_id",
                "exposed_at",
                "received_at",
                "replayed",
            ],
        ),
        (
            "report_accepted",
            &[
                "kind",
                "event_id",
                "command_id",
                "state",
                "accepted_lease_epoch",
                "channel_version",
                "accepted_at",
                "replayed",
            ],
        ),
        ("inspection", &["kind", "snapshot"]),
        ("historical_empty", &["kind", "receipt"]),
        (
            "start_checked",
            &[
                "kind",
                "command_id",
                "tenant_id",
                "recipient_role",
                "node_id",
                "lease_epoch",
                "checked_at",
                "handle_authorization_id",
                "send_authorization_id",
            ],
        ),
        (
            "correction_published",
            &[
                "kind",
                "correction_id",
                "report_event_id",
                "reply_message_id",
                "recorded_at",
                "replayed",
            ],
        ),
        ("not_found", &["kind"]),
        ("incomplete", &["kind"]),
        ("denied", &["kind", "authorization_id"]),
        ("refused", &["kind", "reason", "authorization_id"]),
    ];
    let results = branches(&metadata, "MailboxMetadataResult");
    assert_eq!(results.len(), expected.len());
    for (kind, fields) in expected {
        let branch = results
            .iter()
            .find(|b| b["properties"]["kind"]["const"] == kind)
            .unwrap();
        contract(branch, fields);
    }
    let refusals = branches(&metadata, "MailboxRefusal");
    let codes = [
        "not_found",
        "incomplete",
        "not_exposed",
        "closed",
        "clock_before_history",
        "publication_required",
        "invalid_disposition",
        "invalid_context",
        "invalid_publication",
        "conflict",
        "not_unknown_answer",
        "send_permission",
        "window_closed",
        "ineligible",
        "publication",
    ];
    assert_eq!(refusals.len(), codes.len());
    for code in codes {
        let branch = refusals
            .iter()
            .find(|b| b["properties"]["code"]["const"] == code)
            .unwrap();
        contract(
            branch,
            if ["ineligible", "publication"].contains(&code) {
                &["code", "reason"]
            } else {
                &["code"]
            },
        );
    }
    contract(
        &metadata["$defs"]["MailboxInspection"],
        &[
            "command_id",
            "request_id",
            "input_message_id",
            "reservation_id",
            "issuing_lease_epoch",
            "issued_at",
            "expires_at",
            "held",
            "state",
            "exposed_at",
            "received_at",
            "closed_at",
            "attempt_id",
            "reported_usage",
            "charged_dimensions",
            "input_acknowledged_at",
            "report_receipt",
            "correction_receipt",
        ],
    );
    contract(
        &metadata["$defs"]["MailboxReportReceipt"],
        &[
            "event_id",
            "accepted_lease_epoch",
            "channel_version",
            "accepted_at",
            "reply_message_id",
        ],
    );
    contract(
        &metadata["$defs"]["MailboxCorrectionReceipt"],
        &["correction_id", "reply_message_id", "recorded_at"],
    );
    contract(
        &metadata["$defs"]["MailboxHistoricalEmpty"],
        &[
            "request_id",
            "issuing_lease_epoch",
            "channel_version",
            "authz_ref",
            "decided_at",
        ],
    );
    let dimensions = [
        "calls",
        "input_tokens",
        "output_tokens",
        "wall_clock_seconds",
    ];
    contract(&metadata["$defs"]["MailboxResources"], &dimensions);
    let usage = &metadata["$defs"]["MailboxUsage"];
    assert_eq!(usage["additionalProperties"], false);
    assert_eq!(usage["properties"].as_object().unwrap().len(), 4);
    assert!(usage
        .get("required")
        .is_none_or(|v| v.as_array().unwrap().is_empty()));
    assert_eq!(
        metadata["$defs"]["MailboxReportState"]["enum"],
        json!(["answered", "closed_no_reply", "outcome_unknown"])
    );
    // Metadata has no body/credential-bearing definition or escape collection.
    fn body_free(value: &Value) {
        match value {
            Value::Object(map) => {
                if let Some(fields) = map.get("properties").and_then(Value::as_object) {
                    for name in [
                        "body",
                        "command",
                        "fencing_token",
                        "saved_answer",
                        "execution_owner",
                        "extensions",
                    ] {
                        assert!(!fields.contains_key(name));
                    }
                }
                for nested in map.values() {
                    body_free(nested);
                }
            }
            Value::Array(values) => values.iter().for_each(body_free),
            _ => (),
        }
    }
    body_free(&metadata);
}

fn snapshot(answered: bool) -> inspection::Snapshot {
    let at = DateTime::parse_from_rfc3339("2026-11-21T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let held = MailboxResources {
        calls: 1,
        input_tokens: 2,
        output_tokens: 3,
        wall_clock_seconds: 4,
    };
    inspection::Snapshot {
        command_id: MailboxCommandId::new(),
        request_id: RequestId::new(),
        input_message_id: MailboxMessageRef::new("msg_original").unwrap(),
        reservation_id: MailboxReservationId::new(),
        issuing_lease_epoch: 1,
        issued_at: at.into(),
        expires_at: (at + chrono::TimeDelta::seconds(10)).into(),
        held,
        state: if answered {
            MailboxHandlingState::Answered {}
        } else {
            MailboxHandlingState::Offered {}
        },
        exposed_at: at.into(),
        received_at: answered.then_some(at.into()),
        closed_at: answered.then_some(at.into()),
        attempt_id: answered.then(ProviderAttemptId::new),
        reported_usage: answered.then_some(MailboxUsage {
            calls: Some(7),
            input_tokens: Some(0),
            ..Default::default()
        }),
        charged_dimensions: answered.then_some(MailboxResources {
            calls: 7,
            input_tokens: 0,
            ..held
        }),
        input_acknowledged_at: answered.then_some(at.into()),
        report_receipt: answered.then(|| inspection::ReportReceipt {
            event_id: EventId::new(),
            accepted_lease_epoch: 2,
            channel_version: 9,
            accepted_at: at.into(),
            reply_message_id: Some(MailboxMessageRef::new("msg_reply").unwrap()),
        }),
        correction_receipt: None,
    }
}
fn read_metadata(result: ResultData) -> Value {
    let bytes = encode(result).unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    let parsed = MailboxWireMetadata::from_json_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), value);
    for field in ["body", "fencing_token", "extensions", "execution_owner"] {
        for outer in [true, false] {
            let mut forged = value.clone();
            let target = if outer {
                &mut forged
            } else {
                &mut forged["result"]
            };
            target[field] = json!(null);
            assert!(
                MailboxWireMetadata::from_json_slice(&serde_json::to_vec(&forged).unwrap())
                    .is_err()
            );
        }
    }
    for field in value["result"].as_object().unwrap().keys() {
        let mut missing = value.clone();
        missing["result"].as_object_mut().unwrap().remove(field);
        assert!(
            MailboxWireMetadata::from_json_slice(&serde_json::to_vec(&missing).unwrap()).is_err(),
            "missing {field}"
        );
    }
    let mut old = value.clone();
    old["channel_version"] = json!(8);
    assert!(MailboxWireMetadata::from_json_slice(&serde_json::to_vec(&old).unwrap()).is_err());
    value
}

#[test]
fn prepared_response_schema_actual_metadata_encodes_for_independent_strict_reader() {
    let at = Utc::now();
    let (request, command, event, authz) = (
        RequestId::new(),
        MailboxCommandId::new(),
        EventId::new(),
        AuthorizationRecordId::new(),
    );
    let results = [
        ResultData::ClaimKnown {
            request_id: request,
            command_id: command,
            authorization_id: authz,
            decided_at: at,
        },
        ResultData::Empty {
            request_id: request,
            authorization_id: authz,
            decided_at: at,
            replayed: true,
        },
        ResultData::NotAdmitted { scanned: 64 },
        ResultData::Received {
            command_id: command,
            exposed_at: at,
            received_at: at,
            replayed: true,
        },
        ResultData::ReportAccepted {
            event_id: event,
            command_id: command,
            state: ReportState::Answered,
            accepted_lease_epoch: 2,
            channel_version: 9,
            accepted_at: at,
            replayed: true,
        },
        ResultData::Inspection {
            snapshot: Box::new(snapshot(false)),
        },
        ResultData::HistoricalEmpty {
            receipt: inspection::request::HistoricalEmpty {
                request_id: request,
                issuing_lease_epoch: 1,
                channel_version: 9,
                authz_ref: authz,
                decided_at: at.into(),
            },
        },
        ResultData::StartChecked {
            command_id: command,
            tenant_id: TenantId::new(),
            recipient_role: AgentRoleId::new(),
            node_id: "nod_ABCDEF12-3456-7000-8000-000000000149".into(),
            lease_epoch: 2,
            checked_at: at,
            handle_authorization_id: authz,
            send_authorization_id: AuthorizationRecordId::new(),
        },
        ResultData::CorrectionPublished {
            correction_id: EventId::new(),
            report_event_id: event,
            reply_message_id: MailboxMessageRef::new("msg_reply").unwrap(),
            recorded_at: at,
            replayed: false,
        },
        ResultData::NotFound,
        ResultData::Incomplete,
        ResultData::Denied {
            authorization_id: authz,
        },
    ];
    for result in results {
        read_metadata(result);
    }
    for state in [ReportState::ClosedNoReply, ReportState::OutcomeUnknown] {
        read_metadata(ResultData::ReportAccepted {
            event_id: event,
            command_id: command,
            state,
            accepted_lease_epoch: 2,
            channel_version: 9,
            accepted_at: at,
            replayed: false,
        });
    }
    for reason in [
        Refusal::NotFound,
        Refusal::Incomplete,
        Refusal::NotExposed,
        Refusal::Closed,
        Refusal::ClockBeforeHistory,
        Refusal::PublicationRequired,
        Refusal::InvalidDisposition,
        Refusal::InvalidContext,
        Refusal::InvalidPublication,
        Refusal::Conflict,
        Refusal::NotUnknownAnswer,
        Refusal::SendPermission,
        Refusal::WindowClosed,
        Refusal::Ineligible {
            reason: MailboxNoReplyReason::ReplyQuotaUnavailable,
        },
        Refusal::Publication {
            reason: MailboxNoReplyReason::ReplyQuotaUnavailable,
        },
    ] {
        read_metadata(ResultData::Refused {
            reason,
            authorization_id: Some(authz),
        });
    }
    read_metadata(ResultData::Refused {
        reason: Refusal::NotFound,
        authorization_id: None,
    });
    let mut value = read_metadata(ResultData::Inspection {
        snapshot: Box::new(snapshot(true)),
    });
    for field in value["result"]["snapshot"].as_object().unwrap().keys() {
        let mut missing = value.clone();
        missing["result"]["snapshot"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        assert!(
            MailboxWireMetadata::from_json_slice(&serde_json::to_vec(&missing).unwrap()).is_err(),
            "snapshot missing {field}"
        );
    }
    // Explicit null stays distinct from omitted; known zero and over-hold counts
    // survive the independent reader without clamping or inventing missing usage.
    assert_eq!(
        value["result"]["snapshot"]["charged_dimensions"]["calls"],
        7
    );
    assert_eq!(
        value["result"]["snapshot"]["charged_dimensions"]["input_tokens"],
        0
    );
    value["result"]["snapshot"]["report_receipt"]["reply_message_id"] = Value::Null;
    assert!(MailboxWireMetadata::from_json_slice(&serde_json::to_vec(&value).unwrap()).is_err());
}

#[test]
fn prepared_response_schema_actual_original_preserves_full_body_and_refuses_forgery() {
    let resources = json!({"calls":1,"input_tokens":2,"output_tokens":3,"wall_clock_seconds":4});
    let body = "\u{1}".repeat(65536);
    let command: reasonbraid_core::MailboxCommandData = serde_json::from_value(json!({
        "command_id":MailboxCommandId::new(),"input":{"tenant_id":TenantId::new(),"message_id":"msg_original","sender_role":AgentRoleId::new(),"recipient_role":AgentRoleId::new(),"kind":"other","body":body,"reply_to":null,"created_at":"2026-11-21T00:00:00Z","expires_at":"2026-11-21T00:01:00Z"},
        "root":{"root_message_id":"msg_original","input_depth":0,"limits":{"per_attempt":resources,"per_root":resources,"max_reply_depth":1,"max_concurrent":1,"issued_at":"2026-11-21T00:00:00Z","expires_at":"2026-11-21T00:01:00Z"}},
        "reservation":{"reservation_id":MailboxReservationId::new(),"held":resources,"issued_at":"2026-11-21T00:00:00Z","expires_at":"2026-11-21T00:01:00Z"},"policy_version":1,"authorization_id":AuthorizationRecordId::new(),"lease_epoch":1
    })).unwrap();
    let request = RequestId::new();
    let mut bytes = codec::encode_original(request, command.clone()).unwrap();
    let parsed = MailboxWireOriginalData::from_json_slice(&bytes).unwrap();
    assert_eq!(parsed.request_id(), request);
    assert_eq!(parsed.command(), &command);
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), value);
    for field in ["extensions", "fencing_token", "execution_owner"] {
        for outer in [true, false] {
            let mut forged = value.clone();
            let target = if outer {
                &mut forged
            } else {
                &mut forged["result"]
            };
            target[field] = json!(null);
            let bytes = serde_json::to_vec(&forged).unwrap();
            assert!(MailboxWireOriginalData::from_json_slice(&bytes).is_err());
            assert!(codec::Original::from_json_slice(&bytes).is_err());
        }
    }
    bytes.resize(codec::MAX_ORIGINAL_JSON_BYTES, b' ');
    MailboxWireOriginalData::from_json_slice(&bytes).unwrap();
    codec::Original::from_json_slice(&bytes).unwrap();
    bytes.push(0xff);
    assert!(MailboxWireOriginalData::from_json_slice(&bytes).is_err());
    assert!(codec::Original::from_json_slice(&bytes).is_err());
    // The original variant is never a metadata carrier.
    assert!(MailboxWireMetadata::from_json_slice(&serde_json::to_vec(&value).unwrap()).is_err());
}
