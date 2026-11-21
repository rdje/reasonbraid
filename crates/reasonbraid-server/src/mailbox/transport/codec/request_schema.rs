//! Prepared request publication from the actual closed server DTOs.
//! The active version window and HTTP mounting are separate prerequisites.
use super::*;
use schemars::{schema_for, Schema};
use serde_json::{json, Value};

pub(super) fn reason_schema(_generator: &mut schemars::SchemaGenerator) -> Schema {
    schemars::json_schema!({
        "type": "string", "minLength": 1,
        "maxLength": AdministrativeReason::MAX_BYTES,
        "x-rb-max-utf8-bytes": AdministrativeReason::MAX_BYTES,
        "allOf": [
            {"not": {"pattern": r"[\u0000-\u001f\u007f-\u009f]"}},
            {"pattern": r"[^\u0009-\u000d\u0020\u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]"}
        ],
        "description": "Submitted nonblank reason, at most1024 UTF-8 bytes, no control characters. Runtime additionally checks UTF-8 byte length; text is preserved exactly."
    })
}

fn schema() -> Schema {
    let mut schema = schema_for!(Parts);
    let object = schema.as_object_mut().expect("mailbox request object");
    object.insert("title".into(), json!("MailboxRequest"));
    object.insert(
        "description".into(),
        json!(
            "One channel9 mailbox intent bound to an original node lease. Credential, \
         authority, policy and custody checks remain independent. JSON Schema \
         lengths count characters; runtime additionally checks UTF-8 byte limits \
         and bounds the complete encoded frame before decoding."
        ),
    );
    object.insert("x-rb-max-json-bytes".into(), json!(MAX_REQUEST_JSON_BYTES));
    let properties = object
        .get_mut("properties")
        .unwrap()
        .as_object_mut()
        .unwrap();
    properties.insert(
        "channel_version".into(),
        json!({"type":"integer","const":VERSION}),
    );
    properties.insert(
        "lease_epoch".into(),
        json!({"type":"integer","minimum":1,"maximum":i64::MAX}),
    );
    properties.insert(
        "node_id".into(),
        json!({
            "maxLength":MAX_NODE_BYTES,
            "anyOf":[schema_for!(reasonbraid_core::NodeId), schema_for!(reasonbraid_core::AgentRoleId)],
            "description":"Node or Role identifier of the authenticated local node. Runtime validates the complete UUID spelling and preserves the submitted identity text."
        }),
    );
    properties.insert("fencing_token".into(), json!({
        "type":"string", "minLength":1, "maxLength":MAX_TOKEN_BYTES,
        "pattern":r"^[^\u0000]+$", "x-rb-max-utf8-bytes":MAX_TOKEN_BYTES,
        "description":"Exact token issued with this lease epoch; at most256 UTF-8 bytes, no U+0000."
    }));
    schema
}

#[test]
fn prepared_request_schema_names_exact_intents_fields_and_finite_bounds() {
    let value = serde_json::to_value(schema()).unwrap();
    let fields = [
        "channel_version",
        "node_id",
        "fencing_token",
        "lease_epoch",
        "operation",
    ];
    crate::published::assert_object_contract(&value, &fields, &fields);
    assert_eq!(value["properties"]["channel_version"]["const"], VERSION);
    assert_eq!(value["properties"]["lease_epoch"]["minimum"], 1);
    assert_eq!(value["properties"]["lease_epoch"]["maximum"], i64::MAX);
    assert_eq!(value["properties"]["node_id"]["maxLength"], MAX_NODE_BYTES);
    assert_eq!(
        value["properties"]["node_id"]["anyOf"][0]["pattern"],
        "^nod_"
    );
    assert_eq!(
        value["properties"]["node_id"]["anyOf"][1]["pattern"],
        "^rol_"
    );
    assert_eq!(
        value["properties"]["fencing_token"]["x-rb-max-utf8-bytes"],
        MAX_TOKEN_BYTES
    );
    assert_eq!(value["x-rb-max-json-bytes"], MAX_REQUEST_JSON_BYTES);
    let branches = value["$defs"]["MailboxOperation"]["oneOf"]
        .as_array()
        .unwrap();
    let expected: [(&str, &[&str]); 8] = [
        ("claim", &["kind", "request_id"]),
        ("receipt", &["kind", "command_id"]),
        ("report", &["kind", "event_id", "report"]),
        ("report_uncertain", &["kind", "event_id", "report"]),
        ("inspect_claim", &["kind", "request_id"]),
        ("inspect_command", &["kind", "command_id"]),
        ("check_start", &["kind", "command_id"]),
        (
            "publish_saved",
            &["kind", "report_event_id", "correction_id", "reason"],
        ),
    ];
    assert_eq!(branches.len(), expected.len());
    for (kind, fields) in expected {
        let branch = branches
            .iter()
            .find(|branch| branch["properties"]["kind"]["const"] == kind)
            .unwrap();
        crate::published::assert_object_contract(branch, fields, fields);
        if kind == "publish_saved" {
            assert_eq!(
                branch["properties"]["reason"]["maxLength"],
                AdministrativeReason::MAX_BYTES
            );
            assert_eq!(
                branch["properties"]["reason"]["x-rb-max-utf8-bytes"],
                AdministrativeReason::MAX_BYTES
            );
        }
    }
    assert!(crate::published::internal_references(&value).is_empty());
}

#[test]
fn prepared_request_schema_intents_use_the_actual_strict_bounded_codec() {
    let request = "req_00000000-0000-7000-8000-000000000149";
    let command = "mbc_00000000-0000-7000-8000-000000000149";
    let event = "evt_00000000-0000-7000-8000-000000000149";
    let report = json!({"command_id":command,"attempt_id":"patt_00000000-0000-7000-8000-000000000149",
        "outcome":{"status":"answer","body":"answer"},"usage":{"calls":0}});
    let operations = [
        json!({"kind":"claim","request_id":request}),
        json!({"kind":"receipt","command_id":command}),
        json!({"kind":"report","event_id":event,"report":report}),
        json!({"kind":"report_uncertain","event_id":event,"report":report}),
        json!({"kind":"inspect_claim","request_id":request}),
        json!({"kind":"inspect_command","command_id":command}),
        json!({"kind":"check_start","command_id":command}),
        json!({"kind":"publish_saved","report_event_id":event,"correction_id":event,
               "reason":"operator reviewed original saved answer"}),
    ];
    for operation in operations {
        let value = json!({"channel_version":9,"node_id":"rol_00000000-0000-7000-8000-000000000149",
            "fencing_token":"fnc_original","lease_epoch":1,"operation":operation});
        let bytes = serde_json::to_vec(&value).unwrap();
        let parsed = Request::from_json_slice(&bytes).unwrap();
        assert_eq!(serde_json::to_value(parsed.as_parts()).unwrap(), value);
        for node in [
            "nod_ABCDEF12-3456-7000-8000-000000000149",
            "rol_ABCDEF12-3456-7000-8000-000000000149",
        ] {
            let mut alternate = value.clone();
            alternate["node_id"] = json!(node);
            let parsed =
                Request::from_json_slice(&serde_json::to_vec(&alternate).unwrap()).unwrap();
            assert_eq!(serde_json::to_value(parsed.as_parts()).unwrap(), alternate);
        }
        for field in [
            "tenant_id",
            "recipient_role",
            "authority",
            "budget",
            "extensions",
        ] {
            for outer in [true, false] {
                let mut forged = value.clone();
                let object = if outer {
                    &mut forged
                } else {
                    &mut forged["operation"]
                };
                object[field] = Value::Null;
                assert!(Request::from_json_slice(&serde_json::to_vec(&forged).unwrap()).is_err());
            }
        }
        let mut duplicate = b"{\"channel_version\":9,".to_vec();
        duplicate.extend_from_slice(&bytes[1..]);
        assert!(Request::from_json_slice(&duplicate).is_err());
        let mut old = value.clone();
        old["channel_version"] = json!(8);
        assert!(matches!(
            Request::from_json_slice(&serde_json::to_vec(&old).unwrap()),
            Err(Error::UnsupportedVersion)
        ));
        let mut invalid = value;
        invalid["fencing_token"] = json!("🦀".repeat(MAX_TOKEN_BYTES / 4 + 1));
        assert!(matches!(
            Request::from_json_slice(&serde_json::to_vec(&invalid).unwrap()),
            Err(Error::InvalidContext)
        ));
        if invalid["operation"]["kind"] == "publish_saved" {
            invalid["fencing_token"] = json!("fnc_original");
            for reason in [
                "".to_owned(),
                " \u{a0}".to_owned(),
                "line\nfeed".to_owned(),
                "control\u{9f}".to_owned(),
                "🦀".repeat(257),
            ] {
                invalid["operation"]["reason"] = json!(reason);
                assert!(Request::from_json_slice(&serde_json::to_vec(&invalid).unwrap()).is_err());
            }
            for reason in [
                "r".repeat(AdministrativeReason::MAX_BYTES),
                "🦀".repeat(256),
                "\u{feff}".to_owned(),
            ] {
                invalid["operation"]["reason"] = json!(reason);
                Request::from_json_slice(&serde_json::to_vec(&invalid).unwrap()).unwrap();
            }
        }
    }
}

#[test]
#[ignore = "writes the prepared channel9 request schema; never stage its output"]
fn prepared_request_schema_write_prepared_channel9_request_schema() {
    crate::published::write_schema("node-channel/9", "mailbox-request.schema.json", &schema());
}
