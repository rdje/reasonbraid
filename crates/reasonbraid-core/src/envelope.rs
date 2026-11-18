//! Command and event envelopes (`ROADMAP.md` §9.1–§9.2).
//!
//! Clients submit *intent* through [`CommandEnvelope`]; they do not assign
//! authoritative event fields. The server authenticates the connection, resolves the
//! actor, assigns tenant/sequence/authorization/timestamps, and commits a
//! [`CommittedEvent`]. A command envelope carries `#[serde(deny_unknown_fields)]`, so a
//! client-supplied authoritative field (actor, tenant, sequence, timestamps, authority)
//! is *rejected* rather than ignored or trusted (`ROADMAP.md` §9.1).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::authority::TargetSelector;
use crate::extensions::Extensions;
use crate::id::{
    ActorPrincipalId, AuthorizationRecordId, CorrelationId, EventId, RequestId, TenantId, ThreadId,
};

#[cfg(test)]
mod v0_4;

/// The command-protocol version this build speaks (ADR-036): `reasonbraid/0.5`
/// added the envelope's `extensions` slot.
pub const PROTOCOL_VERSION: &str = "reasonbraid/0.5";

/// The previous version, which a server still serves (ADR-036's window): the
/// envelope without `extensions`.
pub const PREVIOUS_PROTOCOL_VERSION: &str = "reasonbraid/0.4";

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
    /// Optional data for readers that know it (ADR-036), new in
    /// `reasonbraid/0.5` and refused in `reasonbraid/0.4`. The server decides
    /// nothing on it and, while no key is registered as preserved, stores none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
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

/// A committed event the server publishes after accepting a command (`ROADMAP.md` §9.1).
///
/// Every field is server-assigned; none is taken from a client's submission.
///
/// ⚠️ No route serves this shape. It is §9.1's design for a committed-event
/// envelope, and the event store does not hold half its fields (the thread
/// sequence, the actor, the occurrence time, the correlation and causation ids,
/// the authorization record, the schema and protocol versions). The events read,
/// `GET /v1/threads/{thread_id}/events`, serves `ThreadEventsPage`, published as
/// `crates/reasonbraid-server/schema/reads/thread-events.schema.json`. Serving
/// this envelope is a new command-protocol version under ADR-036
/// (`PHASE-8.6.3.3`).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CommittedEvent {
    pub protocol_version: String,
    pub event_id: EventId,
    /// Event name, e.g. `"thread.created"`. The full event catalogue is backlog 6.
    pub event_type: String,
    pub tenant_id: TenantId,
    /// The aggregate this event mutates; Phase 0's only aggregate is a thread.
    pub aggregate_id: ThreadId,
    pub aggregate_version: u64,
    pub thread_sequence: u64,
    pub actor_principal_id: ActorPrincipalId,
    /// RFC 3339 wall-clock time; ADR-010 pins the exact time type.
    pub occurred_at: String,
    pub committed_at: String,
    #[serde(default)]
    pub correlation_id: Option<CorrelationId>,
    #[serde(default)]
    pub causation_id: Option<RequestId>,
    pub authorization_record_id: AuthorizationRecordId,
    pub schema_version: u64,
    pub body: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;
    use schemars::schema_for;

    const COMMAND_FIXTURE: &str = include_str!("../fixtures/command-thread-create.json");
    const EVENT_FIXTURE: &str = include_str!("../fixtures/event-thread-created.json");
    const REJECT_FIXTURE: &str = include_str!("../fixtures/command-with-authoritative-fields.json");

    #[test]
    fn command_fixture_round_trips_canonically() {
        let parsed: CommandEnvelope = serde_json::from_str(COMMAND_FIXTURE).unwrap();
        let fixture: serde_json::Value = serde_json::from_str(COMMAND_FIXTURE).unwrap();
        assert_eq!(serde_json::to_value(parsed).unwrap(), fixture);
    }

    #[test]
    fn event_fixture_round_trips_canonically() {
        let parsed: CommittedEvent = serde_json::from_str(EVENT_FIXTURE).unwrap();
        let fixture: serde_json::Value = serde_json::from_str(EVENT_FIXTURE).unwrap();
        assert_eq!(serde_json::to_value(parsed).unwrap(), fixture);
    }

    #[test]
    fn command_rejects_client_supplied_authoritative_fields() {
        // The checked-in golden fixture injects several authoritative fields at once.
        let err = serde_json::from_str::<CommandEnvelope>(REJECT_FIXTURE).unwrap_err();
        assert!(err.to_string().contains("unknown field"), "got: {err}");

        // Each authoritative field is rejected on its own, not merely as a group.
        let base: serde_json::Value = serde_json::from_str(COMMAND_FIXTURE).unwrap();
        for field in [
            "tenant_id",
            "actor_principal_id",
            "thread_sequence",
            "authorization_record_id",
            "occurred_at",
        ] {
            let mut tampered = base.clone();
            tampered[field] = serde_json::json!("tampered");
            let result = serde_json::from_value::<CommandEnvelope>(tampered);
            assert!(
                result.is_err(),
                "client-supplied `{field}` was not rejected"
            );
        }
    }

    #[test]
    fn envelope_schemas_keep_the_published_vocabulary_strict() {
        use std::collections::BTreeSet;

        // ADR-036 freezes a version's vocabulary and requiredness. These are
        // authored protocol expectations, independent of disposable exports.
        let cases: [(schemars::Schema, &[&str], &[&str]); 2] = [
            (
                schema_for!(CommandEnvelope),
                &[
                    "authority_context",
                    "body",
                    "client_context",
                    "expected_aggregate_version",
                    "extensions",
                    "idempotency_key",
                    "operation",
                    "protocol_version",
                    "request_id",
                ],
                &[
                    "body",
                    "client_context",
                    "idempotency_key",
                    "operation",
                    "protocol_version",
                    "request_id",
                ],
            ),
            (
                schema_for!(CommittedEvent),
                &[
                    "actor_principal_id",
                    "aggregate_id",
                    "aggregate_version",
                    "authorization_record_id",
                    "body",
                    "causation_id",
                    "committed_at",
                    "correlation_id",
                    "event_id",
                    "event_type",
                    "occurred_at",
                    "protocol_version",
                    "schema_version",
                    "tenant_id",
                    "thread_sequence",
                ],
                &[
                    "actor_principal_id",
                    "aggregate_id",
                    "aggregate_version",
                    "authorization_record_id",
                    "body",
                    "committed_at",
                    "event_id",
                    "event_type",
                    "occurred_at",
                    "protocol_version",
                    "schema_version",
                    "tenant_id",
                    "thread_sequence",
                ],
            ),
        ];
        for (schema, fields, required) in cases {
            let schema = serde_json::to_value(schema).unwrap();
            assert_eq!(schema["type"], "object");
            assert_eq!(schema["additionalProperties"], false);
            let actual_fields: BTreeSet<_> = schema["properties"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            let actual_required: BTreeSet<_> = schema["required"]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value.as_str().unwrap())
                .collect();
            assert_eq!(
                actual_fields,
                fields.iter().copied().collect::<BTreeSet<_>>()
            );
            assert_eq!(
                actual_required,
                required.iter().copied().collect::<BTreeSet<_>>()
            );
        }
    }

    /// Export ignored local schemas from the current authored envelope types:
    /// `cargo test -p reasonbraid-core --lib write_schema_goldens -- --ignored`.
    /// The historical command name remains compatible; never stage its outputs.
    #[test]
    #[ignore]
    fn write_schema_goldens() {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;

        let root = crate::repository_root().expect("run the exporter inside the repository");
        #[cfg(unix)]
        let source_device = std::fs::metadata(&root).unwrap().dev();
        let mut directory = root;
        for component in ["crates", "reasonbraid-core", "schema"] {
            directory.push(component);
            let metadata = match std::fs::symlink_metadata(&directory) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    std::fs::create_dir(&directory).unwrap();
                    std::fs::symlink_metadata(&directory).unwrap()
                }
                Err(error) => panic!("inspect schema directory: {error}"),
            };
            assert!(metadata.is_dir(), "schema directory must be real");
            #[cfg(unix)]
            assert_eq!(
                metadata.dev(),
                source_device,
                "schema directory left the volume"
            );
        }
        for (name, schema) in [
            ("command-envelope.schema.json", schema_for!(CommandEnvelope)),
            ("committed-event.schema.json", schema_for!(CommittedEvent)),
        ] {
            let destination = directory.join(name);
            match std::fs::symlink_metadata(&destination) {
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
            let text = serde_json::to_string_pretty(&schema).unwrap() + "\n";
            std::fs::write(destination, text).unwrap();
        }
    }
}
