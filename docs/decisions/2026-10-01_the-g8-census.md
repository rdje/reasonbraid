# G8, counted against what exists: the gate's evidence is mostly unbuilt (`PHASE-8.6.1`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PHASE-8.6.1`
- **Work unit:** `REASONBRAID-DOC-0224`
- **Date:** 2026-10-01

## Context

`PHASE-8.6` is the last lane of Phase 8 and the one the director's order of
2026-09-29 (`REASONBRAID-DOC-0209`) puts after store-and-forward and the tenant
export: the protocol extension process, the independent implementation exercise,
and the G8 exit. This record is the census taken before anything is built.

What the roadmap requires of G8, by line:

- §19.6 (`ROADMAP.md:2070`): *"G8 Compatibility | upgrade/rollback, old-node
  window, adapter conformance | stable public protocol"*.
- §20.10 (`:2291`, `:2293`): *"protocol extension process and independent
  implementation exercise"*; *"External implementations interoperate without
  sharing ReasonBraid's database or trusting its internal types."*
- §9.5 (`:908`–`:914`), the compatibility policy G8 tests: version the protocol and
  every event and body schema; readers ignore known-safe additive fields; breaking
  changes need a negotiated profile and a migration plan; upcasters are
  deterministic and tested; capability negotiation is explicit.
- §17.6 (`:1901`): expand, migrate, contract; new binaries tolerate old and new
  representations; contraction only after compatibility windows and rollback
  points; upcasters tested against a permanent fixture corpus.
- §19.1 (`:1984`–`:1991`): JSON Schema, OpenAPI, *"AsyncAPI or equivalent"*,
  golden fixtures.
- §21 (`:2318`–`:2326`): wire compatibility negotiated by protocol, profile and
  capability; breaking changes need migration tooling, a compatibility window and
  an ADR. ADR 028 (product versioning and support window, `:2427`) is owned by
  `PHASE-9.4`.

## Method

A read-only survey of the code, the tests, the scripts, the book, the ADRs, the
decisions and the task trees, then a second pass that re-derived every figure
below by its own command. One survey figure did not re-derive and is not used:
it counted 164 `deny_unknown_fields` uses, and the re-derivation finds 184
attribute lines in 35 source files (`git grep -h -E
"#\[serde\([^]]*deny_unknown_fields" -- 'crates/*/src/*' | wc -l`), with 16 more
lines naming it in comments.

## What exists, item by item

| G8 item | Verdict | Evidence |
| --- | --- | --- |
| A versioned protocol | **built, exact match only** | `PROTOCOL_VERSION = "reasonbraid/0.4"` (`crates/reasonbraid-core/src/envelope.rs:19`), checked by two handlers (`crates/reasonbraid-server/src/api.rs:9962`, `:10077`) and refused `400 protocol_incompatible` on any other value; `CHANNEL_VERSION = 5` on both sides (`crates/reasonbraid-server/src/node_channel.rs:75`, `crates/reasonbraid-node/src/channel.rs:32`), `check_version` is `==` (`crates/reasonbraid-server/src/node_channel.rs:2130`). Nothing negotiates; the channel went 1 → 5 without a window |
| An old-node window | **absent** | no supported-version range, no minimum, no node software version in enrolment (`NodeEnrollRequest`); `git grep -E "min_supported\|MIN_[A-Z_]*VERSION\|supported_versions\|version_window" -- crates` → nothing. The one skew rule written down (`crates/reasonbraid-node/src/channel.rs:242`–`:249`) says node and server ship together |
| Upgrade | **built** | `crates/reasonbraid-server/tests/migration_upgrade.rs`, 11 tests, each moving an existing database forward from an earlier migration |
| Rollback | **documented, never exercised** | `docs/runbooks/rollback-suspension-disaster-recovery.md` describes it; migrations are forward-only, nothing tests a downgrade or an older binary against a newer schema (`git grep -i "downgrade\|rollback" -- 'crates/*/tests'` → nothing) |
| Adapter conformance | **built for in-process Rust adapters** | `crates/reasonbraid-adapter/src/certification.rs`, `certify<A: Adapter>`; the "third party" is a Rust type in a test. Out-of-process harnesses and resolvers have no conformance suite, and the resolver worker protocol is unpublished by decision (`docs/book/src/adapter-boundary.md`). Open defects deferred to G9: `SIGNOFF-REPAIR.10.2` |
| A published contract an outsider can build against | **two schemas, one of which nothing emits** | `crates/reasonbraid-core/schema/command-envelope.schema.json` and `committed-event.schema.json`, golden-checked against the types. The server's events read (`crates/reasonbraid-server/src/api.rs:10579`) returns a different shape from `CommittedEvent`, which nothing outside `reasonbraid-core` builds. No per-operation body schema, no node-channel schema, no OpenAPI or AsyncAPI (`git ls-files` finds none) |
| A protocol extension process | **absent** | no ADR, no registry, no documented way to add a field, an operation or an event. The wire is strict (the 184 attributes above), which a decision chose (`docs/decisions/2026-09-06_envelope-representation.md`) and which reverses §9.5's *"readers ignore known-safe additive fields"*; the only forward-compatible path is `ReasonCode::Unknown` |
| An independent implementation | **absent** | the clients that use no Rust type and no database are a load harness in shell (`scripts/load_harness.sh`) and the web console's reads; the CLI shares `reasonbraid_core` types; `rb-mcp` reads the database; A2A is a mapper with no route (`SIGNOFF-REPAIR.6.3.2`, deferred). No second node implementation exists: the node crate depends on `reasonbraid-core`, and the server's tests depend on the node crate |
| The gate and subtraction records | **absent for G8** | the earlier ones are prose tables (`docs/decisions/2026-09-08_phase7-gate-record.md`, `2026-09-30_phase3-subtraction-record.md`); none carries §19.8's field structure |

## Found along the way

Two pages and records say something the code does not do. Both are class 3 under
`REASONBRAID-DOC-0162` and preempt the build:

- `docs/book/src/node-channel.md` shows a handshake with `"channel_version": 4`
  and a receipt with `"channel_version": 1`. The server accepts exactly 5, so a
  node written from the book's examples is refused `400 protocol_incompatible`:
  `SIGNOFF-REPAIR.11.78`.
- `docs/decisions/2026-09-08_sdk-compatibility-matrix-schema.md` names *"the MCP
  2026-07-28 baseline"* as a protocol profile; the served MCP version is
  `2025-11-25`, which `SIGNOFF-REPAIR.6.8` found and corrected in the crate's own
  comment but not here: `SIGNOFF-REPAIR.11.79`.

## Decision

G8's evidence is mostly not built, so `PHASE-8.6` is a build lane, not a gate
reading. It is decomposed into these children, in this order, after
`SIGNOFF-REPAIR.11.78` and `.11.79`:

1. **`.6.2` the compatibility and extension policy, decided in an ADR.** What a
   version number promises; what an additive change and a breaking change are;
   the wire's stance on unknown fields, settling the conflict with §9.5 openly
   rather than by default; the old-node window a server serves; and the process a
   new field, operation or event follows (proposal, review, registration, the
   book, the fixtures). It covers the protocol; the product's release and support
   window stay ADR 028's (`PHASE-9.4`).
2. **`.6.3` the published contract.** Machine-readable schemas for what an
   independent node and client must speak: the node channel's messages and the
   command bodies they need, generated from the types and golden-checked like the
   envelopes; the committed-event schema made to describe what is served, or
   withdrawn; and the book's examples validated against the schemas, so a stale
   example fails a test.
3. **`.6.4` the old-node window, built as `.6.2` decides,** with a test that a
   node speaking the previous channel version is served, or refused by a name the
   window states.
4. **`.6.5` the independent implementation exercise.** A node written in Python
   from the published schemas and the book alone (enrol, hand-shake with the
   certificate proof, take a work item, report a result) against a running
   `rb-server`, with no database access and no Rust type. What it could not do is
   recorded and owned.
5. **`.6.6` upgrade and rollback exercised:** the rollback runbook run, not only
   written: an upgrade, a rollback to the previous binary by the documented path,
   and the data checked.
6. **`.6.7` adapter conformance, judged for G8:** what *"adapter conformance"*
   requires at the gate, given the in-process suite, its deferred defects
   (`SIGNOFF-REPAIR.10.2`) and the unbuilt out-of-process kit; built, or deferred
   with a trigger the qualification review states.
7. **`.6.8` the G8 gate record and its subtraction record,** with §19.8's fields.

## answers:

- **Can G8 pass today?** No. Of its three named lines, upgrade is built, rollback
  is written but never run, the old-node window does not exist, and conformance
  covers only in-process Rust adapters. Neither build item of §20.10 exists.
- **Why a policy first?** Every later child depends on what a version promises
  and whether the wire tolerates unknown fields. Building schemas or a window
  before that would encode a policy nobody decided.
- **Why a node and not a client for the exercise?** An HTTP client without Rust
  types already exists in shell. The node channel is the surface an outside
  implementer most needs, and the one nobody has implemented twice.
