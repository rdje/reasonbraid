//! Closed bounded provider-body DATA; never credential or source-use authority.
use super::{UniqueJson, MAX_REQUEST_BYTES};
use crate::GuestMailboxRun;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::io;

const FUNCTIONS: &[&str] = &[
    "exec_command",
    "write_stdin",
    "request_user_input",
    "view_image",
    "get_goal",
    "create_goal",
    "update_goal",
];
const MAX_TEXT: usize = 65536;
fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "typed mailbox provider input refused",
    )
}
fn fields<'a>(
    v: &'a Value,
    required: &[&str],
    optional: &[&str],
) -> Option<&'a Map<String, Value>> {
    let m = v.as_object()?;
    (required.iter().all(|key| m.contains_key(*key))
        && m.keys()
            .all(|key| required.contains(&key.as_str()) || optional.contains(&key.as_str())))
    .then_some(m)
}
fn text(v: &Value, maximum: usize) -> bool {
    v.as_str()
        .is_some_and(|s| s.len() <= maximum && !s.contains('\0'))
}
fn identifier(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        (1..=512).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
    })
}
fn one_of(v: &Value, values: &[&str]) -> bool {
    v.as_str().is_some_and(|s| values.contains(&s))
}
fn optional(m: &Map<String, Value>, key: &str, test: impl FnOnce(&Value) -> bool) -> bool {
    match m.get(key) {
        Some(v) => test(v),
        None => true,
    }
}
fn bounded_tree(body: &Value, original_text: &Value) -> bool {
    let mut pending = vec![(body, 0)];
    let mut nodes = 0;
    while let Some((v, depth)) = pending.pop() {
        nodes += 1;
        if depth > 32 || nodes > 16384 {
            return false;
        }
        match v {
            Value::Object(m) => {
                if m.keys().any(|k| k.len() > 512 || k.contains('\0')) {
                    return false;
                }
                pending.extend(m.values().map(|child| (child, depth + 1)));
            }
            Value::Array(items) => {
                if items.len() > 1024 {
                    return false;
                }
                pending.extend(items.iter().map(|child| (child, depth + 1)));
            }
            Value::String(_) => {
                if !text(
                    v,
                    if std::ptr::eq(v, original_text) {
                        MAX_REQUEST_BYTES
                    } else {
                        MAX_TEXT
                    },
                ) {
                    return false;
                }
            }
            Value::Number(n) => {
                if !n.as_f64().is_some_and(f64::is_finite) {
                    return false;
                }
            }
            Value::Null | Value::Bool(_) => {}
        }
    }
    true
}
fn schema(v: &Value) -> bool {
    let Some(m) = fields(
        v,
        &[],
        &[
            "type",
            "description",
            "properties",
            "required",
            "additionalProperties",
            "items",
            "enum",
            "anyOf",
        ],
    ) else {
        return false;
    };
    if !optional(m, "description", |v| text(v, MAX_TEXT))
        || !optional(m, "type", |v| {
            one_of(
                v,
                &[
                    "object", "array", "string", "number", "integer", "boolean", "null",
                ],
            )
        })
        || !optional(m, "additionalProperties", Value::is_boolean)
        || !optional(m, "items", schema)
    {
        return false;
    }
    if let Some(v) = m.get("properties") {
        let Some(properties) = v.as_object() else {
            return false;
        };
        if properties.len() > 128
            || properties
                .iter()
                .any(|(key, v)| !identifier(&Value::String(key.clone())) || !schema(v))
        {
            return false;
        }
    }
    if let Some(v) = m.get("required") {
        let Some(required) = v.as_array() else {
            return false;
        };
        if required.len() > 128 {
            return false;
        }
        let mut seen = BTreeSet::new();
        for v in required {
            let Some(name) = v.as_str() else {
                return false;
            };
            if !seen.insert(name)
                || !m
                    .get("properties")
                    .and_then(Value::as_object)
                    .is_some_and(|p| p.contains_key(name))
            {
                return false;
            }
        }
    }
    optional(m, "enum", |v| {
        v.as_array().is_some_and(|a| {
            (1..=128).contains(&a.len()) && a.iter().all(|v| !v.is_array() && !v.is_object())
        })
    }) && optional(m, "anyOf", |v| {
        v.as_array()
            .is_some_and(|a| (1..=16).contains(&a.len()) && a.iter().all(schema))
    })
}
fn content(v: &Value, reasoning: bool, original_text: &Value) -> bool {
    let Some(parts) = v.as_array() else {
        return false;
    };
    if !(1..=64).contains(&parts.len()) {
        return false;
    }
    parts.iter().all(|part| {
        let Some(m) = fields(
            part,
            &["type", "text"],
            if reasoning { &[] } else { &["annotations"] },
        ) else {
            return false;
        };
        one_of(
            &m["type"],
            if reasoning {
                &["summary_text"]
            } else {
                &["input_text", "output_text"]
            },
        ) && text(
            &m["text"],
            if std::ptr::eq(&m["text"], original_text) {
                MAX_REQUEST_BYTES
            } else {
                MAX_TEXT
            },
        ) && optional(m, "annotations", |v| {
            m["type"] == "output_text" && v.as_array().is_some_and(Vec::is_empty)
        })
    })
}
fn input_item(v: &Value, original_text: &Value) -> bool {
    let Some(m) = v.as_object() else {
        return false;
    };
    let kind = match m.get("type") {
        None => "message",
        Some(v) => match v.as_str() {
            Some(s) => s,
            None => return false,
        },
    };
    let valid = match kind {
        "message" => {
            fields(v, &["role", "content"], &["type", "id", "status"]).is_some()
                && one_of(&m["role"], &["system", "developer", "user", "assistant"])
                && if m["content"].is_string() {
                    text(&m["content"], MAX_TEXT)
                } else {
                    content(&m["content"], false, original_text)
                }
        }
        "function_call" => {
            fields(
                v,
                &["type", "call_id", "name", "arguments"],
                &["id", "status"],
            )
            .is_some()
                && identifier(&m["call_id"])
                && one_of(&m["name"], FUNCTIONS)
                && text(&m["arguments"], MAX_TEXT)
        }
        "function_call_output" => {
            fields(v, &["type", "call_id", "output"], &["id", "status"]).is_some()
                && identifier(&m["call_id"])
                && text(&m["output"], MAX_TEXT)
        }
        "reasoning" => {
            fields(
                v,
                &["type", "id", "summary"],
                &["encrypted_content", "status"],
            )
            .is_some()
                && (m["summary"].as_array().is_some_and(Vec::is_empty)
                    || content(&m["summary"], true, original_text))
                && optional(m, "encrypted_content", |v| text(v, MAX_TEXT))
        }
        _ => false,
    };
    valid
        && optional(m, "id", identifier)
        && optional(m, "status", |v| {
            one_of(v, &["completed", "incomplete", "in_progress"])
        })
}
fn body(v: &Value, original_text: &Value, model: &str, output: u64) -> bool {
    let Some(m) = fields(
        v,
        &["model", "input", "stream", "store", "max_output_tokens"],
        &[
            "instructions",
            "tools",
            "tool_choice",
            "parallel_tool_calls",
            "reasoning",
            "include",
            "prompt_cache_key",
            "client_metadata",
        ],
    ) else {
        return false;
    };
    if !bounded_tree(v, original_text)
        || !text(&m["model"], 128)
        || model.is_empty()
        || m["model"].as_str() != Some(model)
        || m["stream"].as_bool() != Some(true)
        || m["store"].as_bool() != Some(false)
        || !(1..=2048).contains(&output)
        || m["max_output_tokens"].as_u64() != Some(output)
        || !optional(m, "tool_choice", |v| one_of(v, &["auto", "none"]))
        || !optional(m, "parallel_tool_calls", Value::is_boolean)
        || !optional(m, "instructions", |v| text(v, MAX_TEXT))
        || !optional(m, "prompt_cache_key", identifier)
    {
        return false;
    }
    let Some(items) = m["input"].as_array() else {
        return false;
    };
    if !(1..=1024).contains(&items.len())
        || !items.iter().all(|item| input_item(item, original_text))
    {
        return false;
    }
    if let Some(v) = m.get("tools") {
        let Some(tools) = v.as_array() else {
            return false;
        };
        if tools.len() > 32 {
            return false;
        }
        let mut names = BTreeSet::new();
        for tool in tools {
            let Some(t) = fields(
                tool,
                &["type", "name", "parameters"],
                &["description", "strict"],
            ) else {
                return false;
            };
            if t["type"] != "function"
                || !one_of(&t["name"], FUNCTIONS)
                || !names.insert(t["name"].as_str().expect("checked function name"))
                || !schema(&t["parameters"])
                || !optional(t, "description", |v| text(v, MAX_TEXT))
                || !optional(t, "strict", Value::is_boolean)
            {
                return false;
            }
        }
    }
    optional(m, "reasoning", |v| {
        fields(v, &[], &["effort", "summary"]).is_some_and(|r| {
            optional(r, "effort", |v| {
                one_of(v, &["none", "minimal", "low", "medium", "high", "xhigh"])
            }) && optional(r, "summary", |v| {
                one_of(v, &["auto", "concise", "detailed"])
            })
        })
    }) && optional(m, "include", |v| {
        v.as_array()
            .is_some_and(|a| a.is_empty() || a.len() == 1 && a[0] == "reasoning.encrypted_content")
    }) && optional(m, "client_metadata", |v| {
        v.as_object().is_some_and(|m| {
            m.len() <= 32
                && m.iter()
                    .all(|(k, v)| identifier(&Value::String(k.clone())) && text(v, 4096))
        })
    })
}
/// Validate DATA without opening files/keys or granting source/provider access.
/// Retain original bytes in their actual file guard; return an immutable bounded
/// canonical representation for later secret-reflection checking. The original
/// final user text is never projected or changed in this returned representation.
pub(crate) fn validate_mailbox_provider_body(
    original: &GuestMailboxRun,
    raw: &[u8],
    model: &str,
    output: u64,
) -> io::Result<Vec<u8>> {
    if raw.is_empty() || raw.len() > MAX_REQUEST_BYTES || !original.matches_source_request(raw) {
        return Err(refused());
    }
    let UniqueJson(value) = serde_json::from_slice(raw).map_err(|_| refused())?;
    let original_text = value
        .get("input")
        .and_then(Value::as_array)
        .and_then(|items| {
            items.iter().rev().find(|v| {
                v.get("type").is_none_or(|v| v == "message")
                    && v.get("role").is_some_and(|v| v == "user")
            })
        })
        .and_then(|v| v.get("content"))
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|v| v.get("text"))
        .ok_or_else(refused)?;
    if !body(&value, original_text, model, output) {
        return Err(refused());
    }
    let encoded = serde_json::to_vec(&value).map_err(|_| refused())?;
    if encoded.len() > MAX_REQUEST_BYTES {
        return Err(refused());
    }
    Ok(encoded)
}

#[cfg(test)]
mod tests;
