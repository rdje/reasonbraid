//! `PHASE-8.6.3.6`: the rule a published schema's descriptions follow.
//!
//! The published schemas (`crates/reasonbraid-server/schema/`) carry the wire
//! types' doc comments as their descriptions, and their reader is someone
//! writing a client or a node without this repository. A description says what a
//! field is for in the protocol's own terms; it does not cite this project's
//! task leaves (`` `.1.2.2` ``, `SIGNOFF-REPAIR.…`, `PHASE-…`), its backlog
//! numbers, or Rust items (`` [`ProofCoverage`] ``), none of which that reader
//! can follow. Where the code needs that provenance it keeps it in a plain `//`
//! comment, which is not published.

use serde_json::Value;

/// Every description in `schema` that cites this codebase rather than the protocol.
pub(crate) fn internal_references(schema: &Value) -> Vec<String> {
    let mut found = Vec::new();
    walk(schema, &mut found);
    found
}

fn walk(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(description)) = map.get("description") {
                if is_internal(description) {
                    found.push(description.clone());
                }
            }
            map.values().for_each(|value| walk(value, found));
        }
        Value::Array(items) => items.iter().for_each(|value| walk(value, found)),
        _ => {}
    }
}

/// A leaf id in backticks (`` `.1.2.2` ``), a tree id, a backlog number, or a
/// Rust doc link.
fn is_internal(description: &str) -> bool {
    let digit_after = |marker: &str| {
        description.match_indices(marker).any(|(at, _)| {
            description[at + marker.len()..].starts_with(|c: char| c.is_ascii_digit())
        })
    };
    digit_after("`.")
        || digit_after("PHASE-")
        || digit_after("backlog ")
        || description.contains("SIGNOFF-REPAIR.")
        || description.contains("[`")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_rule_refuses_codebase_references_and_admits_protocol_prose() {
        for internal in [
            "the `.1.2.2` handshake",
            "see [`ProofCoverage`]",
            "`SIGNOFF-REPAIR.4.2.2`: fresh per request",
            "the lease renewal (`backlog 13`)",
            "(`PHASE-1.1.3`)",
        ] {
            assert_eq!(
                internal_references(&json!({ "description": internal })).len(),
                1,
                "{internal}"
            );
        }
        for prose in [
            "A fresh value the node chooses for this request.",
            "The version, e.g. `5`; see docs/book/src/protocol.md.",
            "One of `general` or `confidential`.",
            "An array like `[1, 2]`.",
        ] {
            assert!(
                internal_references(&json!({ "properties": { "x": { "description": prose } } }))
                    .is_empty(),
                "{prose}"
            );
        }
    }
}
