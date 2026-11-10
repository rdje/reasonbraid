//! Bounded exact final-user text association DATA shared by independent run types.
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
mod mailbox_provider_body;
pub(crate) use mailbox_provider_body::validate_mailbox_provider_body;

// Same ceiling as existing protocol2/Python InputLimits. Actual source callers
// must also enforce original Call extent, held policy and current custody.
pub(crate) const MAX_REQUEST_BYTES: usize = 2 * 1024 * 1024;

pub(crate) fn matches_final_user_text(expected: &[u8], request: &[u8]) -> bool {
    if request.is_empty() || request.len() > MAX_REQUEST_BYTES {
        return false;
    }
    let Ok(UniqueJson(value)) = serde_json::from_slice(request) else {
        return false;
    };
    let Some(input) = value.get("input").and_then(Value::as_array) else {
        return false;
    };
    let mut final_user = None;
    for item in input {
        let Some(item) = item.as_object() else {
            return false;
        };
        match item
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("message")
        {
            "message" => match item.get("role").and_then(Value::as_str) {
                Some("user") => {
                    let Some(text) = user_text(item) else {
                        return false;
                    };
                    final_user = Some(text);
                }
                Some("system" | "developer" | "assistant") => {}
                _ => return false,
            },
            "function_call" | "function_call_output" | "reasoning" => {
                // A role/content on a non-message could hide a replacement
                // user input under an incompatible item discriminator.
                if item.contains_key("role") || item.contains_key("content") {
                    return false;
                }
            }
            _ => return false,
        }
        if item.get("type").is_some_and(|kind| !kind.is_string()) {
            return false;
        }
    }
    final_user.is_some_and(|text| text.as_bytes() == expected)
}

fn user_text(item: &Map<String, Value>) -> Option<&str> {
    let content = item.get("content")?.as_array()?;
    if content.len() != 1 {
        return None;
    }
    let part = content[0].as_object()?;
    if part.len() != 2 || part.get("type")?.as_str()? != "input_text" {
        return None;
    }
    part.get("text")?.as_str()
}

// Value's ordinary deserializer overwrites duplicate object keys. Recurse
// through this wrapper so duplicates anywhere (including ignored metadata)
// refuse instead. serde_json retains its default recursion/UTF-8/number checks.
struct UniqueJson(Value);

impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(JsonVisitor).map(Self)
    }
}

struct JsonVisitor;

impl<'de> Visitor<'de> for JsonVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("JSON with unique object keys")
    }
    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }
    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("finite JSON number required"))
    }
    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_owned()))
    }
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        let mut values = Vec::new();
        while let Some(UniqueJson(value)) = sequence.next_element()? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> Result<Value, A::Error> {
        let mut values = Map::new();
        while let Some(key) = object.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(de::Error::custom("duplicate JSON key refused"));
            }
            let UniqueJson(value) = object.next_value()?;
            values.insert(key, value);
        }
        Ok(Value::Object(values))
    }
}
