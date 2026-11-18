//! Authored command 0.4 declarations preserved from
//! crates/reasonbraid-core/src/envelope.rs at
//! 64c6e28e91ca626024426282f9ddef27c2848620 (source blob
//! 97990a645c69da7961d3285cc01f882f5fa9fcc7), before 8770788a adds extensions.
//! Keep this historical field vocabulary separate from the current envelope.
//! Identifier and target-selector contracts use the shared core definitions.
//! This test-only source is a schema recipe, not an alternate production decoder.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::authority::TargetSelector;
use crate::{CorrelationId, RequestId};

/// A command submission from a client (`ROADMAP.md` §9.1).
///
/// The client supplies only intent: an operation, an idempotency key, an optional
/// expected aggregate version for optimistic concurrency, an opaque `body`, and a
/// correlation context. Authoritative fields — actor, tenant, sequence, timestamps,
/// authority — are absent from this type and are rejected by `deny_unknown_fields` if a
/// client tries to send them.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommandEnvelope {
    pub protocol_version: String,
    /// Operation name, e.g. `"thread.create"`. The full operation catalogue is backlog 6.
    pub operation: String,
    pub request_id: RequestId,
    /// Client-generated idempotency key; opaque, no prefix (`ROADMAP.md` §9.2).
    pub idempotency_key: String,
    /// Optimistic-concurrency hint: the aggregate version the client believes is current.
    #[serde(default)]
    pub expected_aggregate_version: Option<u64>,
    /// Operation-specific payload, interpreted by the owning aggregate (§8.6).
    pub body: serde_json::Value,
    /// The delegation context (`.1.4.2`, ADR-009 — chain-in-envelope): present
    /// when the authenticated actor acts ON BEHALF OF another principal whose
    /// grant is the authority source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authority_context: Option<AuthorityContext>,
    pub client_context: ClientContext,
}

/// The delegation context a command may carry (`.1.4.2`, ADR-009). The subject
/// retains its established STRING field (`rol_…`/`hpr_…`). The core
/// `GrantSubject` kind/id object is a separate authority-payload representation.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuthorityContext {
    /// The principal the actor acts on behalf of (the grant holder).
    pub on_behalf_of: String,
    /// Why (audit context; the authorization record carries it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    /// The scope the delegation may touch — the request's target must be
    /// within it (the §16.3 widening invariant measures against it).
    pub scope: TargetSelector,
}

/// Correlation context a client may attach to a command (`ROADMAP.md` §9.1).
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClientContext {
    #[serde(default)]
    pub correlation_id: Option<CorrelationId>,
    #[serde(default)]
    pub causation_id: Option<RequestId>,
}

#[test]
fn historical_envelope_keeps_its_original_vocabulary_and_requiredness() {
    use std::collections::BTreeSet;
    let schema = serde_json::to_value(schemars::schema_for!(CommandEnvelope)).unwrap();
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["additionalProperties"], false);
    let fields: BTreeSet<_> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        fields,
        [
            "protocol_version",
            "operation",
            "request_id",
            "idempotency_key",
            "expected_aggregate_version",
            "body",
            "authority_context",
            "client_context"
        ]
        .into_iter()
        .collect()
    );
    let required: BTreeSet<_> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(
        required,
        [
            "protocol_version",
            "operation",
            "request_id",
            "idempotency_key",
            "body",
            "client_context"
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn historical_example_round_trips_and_refuses_extensions_and_forged_authority() {
    use serde_json::json;
    let example: serde_json::Value =
        serde_json::from_str(include_str!("../../fixtures/command-thread-create.json")).unwrap();
    assert_eq!(example["protocol_version"], "reasonbraid/0.4");
    let command: CommandEnvelope = serde_json::from_value(example.clone()).unwrap();
    assert_eq!(serde_json::to_value(command).unwrap(), example);
    for (field, value) in [
        ("extensions", json!({"example.note": "not in0.4"})),
        ("actor_principal_id", json!("client-forgery")),
        ("thread_sequence", json!(1)),
    ] {
        let mut invalid = example.clone();
        invalid[field] = value;
        let error = serde_json::from_value::<CommandEnvelope>(invalid).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("unknown field `{field}`")),
            "{error}"
        );
    }
}

/// Regenerate the ignored historical publication from preserved authored types.
#[test]
#[ignore = "writes the historical0.4 envelope schema; never stage its output"]
fn write_historical_envelope_schemas() {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;

    let root = crate::repository_root().expect("run the exporter inside the repository");
    #[cfg(unix)]
    let source_device = std::fs::metadata(&root).unwrap().dev();
    let mut dir = root;
    for component in ["crates", "reasonbraid-core", "schema", "0.4"] {
        dir.push(component);
        let metadata = match std::fs::symlink_metadata(&dir) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(&dir).unwrap();
                std::fs::symlink_metadata(&dir).unwrap()
            }
            Err(error) => panic!("inspect schema directory: {error}"),
        };
        assert!(metadata.is_dir(), "schema directory must be real");
        match std::fs::symlink_metadata(dir.join(".git")) {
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
    let path = dir.join("command-envelope.schema.json");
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
    let schema = schemars::schema_for!(CommandEnvelope);
    std::fs::write(path, serde_json::to_string_pretty(&schema).unwrap() + "\n").unwrap();
}
