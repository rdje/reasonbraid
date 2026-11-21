//! Channel9 response contracts derived from the actual server serializers.
use super::*;
use crate::mailbox::transport::codec;
use schemars::{generate::SchemaSettings, JsonSchema, Schema};
use serde_json::{json, Value};

fn response<T: JsonSchema>(description: &str, maximum: usize) -> Schema {
    // Serialize contract keeps emitted nullable slots required. It also respects
    // the shared usage type's intentional skip-if-none counts.
    let mut schema = SchemaSettings::draft2020_12()
        .for_serialize()
        .into_generator()
        .into_root_schema_for::<T>();
    let object = schema.as_object_mut().unwrap();
    object.insert("description".into(), json!(description));
    object.insert("x-rb-max-json-bytes".into(), json!(maximum));
    object["properties"].as_object_mut().unwrap().insert(
        "channel_version".into(),
        json!({"type":"integer","const":VERSION}),
    );
    schema
}

pub(in crate::mailbox::transport) fn original_schema() -> Schema {
    let mut schema = response::<codec::Original>(
        "Original channel9 mailbox command DATA with request correlation. Parsing or copying it proves no original receive, current permission or execution custody. Runtime bounds the encoded frame and validates command relationships independently.",
        codec::MAX_ORIGINAL_JSON_BYTES,
    );
    // These shared domain comments contain Rust links; publish explicit protocol
    // descriptions here without changing shared sources or old publications.
    for (name, description) in [
        ("MailboxRootParts", "Original root message, input depth and finite limits. Actual inheritance and ledger existence require independent server checks."),
        ("MailboxReservationParts", "Original central reservation reference, held dimensions and window. DATA does not prove an actual ledger hold."),
        ("MailboxLimits", "Finite per-attempt and per-root resource ceilings, reply depth, concurrent slots and authority-clock window. Runtime validates their relationships."),
        ("MailboxInputMessage", "Closed role-to-role input message with exact bounded body and references. Runtime validates expiry ordering and reply-target relationships; DATA does not authenticate its source."),
    ] {
        schema.as_object_mut().unwrap()["$defs"][name]
            .as_object_mut().expect("shared command definition")
            .insert("description".into(), json!(description));
    }
    schema
}

pub(in crate::mailbox::transport) fn metadata_schema() -> Schema {
    let mut schema = response::<Frame>(
        "Body-free channel9 mailbox result DATA. Nullable history slots are explicit; omitted usage counts remain unknown. Schema and runtime data checks establish no current permission, original custody, accounting authority or stored-history proof. Chronology and cross-field state relationships require the independent bounded reader and actual guarded service.",
        MAX_JSON_BYTES,
    );
    let definitions = schema.as_object_mut().unwrap()["$defs"]
        .as_object_mut()
        .unwrap();
    for name in ["MailboxReportReceipt", "MailboxHistoricalEmpty"] {
        let fields = definitions.get_mut(name).unwrap()["properties"]
            .as_object_mut()
            .unwrap();
        fields.insert(
            "channel_version".into(),
            json!({"type":"integer","const":VERSION}),
        );
    }
    for (name, field) in [
        ("MailboxReportReceipt", "accepted_lease_epoch"),
        ("MailboxHistoricalEmpty", "issuing_lease_epoch"),
        ("MailboxInspection", "issuing_lease_epoch"),
    ] {
        definitions.get_mut(name).unwrap()["properties"]
            .as_object_mut()
            .unwrap()
            .insert(
                field.into(),
                json!({"type":"integer","minimum":1,"maximum":i64::MAX}),
            );
    }
    for branch in definitions.get_mut("MailboxMetadataResult").unwrap()["oneOf"]
        .as_array_mut()
        .unwrap()
    {
        let kind = branch["properties"]["kind"]["const"]
            .as_str()
            .unwrap()
            .to_owned();
        let fields = branch["properties"].as_object_mut().unwrap();
        match kind.as_str() {
            "not_admitted" => {
                fields.insert(
                    "scanned".into(),
                    json!({"type":"integer","minimum":0,"maximum":64}),
                );
            }
            "report_accepted" => {
                fields.insert(
                    "channel_version".into(),
                    json!({"type":"integer","const":VERSION}),
                );
                fields.insert(
                    "accepted_lease_epoch".into(),
                    json!({"type":"integer","minimum":1,"maximum":i64::MAX}),
                );
            }
            "start_checked" => {
                fields.insert(
                    "lease_epoch".into(),
                    json!({"type":"integer","minimum":1,"maximum":i64::MAX}),
                );
                fields.insert("node_id".into(), json!({"maxLength":MAX_NODE_BYTES,
                    "anyOf":[schemars::schema_for!(reasonbraid_core::NodeId),schemars::schema_for!(AgentRoleId)],
                    "description":"Exact authenticated Node or Role identifier text. Runtime validates complete UUID syntax without normalizing its spelling."}));
            }
            _ => (),
        }
    }
    schema
}

#[cfg(test)]
mod controls;

#[test]
#[ignore = "writes prepared channel9 responses; never stage generated outputs"]
fn prepared_response_schema_write_prepared_channel9_responses() {
    crate::published::write_schema(
        "node-channel/9",
        "mailbox-original-response.schema.json",
        &original_schema(),
    );
    crate::published::write_schema(
        "node-channel/9",
        "mailbox-metadata-response.schema.json",
        &metadata_schema(),
    );
}
