use std::borrow::Cow;
use std::fmt;

use schemars::{json_schema, JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize};

use super::MailboxDataError;

/// The existing role-mailbox body limit, in UTF-8 bytes.
pub const MAX_MAILBOX_BODY_BYTES: usize = 64 * 1024;
/// The finite reference-data limit of the prepared automation input shape.
/// This does not change the existing REST mailbox or its stored keys.
pub const MAX_MAILBOX_REFERENCE_BYTES: usize = 1024;

fn bounded(value: String, field: &'static str, maximum: usize) -> Result<String, MailboxDataError> {
    if value.is_empty() {
        return Err(MailboxDataError::Empty { field });
    }
    if value.len() > maximum {
        return Err(MailboxDataError::TooLarge {
            field,
            bytes: value.len(),
            maximum,
        });
    }
    if value.contains('\0') {
        return Err(MailboxDataError::ContainsNul { field });
    }
    Ok(value)
}

/// Exact, nonempty storage-compatible mailbox text. No trimming or normalization.
/// Debug output reports size rather than the participant's words.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct MailboxBody(String);

impl MailboxBody {
    pub fn new(value: impl Into<String>) -> Result<Self, MailboxDataError> {
        bounded(value.into(), "mailbox body", MAX_MAILBOX_BODY_BYTES).map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Debug for MailboxBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MailboxBody")
            .field("bytes", &self.0.len())
            .finish_non_exhaustive()
    }
}

impl<'de> Deserialize<'de> for MailboxBody {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for MailboxBody {
    fn schema_name() -> Cow<'static, str> {
        "MailboxBody".into()
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "minLength": 1,
            "maxLength": MAX_MAILBOX_BODY_BYTES,
            "pattern": r"^[^\u0000]*$",
            "description": format!(
                "Exact mailbox text: 1..={MAX_MAILBOX_BODY_BYTES} UTF-8 bytes, no U+0000. \
                 JSON Schema maxLength counts characters; the runtime additionally \
                 enforces the UTF-8 byte bound. Participant content confers no authority."
            )
        })
    }
}

/// An exact reference to an EXISTING opaque `role_messages.message_id` key.
///
/// This does not mint an identifier family or reinterpret a key as a UUID.
/// The existing producer uses `msg_` plus a simple UUID; normalizing that text
/// would change the database key. Existence and tenant/recipient binding remain
/// server checks, even when this bounded reference successfully deserializes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct MailboxMessageRef(String);

impl MailboxMessageRef {
    pub fn new(value: impl Into<String>) -> Result<Self, MailboxDataError> {
        bounded(
            value.into(),
            "message reference",
            MAX_MAILBOX_REFERENCE_BYTES,
        )
        .map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl<'de> Deserialize<'de> for MailboxMessageRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for MailboxMessageRef {
    fn schema_name() -> Cow<'static, str> {
        "MailboxMessageRef".into()
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "minLength": 1,
            "maxLength": MAX_MAILBOX_REFERENCE_BYTES,
            "pattern": r"^[^\u0000]*$",
            "description": format!(
                "Exact existing mailbox storage-key reference, 1..={MAX_MAILBOX_REFERENCE_BYTES} \
                 UTF-8 bytes, no U+0000. No UUID normalization or identifier minting. \
                 maxLength counts characters; runtime validation also checks UTF-8 bytes. \
                 This value does not prove existence, visibility or handling authority."
            )
        })
    }
}
