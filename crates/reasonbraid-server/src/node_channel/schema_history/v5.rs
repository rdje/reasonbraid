//! Channel 5's pre-extension contract recipe.
//!
//! The enrollment declaration is preserved from authored source revision
//! 8770788a005b58a6b0bcebc635b99bc0e95a0ca5, before c19d60df freezes channel 5;
//! node-channel source blob bfaeef889f0618b38c519d03d07240c1c496ae37.
//! Its auxiliary Serialize derive supports test-only field reuse. The other
//! message fields share the archived 6/7 models: remove only the additions made
//! by ADR-036 in 6. No schema JSON is a recipe input, and channel 5 had no
//! published work-payload pair. These declarations are not a production decoder.

use schemars::{schema_for, JsonSchema, Schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// Leaves: SIGNOFF-REPAIR.4.1.4, .6.1, PHASE-8.6.3, .1.6.1.
/// The `POST /v1/nodes/enroll` body: the one-time token an administrator of the
/// tenant issued (`POST /v1/nodes/enroll-tokens`), the node's id, the host claim
/// the token was bound to, the token's nonce, and a secret the node chooses. ⚠️
/// Since channel version 3 the handshake is proven with the workload certificate
/// this enrolment returns, and nothing reads the secret after it is stored. The
/// provider, model, harness and configuration the node starts with ride the same
/// body and are recorded as its incarnation when the node id is the role id it
/// serves (a plain `nod_…` node serves no role and records none).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NodeEnrollRequest {
    pub token_id: String,
    pub node_id: String,
    pub host_claim: String,
    pub nonce: String,
    // Leaves: PHASE-8.6.4.
    /// A secret the node chooses; the server stores it with a fingerprint of it. ⚠️
    /// Since channel version 3 nothing reads either: the handshake is proven with
    /// the workload certificate this enrolment issues. Removing the field is a core
    /// change, so a new channel version (ADR-036).
    pub key_secret: String,
    /// §8.1: the provider backend (e.g. `anthropic`, `openai`, `fake`).
    #[serde(default)]
    pub provider: Option<String>,
    /// §8.1: the model/harness version the node starts with.
    #[serde(default)]
    pub model: Option<String>,
    /// §8.1: the harness (the adapter family — `claude`, `codex`, `fake`, …).
    #[serde(default)]
    pub harness: Option<String>,
    /// §8.1: free-form configuration facts (stored verbatim, never interpreted).
    #[serde(default)]
    pub config: Option<Value>,
}

fn before_extensions(name: &str, mut schema: Schema) -> Schema {
    let object = schema.as_object_mut().expect("an archived object schema");
    let properties = object
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .expect("archived message properties");
    assert!(properties.remove("extensions").is_some());
    if name == "handshake-response" {
        assert!(properties.remove("serves").is_some());
    }
    if let Some(required) = object.get_mut("required").and_then(Value::as_array_mut) {
        required.retain(|field| field != "extensions" && field != "serves");
    }
    let definitions = object
        .get_mut("$defs")
        .and_then(Value::as_object_mut)
        .expect("the extension definition");
    assert!(definitions.remove("Extensions").is_some());
    if name == "handshake-response" {
        assert!(definitions.remove("ChannelVersionRange").is_some());
    }
    if definitions.is_empty() {
        object.remove("$defs");
    }
    schema
}

pub(crate) fn messages() -> Vec<(&'static str, Schema)> {
    super::v6::messages()
        .into_iter()
        .map(|(name, schema)| {
            let schema = if name == "enroll-request" {
                schema_for!(NodeEnrollRequest)
            } else {
                before_extensions(name, schema)
            };
            (name, schema)
        })
        .collect()
}
