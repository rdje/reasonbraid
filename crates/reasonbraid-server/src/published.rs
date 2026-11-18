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
    fn object_contract_refuses_wrong_fields_requiredness_type_and_strictness() {
        let valid = json!({
            "type": "object", "additionalProperties": false,
            "properties": {"tenant_id": {"type": "string"}},
            "required": ["tenant_id"],
        });
        assert_object_contract(&valid, &["tenant_id"], &["tenant_id"]);
        let mut extra = valid.clone();
        extra["properties"]["unexpected"] = json!({"type": "string"});
        let mut missing = valid.clone();
        missing["properties"] = json!({});
        let mut optional = valid.clone();
        optional["required"] = json!([]);
        let mut lax = valid.clone();
        lax["additionalProperties"] = json!(true);
        let mut array = valid.clone();
        array["type"] = json!("array");
        for invalid in [extra, missing, optional, lax, array] {
            assert!(std::panic::catch_unwind(|| {
                assert_object_contract(&invalid, &["tenant_id"], &["tenant_id"]);
            })
            .is_err());
        }
    }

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

/// Check an authored object contract against a freshly derived schema.
/// These field lists are protocol requirements, not saved generator output.
pub(crate) fn assert_object_contract(schema: &Value, fields: &[&str], required: &[&str]) {
    use std::collections::BTreeSet;

    assert_eq!(schema["type"], "object", "{schema}");
    assert_eq!(schema["additionalProperties"], false, "{schema}");
    let actual_fields: BTreeSet<_> = schema["properties"]
        .as_object()
        .expect("object properties")
        .keys()
        .map(String::as_str)
        .collect();
    let actual_required: BTreeSet<_> = schema["required"]
        .as_array()
        .expect("required fields")
        .iter()
        .map(|value| value.as_str().expect("required field name"))
        .collect();
    assert_eq!(
        actual_fields,
        fields.iter().copied().collect::<BTreeSet<_>>(),
        "{}",
        schema["title"]
    );
    assert_eq!(
        actual_required,
        required.iter().copied().collect::<BTreeSet<_>>(),
        "{}",
        schema["title"]
    );
}

/// Export one ignored server schema from the current checkout at runtime.
/// Only simple directory/file names are accepted. Refuse symlinks, nested Git
/// repositories and (on Unix) other volumes in this trusted source tree.
/// This is a local developer writer, not protection against concurrent mutation.
pub(crate) fn write_schema(directory: &str, name: &str, value: &impl serde::Serialize) {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    use std::path::{Component, Path};

    for name in [directory, name] {
        let mut components = Path::new(name).components();
        assert!(
            matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
        );
    }
    let root = reasonbraid_core::repository_root().expect("run the exporter inside the repository");
    #[cfg(unix)]
    let source_device = std::fs::metadata(&root).unwrap().dev();
    let mut path = root;
    for component in ["crates", "reasonbraid-server", "schema", directory] {
        path.push(component);
        let metadata = match std::fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(&path).unwrap();
                std::fs::symlink_metadata(&path).unwrap()
            }
            Err(error) => panic!("inspect schema directory: {error}"),
        };
        assert!(metadata.is_dir(), "schema directory must be real");
        match std::fs::symlink_metadata(path.join(".git")) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            _ => panic!("schema directory crosses a Git repository boundary"),
        }
        #[cfg(unix)]
        assert_eq!(
            metadata.dev(),
            source_device,
            "schema directory left the volume"
        );
    }
    path.push(name);
    match std::fs::symlink_metadata(&path) {
        Ok(metadata) => {
            assert!(metadata.is_file(), "schema output must be a regular file");
            #[cfg(unix)]
            assert_eq!(
                metadata.dev(),
                source_device,
                "schema output left the volume"
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("inspect schema output: {error}"),
    }
    std::fs::write(path, serde_json::to_string_pretty(value).unwrap() + "\n").unwrap();
}
