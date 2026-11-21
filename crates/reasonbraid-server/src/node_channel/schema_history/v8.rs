//! Preserved authored channel8 schema recipe before mailbox channel9 integration.
//!
//! At 7afc8140 the fourteen envelopes and work item still use channel7's authored
//! declarations. Only enrollment/rotation responses add strict schema objects;
//! the counted report is the separate authored core WorkReportV8. Reuse those
//! immutable contracts, without copying generated JSON or reading future DTOs.
//! These test-only schemas grant no runtime decoding or channel activation.

use schemars::{schema_for, Schema};
use serde_json::json;

pub(crate) fn messages() -> Vec<(&'static str, Schema)> {
    super::v7::messages()
        .into_iter()
        .map(|(name, mut schema)| {
            if matches!(name, "enroll-response" | "rotate-response") {
                schema
                    .as_object_mut()
                    .expect("preserved response object schema")
                    .insert("additionalProperties".to_owned(), json!(false));
            }
            (name, schema)
        })
        .collect()
}

pub(crate) fn schemas() -> Vec<(&'static str, Schema)> {
    messages()
        .into_iter()
        .chain([
            ("work-item", super::v7::work_item_schema()),
            ("work-report", schema_for!(reasonbraid_core::WorkReportV8)),
        ])
        .collect()
}
