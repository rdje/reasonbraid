//! ADR-036's extension slot (`PHASE-8.6.4.2`): optional, namespaced data a
//! protocol message may carry and a reader may ignore.
//!
//! The slot deserializes as a plain map, and [`Extensions::validate`] holds it to
//! ADR-036 §3 and the bounds the census set
//! (`docs/decisions/2026-10-01_the-version-window-census.md`): a handler calls
//! it, so a violation is refused by its own name rather than as a parse failure.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use schemars::{json_schema, JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};

/// The most keys one message's slot may carry.
pub const MAX_EXTENSION_KEYS: usize = 16;
/// The longest key, in bytes.
pub const MAX_EXTENSION_KEY_BYTES: usize = 64;
/// The largest slot, in bytes of its compact JSON.
pub const MAX_EXTENSIONS_BYTES: usize = 4096;
/// What a key looks like: `<namespace>.<name>`, lowercase, each part starting
/// with a letter, dot-separated.
pub const EXTENSION_KEY_PATTERN: &str = "^[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+$";

/// Optional data a message carries for readers that know it. A reader may
/// ignore any key, must not read an absent key as `false`, and nothing is ever
/// authorized or decided on a key (ADR-036 §3).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Extensions(BTreeMap<String, serde_json::Value>);

/// Why a slot is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtensionsError {
    TooManyKeys { count: usize },
    TooLarge { bytes: usize },
    KeyTooLong { key: String },
    MalformedKey { key: String },
}

impl fmt::Display for ExtensionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyKeys { count } => write!(
                f,
                "`extensions` holds {count} keys; at most {MAX_EXTENSION_KEYS}"
            ),
            Self::TooLarge { bytes } => write!(
                f,
                "`extensions` is {bytes} bytes; at most {MAX_EXTENSIONS_BYTES}"
            ),
            Self::KeyTooLong { key } => write!(
                f,
                "the extension key `{key}` is longer than {MAX_EXTENSION_KEY_BYTES} bytes"
            ),
            Self::MalformedKey { key } => write!(
                f,
                "the extension key `{key}` is not `<namespace>.<name>`, lowercase and \
                 dot-separated"
            ),
        }
    }
}

impl std::error::Error for ExtensionsError {}

impl Extensions {
    /// Hold the slot to ADR-036 §3's key shape and the census's bounds.
    pub fn validate(&self) -> Result<(), ExtensionsError> {
        if self.0.len() > MAX_EXTENSION_KEYS {
            return Err(ExtensionsError::TooManyKeys {
                count: self.0.len(),
            });
        }
        for key in self.0.keys() {
            if key.len() > MAX_EXTENSION_KEY_BYTES {
                return Err(ExtensionsError::KeyTooLong { key: key.clone() });
            }
            if !is_extension_key(key) {
                return Err(ExtensionsError::MalformedKey { key: key.clone() });
            }
        }
        let bytes = serde_json::to_vec(&self.0)
            .expect("a JSON map serializes")
            .len();
        if bytes > MAX_EXTENSIONS_BYTES {
            return Err(ExtensionsError::TooLarge { bytes });
        }
        Ok(())
    }
}

/// Whether `key` is `<namespace>.<name>`: at least two dot-separated parts, each
/// a lowercase letter followed by lowercase letters, digits or underscores.
fn is_extension_key(key: &str) -> bool {
    let parts: Vec<&str> = key.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|part| {
            let mut chars = part.chars();
            chars.next().is_some_and(|c| c.is_ascii_lowercase())
                && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
}

impl JsonSchema for Extensions {
    fn schema_name() -> Cow<'static, str> {
        "Extensions".into()
    }

    fn json_schema(_gen: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "description": format!(
                "Optional data for readers that know it (ADR-036): keys \
                 `<namespace>.<name>`, `rb` being ReasonBraid's namespace; a reader may \
                 ignore any key, and nothing is decided on one. At most {MAX_EXTENSION_KEYS} \
                 keys of at most {MAX_EXTENSION_KEY_BYTES} bytes, and at most \
                 {MAX_EXTENSIONS_BYTES} bytes of compact JSON in all; a slot outside these \
                 bounds is refused `invalid_extensions`."
            ),
            "maxProperties": MAX_EXTENSION_KEYS,
            "propertyNames": {
                "pattern": EXTENSION_KEY_PATTERN,
                "maxLength": MAX_EXTENSION_KEY_BYTES
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn slot(value: serde_json::Value) -> Extensions {
        serde_json::from_value(value).expect("an object deserializes as a slot")
    }

    #[test]
    fn a_slot_within_the_rule_is_valid() {
        assert_eq!(slot(json!({})).validate(), Ok(()));
        assert_eq!(
            slot(json!({ "rb.trace_id": "abc", "acme.v2.flag": true })).validate(),
            Ok(())
        );
        let sixteen: serde_json::Map<String, serde_json::Value> = (0..MAX_EXTENSION_KEYS)
            .map(|i| (format!("x.k{i}"), json!(1)))
            .collect();
        assert_eq!(slot(json!(sixteen)).validate(), Ok(()));
    }

    #[test]
    fn each_bound_and_the_key_shape_refuse_by_name() {
        let seventeen: serde_json::Map<String, serde_json::Value> = (0..=MAX_EXTENSION_KEYS)
            .map(|i| (format!("x.k{i}"), json!(1)))
            .collect();
        assert_eq!(
            slot(json!(seventeen)).validate(),
            Err(ExtensionsError::TooManyKeys { count: 17 })
        );
        let long_key = format!("x.{}", "a".repeat(MAX_EXTENSION_KEY_BYTES));
        assert!(matches!(
            slot(json!({ long_key: 1 })).validate(),
            Err(ExtensionsError::KeyTooLong { .. })
        ));
        for malformed in [
            "trace_id", "RB.trace", "rb.", ".rb", "rb..x", "rb.Trace", "rb.1x", "rb-x.y",
        ] {
            assert!(
                matches!(
                    slot(json!({ malformed: 1 })).validate(),
                    Err(ExtensionsError::MalformedKey { .. })
                ),
                "{malformed}"
            );
        }
        let big = slot(json!({ "x.big": "y".repeat(MAX_EXTENSIONS_BYTES) }));
        assert!(matches!(
            big.validate(),
            Err(ExtensionsError::TooLarge { .. })
        ));
    }

    /// Each bound admits its limit exactly: a 64-byte key, a 4,096-byte slot.
    #[test]
    fn each_bound_admits_its_limit() {
        let key = format!("x.{}", "a".repeat(MAX_EXTENSION_KEY_BYTES - 2));
        assert_eq!(key.len(), MAX_EXTENSION_KEY_BYTES);
        assert_eq!(slot(json!({ key: 1 })).validate(), Ok(()));
        // `{"x.big":"…"}` is 12 bytes around the value.
        let exact = slot(json!({ "x.big": "y".repeat(MAX_EXTENSIONS_BYTES - 12) }));
        assert_eq!(
            serde_json::to_vec(&exact).unwrap().len(),
            MAX_EXTENSIONS_BYTES
        );
        assert_eq!(exact.validate(), Ok(()));
    }

    /// The refusals are text a client reads.
    #[test]
    fn each_refusal_says_what_was_wrong() {
        assert_eq!(
            ExtensionsError::TooManyKeys { count: 17 }.to_string(),
            "`extensions` holds 17 keys; at most 16"
        );
        assert_eq!(
            ExtensionsError::TooLarge { bytes: 5000 }.to_string(),
            "`extensions` is 5000 bytes; at most 4096"
        );
        assert_eq!(
            ExtensionsError::KeyTooLong { key: "x.k".into() }.to_string(),
            "the extension key `x.k` is longer than 64 bytes"
        );
        assert_eq!(
            ExtensionsError::MalformedKey { key: "k".into() }.to_string(),
            "the extension key `k` is not `<namespace>.<name>`, lowercase and dot-separated"
        );
    }

    /// The name is the `$defs` entry every published message schema refers to.
    #[test]
    fn the_schema_is_published_under_its_name() {
        assert_eq!(Extensions::schema_name(), "Extensions");
    }

    #[test]
    fn the_schema_states_the_bounds() {
        let schema = serde_json::to_value(schemars::schema_for!(Extensions)).unwrap();
        assert_eq!(schema["maxProperties"], json!(MAX_EXTENSION_KEYS));
        assert_eq!(
            schema["propertyNames"]["pattern"],
            json!(EXTENSION_KEY_PATTERN)
        );
        assert_eq!(
            schema["propertyNames"]["maxLength"],
            json!(MAX_EXTENSION_KEY_BYTES)
        );
    }
}
