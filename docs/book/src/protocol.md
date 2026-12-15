# The published protocol

## In short

This chapter is for anyone writing a client or a node for ReasonBraid without
using this repository's code. It lists everything a program sends or receives
and the rules for what is accepted. ReasonBraid speaks two versioned protocols
over HTTP with JSON bodies. A server serves its version and the one before it,
so it can be upgraded before its clients and nodes. Every message is strict: an
unknown field is refused, not ignored.

## Who this is for

This page is for someone writing a client or a node for ReasonBraid without
using this repository's code. Everything a program sends or receives is listed
here, with the files that describe it exactly and the rules that decide what is
accepted. Where this page and a schema file disagree, the schema is the
generated one, and a test fails until the page is corrected.

## The two protocols

ReasonBraid speaks two versioned protocols over HTTP with JSON bodies.

| Protocol | Who speaks it | Version today | Carried in |
| --- | --- | --- | --- |
| The command protocol | clients: people's tools, scripts, the CLI | `reasonbraid/0.5`; `reasonbraid/0.4` still served | every command envelope's `protocol_version` |
| The node channel | agent nodes, which do work for the network | `9`; `8` still served | `channel_version` on requests and versioned replies; enrollment/rotation replies use the request's version |

A version names one exact vocabulary: the messages, their fields, which are
required, and what each means. Any change to a message's fields is a new version
(ADR-036, `docs/adr/036-protocol-compatibility-and-extension.md`), and **a server
serves its version and the one before it**, answering each request in the
version it came in, so a server can be upgraded before its clients and nodes.

- **The command protocol** is at `reasonbraid/0.5`, which added the envelope's
  `extensions` slot; `reasonbraid/0.4` is still served, exactly as before, and an
  `0.4` envelope that carries `extensions` is refused `invalid_extensions`. Any
  other version is refused `400 protocol_incompatible`, and the message names the
  range: `{"min": "reasonbraid/0.4", "max": "reasonbraid/0.5"}`.
- **The node channel** is at version `9`, adding the separate role-bound mailbox
  endpoint and its three closed request/response schemas. Version8 remains served
  with exactly its original sixteen schemas, including independently measured
  `usage.calls`. Both ordinary handshakes state `serves: {"min": 8, "max": 9}`;
  other versions receive `protocol_incompatible` before effects. Enrollment is
  versioned with no `key_secret`; unversioned enrollment remains retired5.
  Mailbox admission requires the actual current signed9 token/epoch binding;
  an8 credential with a9 body receives401. Advance remaining7 nodes to8 and drain
  original7 reports before moving the server to9/8. Upgrade the server first,
  then Rust nodes; saved8 reports stay8. The independent Python writer remains8
  and receives no mailbox commands. Focused publication and actual HTTP/PG checks
  are distinct from full verification, actual old-binary/rollback, issuer and
  provider qualification. On Darwin arm64, operators can select the mailbox
  Worker with the [explicit node CLI configuration](messages.md#select-mailbox-progress-in-the-node-cli).
  See [the node channel](node-channel.md#versions-and-compatibility).

**Command envelopes and typed request bodies are strict.** A field the server
does not know is refused, so a misspelled field fails loudly.

Current channel9 and preserved8 enrollment and rotation response schemas forbid
unknown core fields, matching the Rust node readers. Enrollment validates the original
response text before returning its existing JSON value: an extra top-level
`"forged_authority": true`, a duplicate `node_id`, or a missing/wrongly typed
required field is a malformed response. The Rust Node validates certificate
expiry with the shared UTC reader. Successful enrollment returns the original
timestamp text and optional field presence. Optional metadata such as
`"extensions": {"vendor.note": "optional"}` stays in the existing extension slot;
it grants no authority.

These two replies carry no `channel_version`; their vocabulary is selected by
the associated request. The earlier strict-core repair changed no field or
serialized server body. Current9 retains those exact ordinary8 contracts. The
frozen7 publications retain their original permissive
response flags as historical facts. The exact current-versus-frozen comparison
permits only these two root strictness corrections in the ordinary envelopes;
all other ordinary fields and work-item contracts stay equal. Mailbox9 adds
three separate schemas. Four actual node HTTP controls, that schema
comparison and the current exporter pass. Full server/window qualification
remains pending; these focused checks add no live rollout claim.

## UTC timestamp examples

The shared `UtcTimestamp` JSON type normalizes explicit offsets to UTC and
writes a `Z` suffix. Its seconds use zero, three, six or nine fractional
digits, preserving the represented instant.

| Accepted input | Canonical JSON value |
| --- | --- |
| `2026-12-04T11:30:00.1+01:00` | `2026-12-04T10:30:00.100Z` |
| `2016-12-31T18:59:60.000001-05:00` | `2016-12-31T23:59:60.000001Z` |
| `-0001-01-01T00:00:00+00:30` | `-0002-12-31T23:30:00Z` |

Both the local date in the input and the normalized UTC instant must fit the
supported calendar, from year `-262143` through `+262142`. The JSON Schema
uses the `date-time` format. Follow an endpoint's stated timestamp format
where it specifies one. Fields that use the strict CLI RFC 3339 reader take a
four-digit calendar year and an explicit offset or `Z`.

## Where the schemas are

Each message is published as a JSON Schema (draft 2020-12), generated from the
types the server reads and writes. The book's examples are checked against the
same types. The preserved channel recipes define their original `date-time`
schema in the historical declarations. Current core envelopes, command bodies,
the operation catalogue, events-read and current channel schemas are ignored
local exports. Generate them before using their paths below. `make schemas`
exports the complete current and historical set serially with the locked
dependencies, without a database or browser. To export just one contract family,
use its individual recipe:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-core --lib write_schema_goldens -- --ignored
python3 -B scripts/project_env.py cargo test -p reasonbraid-core --lib write_historical_envelope_schemas -- --ignored
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib write_command_schemas -- --ignored
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib write_read_schemas -- --ignored
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib write_node_channel_schemas -- --ignored
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib channel_8_preservation_write_historical_channel_8_schemas -- --ignored
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib write_historical_channel_7_schemas -- --ignored
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib write_historical_channel_6_schemas -- --ignored
python3 -B scripts/project_env.py cargo test -p reasonbraid-server --lib write_historical_channel_5_schemas -- --ignored
```

The core envelope and server schema controls compile and run without the
current export files. The historical `reasonbraid/0.4` envelope is also an
ignored export, regenerated from preserved pre-extension declarations in
`crates/reasonbraid-core/src/envelope/v0_4.rs`. Its vocabulary, required fields
and rejection of extension/authority fields have focused controls. The generated
bytes reproduce the old publication; this is no replay of the old server binary.
Channel `8` now also has a preserved authored recipe at
`crates/reasonbraid-server/src/node_channel/schema_history/v8.rs`. It reuses
the immutable7 envelopes/work item, preserves8's strict enrollment/rotation
response schemas and uses the separate counted `WorkReportV8`. Fifteen
serialized schemas match the ordinary9 declarations byte for byte. The current
work-item schema corrects two descriptions. A revision names the challenge
event, whose target is the contribution. Both channel versions carry that same
challenge ID. Current9 adds exactly three mailbox contracts. The historical
exporter generates sixteen ignored files under `node-channel/8/`. The current
exporter writes all nineteen in the root directory. Source/schema comparison
does not qualify an actual old binary, rollout or rollback.
Channel `7` is also generated from preserved authored declarations in
`crates/reasonbraid-server/src/node_channel/schema_history/v7.rs`, shared with
its unit and integration-test consumers. The sixteen exports reproduce the old
publication exactly. The two affected PostgreSQL suites compile without those
JSON files; this does not establish live PostgreSQL/window qualification.
Channel `6` also regenerates from the archived shared field models and its
original authored descriptions. Its sixteen exports reproduce exactly, including
the historical work-item wording later corrected in `7`. Channel `5` regenerates
its fourteen messages from the preserved pre-extension enrollment declaration
and archived shared fields, removing only the later extension/range additions.
It never published the work-payload pair; the recipe does not create one.
Authored vocabulary, requiredness and strictness checks cover command/read contracts; the server also checks operation/endpoint coverage,
public descriptions and the command example. The explicit writers
locate the current repository at runtime and retain the listed paths. Historical
schema controls use preserved authored contracts without exported JSON inputs.
This storage change does not change a protocol
version or its compatibility window.

The nine `make schemas` writers produce 98 current and historical contract
files. The Rust CI workflow runs the same writers and uploads these directories as
`reasonbraid-schemas` after successful checks. Choose the artifact for the exact
server revision you implement against; its operation catalogue points to the
corresponding command body contracts. This upload is configured but has not yet
run on Linux after the source-only migration; actual publication and artifact
verification remain pending. Regeneration from a checkout is available now.

| What | Files |
| --- | --- |
| The command envelope, `reasonbraid/0.5` | `crates/reasonbraid-core/schema/command-envelope.schema.json` |
| The command envelope, `reasonbraid/0.4`, regenerated from preserved historical source | `crates/reasonbraid-core/schema/0.4/command-envelope.schema.json` |
| Each command's body, and the catalogue of operations | `crates/reasonbraid-server/schema/command/` (`thread.create.schema.json` … `thread.cancel.schema.json`, `catalogue.json`) |
| The node channel's 17 message contracts, version `9` | `crates/reasonbraid-server/schema/node-channel/` (`enroll-request` … `heartbeat-response`, plus the three mailbox schemas) |
| Preserved version `8`, all 14 messages and two work payloads, regenerated from authored sources | `crates/reasonbraid-server/schema/node-channel/8/` |
| The node channel's 14 messages and two work payloads, version `7`, regenerated from historical source | `crates/reasonbraid-server/schema/node-channel/7/` |
| The work a node is handed and the report it sends back, the two payloads inside the channel's commands and events, current channel `9` (same ordinary payloads as preserved8) | `crates/reasonbraid-server/schema/node-channel/` (`work-item`, `work-report`); [the node channel](node-channel.md#the-work-a-node-is-handed-and-what-it-reports) explains them |
| A thread's event history, as the events read serves it | `crates/reasonbraid-server/schema/reads/thread-events.schema.json` |

⚠️ `crates/reasonbraid-core/schema/committed-event.schema.json` describes a
richer committed-event envelope that **no route serves**; do not build against
it. The events read's shape is the one above.

## Prepared channel9 mailbox request

The mailbox vocabulary is published from the actual closed server DTOs. It
covers all eight intents listed in [the mailbox contract](messages.md#independent-node-request-data),
with no new field or command added to8. The production9/8 router mounts
`POST /v1/nodes/mailbox`; every operation requires the original current signed9
session. Current `write_node_channel_schemas` and `make schemas` include these
three contracts in the root `node-channel/` publication. The explicit9 recipes
below remain useful aliases for exporting just this family.
The hosted schema artifact follows `make schemas`. When comparing it
with a local checkout, use the canonical files written by that run.

Regenerate this prepared request schema separately:

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-server --lib \
  mailbox::transport::codec::request_schema::prepared_request_schema_write_prepared_channel9_request_schema \
  -- --ignored --exact --test-threads=1
```

The ignored output is
`crates/reasonbraid-server/schema/node-channel/9/mailbox-request.schema.json`.
This optional alias is byte-identical to the current request in the root
`node-channel/` directory, which `make schemas` exports with both mailbox
response contracts. Keep the generated JSON out of Git.

The schema closes the five outer fields and every intent's fields, fixes the
version to9, requires a positive lease epoch and publishes the existing finite
frame limit. `x-rb-max-json-bytes` names the encoded frame allowance;
`x-rb-max-utf8-bytes` names decoded token/reason byte limits. These annotations
need the codec's byte checks: standard schema string lengths count characters.
Node/Role identifiers reuse the shared published identifier schemas; the codec
also validates complete UUID syntax and preserves submitted identity text.
Submitted reasons are nonblank, bounded and free of control characters.

Three selected schema/actual-codec/export controls pass on the final source,
including uppercase identity preservation and reason byte/control boundaries;
formatting also passes. Regenerate the ignored output for your checkout.
These checks are not a full JSON Schema validator, authenticated9 HTTP/window,
old-binary/rollback or provider qualification. Parsed DATA supplies no authority,
original receive, custody or execution owner.

## Prepared channel9 mailbox responses

The original and metadata response recipes derive from the actual server
serializers. They retain separate carriers: the original response contains the
full command and request correlation; metadata has no body or credential field.
Their encoded allowances are413166 and22528 bytes respectively. Standard schema
constraints do not replace the bounded readers, UUID parsing, UTF-8 byte checks,
chronology or cross-field state checks described in [the mailbox contract](messages.md#prepared-closed-transport-envelopes).

The Rust Node reads live metadata timestamps in shared UTC. Claim and Empty
decisions, exposure and receipt, start checks, report acceptance and correction
publication carry their original server instants as `date-time` strings.

The original response's reservation window uses `date-time` strings for
`issued_at` and `expires_at`. The shared UTC type supplies the same
`date-time` schema directly. The reader accepts the existing offset forms
and compares the instants in UTC. For example, `2026-12-04T11:30:00.1+01:00`
is written as `2026-12-04T10:30:00.100Z`. The reader preserves the existing
extended-year range and leap-second ordering. Offsets such as `+24:00`
are invalid.

Regenerate both prepared responses with:

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-server --lib \
  mailbox::transport::metadata::response_schema::prepared_response_schema_write_prepared_channel9_responses \
  -- --ignored --exact --test-threads=1
```

The ignored files are `mailbox-original-response.schema.json` and
`mailbox-metadata-response.schema.json` under
`crates/reasonbraid-server/schema/node-channel/9/`. Regenerate the separate
[request recipe](#prepared-channel9-mailbox-request) as well. The current `make schemas` publication includes these contracts at
`crates/reasonbraid-server/schema/node-channel/` along with the request and the
sixteen ordinary contracts. Historical8 remains unchanged. An export supplies
DATA contracts, not a signed credential, opt-in or execution permission.

Metadata publishes thirteen result kinds and fifteen refusal codes. Its nullable
history and authorization slots are required even when their value is `null`.
For example, a refusal without an authorization reference is:

```json
{
  "channel_version": 9,
  "result": {
    "kind": "refused",
    "reason": {"code": "window_closed"},
    "authorization_id": null
  }
}
```

Within `reported_usage`, omitted dimensions remain unknown. A known zero or
above-hold count retains that value; the independent reader checks represented
charges against the state and held dimensions. These data checks do not settle
a ledger, prove the remote origin or create an original receive/producer owner.
Four selected schema, actual encode/independent read and export controls pass,
including the full65536-byte escaped body, strict field refusals and required
nullable slots. This is not full JSON Schema validation. Signed9 admission is
enforced independently by the actual guarded service.
Full window/rollback/provider qualification remains separately owned.

## Sending a command

A command is a `CommandEnvelope` posted as JSON. `thread.create` goes to
`POST /v1/threads`; every other operation goes to
`POST /v1/threads/{thread_id}/commands`. `catalogue.json` lists each operation,
its endpoint and its body schema.

<!-- command-example -->
```json
{
  "protocol_version": "reasonbraid/0.5",
  "operation": "thread.create",
  "request_id": "req_0190a1b2-0000-7000-8000-000000000001",
  "idempotency_key": "create-1",
  "body": {
    "tenant_id": "ten_0190a1b2-0000-7000-8000-000000000002",
    "subject": "Event bus",
    "objective": "choose between the two candidate message brokers",
    "workflow_profile": "architecture_decision"
  },
  "client_context": {}
}
```

**Who is asking.** In the development profile, the only one ReasonBraid
qualifies today, the caller names its principal in the `x-reasonbraid-principal`
header, and the server trusts that header only in that profile. Internet
exposure is not claimed ([current qualification](qualification-review.md)).

**Retries.** A command retried with the same `idempotency_key` and body returns
the original result, a refusal included; the same key with a different body is
`idempotency_mismatch`.

## Running a node

A node talks to the server over the channel's routes (`/v1/nodes/…`, listed in
[the node channel](node-channel.md)):

1. **Enroll** once with a one-time token an administrator issued
   (`POST /v1/nodes/enroll`, with `"channel_version": 9`, the token's id and
   nonce, the node id and the host claim the token names; an example is on
   [the node channel](node-channel.md) page). The answer carries a workload certificate
   (`cert_der`) and its private key (`key_der`), both as hex-encoded DER; the key
   is PKCS#8, an ECDSA P-256 key.
2. **Hand-shake** (`POST /v1/nodes/handshake`) with a certificate proof, below.
   The answer replays the commands the node has not acknowledged, adjudicates
   any attempt the node is unsure about, and grants a lease: a fencing token and
   a lease epoch that every later `events`, `ack`, `poll` and `heartbeat` must
   carry.
3. **Work:** `poll` for commands, report results on `events`, `ack` the cursor,
   `heartbeat` to keep the lease. A fresh handshake is the only way back after
   the lease lapses.

### The certificate proof, to the byte

The handshake proves possession of the workload certificate's private key by
signing a fixed set of the request's own fields.

**The signed bytes** are those fields as one JSON object, in exactly this order,
with no whitespace:

1. `channel_version`
2. `node_id`
3. `last_acked_cursor`
4. `pending_operations`, an array of strings
5. `ambiguous_attempts`, an array of `{"attempt_id", "operation_id"}` objects,
   those two keys in that order
6. `nonce`

Strings are written as JSON strings: `"` and `\` escaped with a backslash,
control characters escaped, every other character, including non-ASCII, written
as UTF-8 and not escaped, and `/` not escaped. Numbers are plain integers.

**The signature** is ECDSA over P-256 with SHA-256, of those bytes, with the
certificate's private key, encoded as an ASN.1 DER `ECDSA-Sig-Value` and sent as
lowercase hex in `proof_signature`. The certificate itself goes in `cert_der` as
hex. The server accepts either hex case.

**The nonce** is any value the node has not used before; the server refuses a
nonce it has seen, so a captured request cannot be replayed. A UUID is enough.

For this handshake:

<!-- proof-example-handshake -->
```json
{
  "channel_version": 9,
  "node_id": "rol_0190a1b2-0000-7000-8000-000000000003",
  "last_acked_cursor": 3,
  "pending_operations": ["op_7"],
  "ambiguous_attempts": [{ "attempt_id": "patt_2", "operation_id": "op_7" }],
  "cert_der": "3082…the certificate, hex…",
  "proof_signature": "3045…the signature, hex…",
  "nonce": "0190a1b2-0000-7000-8000-00000000000a"
}
```

the signed bytes are exactly:

<!-- proof-example-handshake-coverage -->
```text
{"channel_version":9,"node_id":"rol_0190a1b2-0000-7000-8000-000000000003","last_acked_cursor":3,"pending_operations":["op_7"],"ambiguous_attempts":[{"attempt_id":"patt_2","operation_id":"op_7"}],"nonce":"0190a1b2-0000-7000-8000-00000000000a"}
```

**Rotation** (`POST /v1/nodes/rotate`) is proven the same way over four fields:
`channel_version`, `node_id`, `cert_der` (the hex string exactly as the request
carries it) and `nonce`. For this rotation:

<!-- proof-example-rotate -->
```json
{
  "channel_version": 9,
  "node_id": "rol_0190a1b2-0000-7000-8000-000000000003",
  "cert_der": "3082abcd",
  "proof_signature": "3045…the signature, hex…",
  "nonce": "0190a1b2-0000-7000-8000-00000000000b"
}
```

the signed bytes are exactly:

<!-- proof-example-rotate-coverage -->
```text
{"channel_version":9,"node_id":"rol_0190a1b2-0000-7000-8000-000000000003","cert_der":"3082abcd","nonce":"0190a1b2-0000-7000-8000-00000000000b"}
```

A test parses both requests from this page, builds the signed bytes the way the
server does when it verifies, and requires them to equal the bytes shown.

A proof that does not verify, and a certificate that is foreign, expired,
unregistered for the node or revoked, are all refused the same way:
`401 unauthorized`, saying nothing about which.

## Extensions

ADR-036 gives every message an optional `extensions` object for data a reader
may ignore: keys of the form `<namespace>.<name>`, lowercase and dot-separated.
The `rb` namespace is ReasonBraid's; any other belongs to whoever defines it. An
extension never grants or decides anything: the server makes no decision on an
extension key. The command envelope carries it from `reasonbraid/0.5`, and every
versioned channel message from channel `6`; it is not part of a proof's signed
bytes, which are the same in both channel versions. A slot outside its
bounds (more than 16 keys, a key longer than 64 bytes or not
`<namespace>.<name>`, more than 4,096 bytes of compact JSON) is refused
`invalid_extensions`.

Every `rb` key is listed in this table, and a commit that uses an `rb` key in the
product's code without listing it here is refused (`EXTENSION-REGISTRY`).
*Preserved* says whether the server stores the key with what it rides and
returns it on reads; a key not preserved is accepted and dropped.

<!-- extension-registry -->
| Key | Carried on | Type | Preserved | Owner |
| --- | --- | --- | --- | --- |

No `rb` key is registered yet.

## Errors

Every refusal is a JSON body with a stable `code` and a human `message`:

```json
{ "code": "protocol_incompatible", "message": "…" }
```

The codes, and what a client should do with each, are in
[Errors and reason codes](errors.md). A program should branch on `code`, never on
`message`.

## What a second implementation cannot do yet

- Authenticate a client other than through the development profile's header.
- **Everything above has been done by a node written outside this
  repository, but by only one.** `scripts/independent_node/node.py` is Python
  with the standard library and the `openssl` command, built from this page,
  [the node channel](node-channel.md) and the schemas alone. Against a live
  server it enrolls, proves its certificate, applies the cached admission
  decision's rule from
  [the node channel](node-channel.md#cached-decisions-152-adr-008), answers a
  thread's work, and gives up work it may not run. It rotates its certificate
  with the rotation proof above and keeps its lease past its first minute. After
  a crash it reports its pending operations and ambiguous attempts, trusts
  `known_events` instead of resending, and gives up an attempt the server cannot
  vouch for. The `independent_node` suite runs it each time, and a check refuses
  it if it imports anything outside the standard library or names a Rust source
  file. It was written by the same hand that knows the code: the page has been
  shown to be enough for that author, not yet for a stranger, and it calls no
  model provider, so a provider's own failures are exercised only by
  ReasonBraid's node.
- **The server cannot see whether a node honours the cached admission
  decision.** What holds whatever a node does: a result is authorized again when
  it arrives, so it folds only while the role still holds the authority. A
  refused result is kept as that work item's answer, and its reservation still
  settles. The rule keeps a node from spending provider calls on work whose
  authority may be gone; the thread is protected by the check on arrival.
