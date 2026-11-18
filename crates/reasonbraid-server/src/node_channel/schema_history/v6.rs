//! Channel 6's recipe from archived shared fields and original authored wording.
//!
//! At source revision 069617244f6b061ac752c586ded77ca3fb71ff61 (before 6cad3ccf),
//! the twenty message/nested declarations differ from the preserved 7 sources
//! only in the enrollment version description. Source blobs:
//! crates/reasonbraid-server/src/node_channel.rs:
//! e1ffc306ffae39b8ab1b6d8cdd9ddcd13e49df3b;
//! crates/reasonbraid-core/src/work.rs:
//! a3ac2181aa26cee6446fbea7fb87f6b44a6cee72.
//! The two descriptions below preserve those authored comments, including the
//! work item's known historical wording later corrected in 7. They are not
//! assertions about current dispatch. No generated schema is a recipe input.

use schemars::{schema_for, Schema};
use serde_json::Value;

const ENROLL_VERSION_DESCRIPTION: &str =
    "The channel version this enrolment speaks: `6`. An enrolment without one\n\
     is read as version 5, which carries a `key_secret` and no `extensions`.";
const DUPLICATE_DESCRIPTION: &str =
    "Whether the node may run an attempt again when the outcome of an earlier\n\
     one is unknown, at the risk of the provider running it twice. The server\n\
     sends `false`.";

fn describe_field(schema: &mut Schema, field: &str, description: &str) {
    let property = schema
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .and_then(|properties| properties.get_mut(field))
        .and_then(Value::as_object_mut)
        .expect("the archived field exists");
    assert!(property.contains_key("description"));
    property.insert(
        "description".to_owned(),
        Value::String(description.to_owned()),
    );
}

pub(crate) fn messages() -> Vec<(&'static str, Schema)> {
    super::v7::messages()
        .into_iter()
        .map(|(name, mut schema)| {
            if name == "enroll-request" {
                describe_field(&mut schema, "channel_version", ENROLL_VERSION_DESCRIPTION);
            }
            (name, schema)
        })
        .collect()
}

pub(crate) fn work_item_schema() -> Schema {
    let mut schema = super::v7::work_item_schema();
    describe_field(
        &mut schema,
        "allow_possible_duplicate",
        DUPLICATE_DESCRIPTION,
    );
    schema
}

pub(crate) fn work_report_schema() -> Schema {
    schema_for!(reasonbraid_core::WorkReport)
}

pub(crate) fn schemas() -> Vec<(&'static str, Schema)> {
    messages()
        .into_iter()
        .chain([
            ("work-item", work_item_schema()),
            ("work-report", work_report_schema()),
        ])
        .collect()
}
