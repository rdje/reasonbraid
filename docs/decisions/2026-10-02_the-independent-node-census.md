# A node written from the published page alone, counted before it is written (`PHASE-8.6.5.1`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PHASE-8.6.5.1`
- **Work unit:** `REASONBRAID-DOC-0229`
- **Date:** 2026-10-02

## Context

G8 (`ROADMAP.md` §19.6) asks that an implementation written without this
repository's code can take part, and `PHASE-8.6.5` is that exercise: a node in
Python, built from `docs/book/src/protocol.md`, `docs/book/src/node-channel.md`
and the published schemas, that enrols, hand-shakes with the certificate proof,
takes a work item and reports a result against a running `rb-server`, with no
database access and no Rust type. This record counts, step by step, what the
published material gives such a node, before a line of it is written.

## What the page gives, step by step

Measured on 2026-10-02 at `bddb0d01`:

| Step | Published? | Where |
| --- | --- | --- |
| Obtain a token (an administrator's act over the command protocol) | yes | the command protocol and `POST /v1/nodes/enroll-tokens` in the book |
| Enrol at channel 6 | yes | `enroll-request` / `enroll-response` schemas; the example on the node-channel page |
| Hand-shake with the certificate proof | yes, to the byte | the protocol page's proof section, tested against the server |
| Poll, ack, heartbeat | yes | their schemas |
| **Read the work item a poll hands it** | **no** | `poll-response` types each command's `payload` as `true`, any JSON. The server builds it by hand in `threads::work_payload` (`kind`, `agent_role`, `subject`, `objective`, `reservation`, `reservation_reason`, `allow_possible_duplicate`, and `target_event_id` for a revision). The book mentions `allow_possible_duplicate` in the replay sections, but shows no work item and lists none of its fields: `git grep -n '"objective"' -- docs/book \| grep -c reservation` → 0 |
| **Report the result** | **no** | `events-request` types `payload` as `true`. The server reads seven fields by hand (`crates/reasonbraid-server/src/api.rs`: `kind` = `work_result` or `work_dead_lettered`, `command_id`, `content`, `usage`, `attempt_id`, `nul_positions`, and `reason` for a dead letter). The book names the `work_result` event on 8 lines and shows one partial example, an `rb-journal` listing (`node-channel.md`: `kind`, `attempt_id`, `content`); `command_id`, `usage` and `nul_positions` appear in no example, and `work_dead_lettered` on no line (`git grep -n work_dead_lettered -- docs/book` → 0) |
| Honour the cached admission decision before dispatch | partly | the replayed command's `authz_ref`, `policy_digest`, `decided_at` and `revocation_epoch` are published; the rule a node applies to them is described for the Rust node in the node-channel chapter, not as a contract |

The Rust node also sends `work_kind` and `reservation_id` in its result; the
server reads neither (it settles the reservation named on its own work item, by
`SIGNOFF-REPAIR`'s rule that a node's payload never names what is settled).

**Tooling.** The Python standard library has no ECDSA, and `cryptography` is not
installed here. The certificate proof needs only ECDSA P-256 with SHA-256 in DER,
which `openssl dgst -sha256 -sign` produces from the enrolment's PKCS#8 key; the
OpenSSL 3.6.4 on this host does it. So the node can be standard library plus the
`openssl` binary, which is what an outside implementer is likely to have.

## Decision

1. **Publish the two work payloads before the node is written.** Each becomes a
   typed message with a JSON Schema generated from it and held to it, as the
   channel's messages are (`PHASE-8.6.3.1`): the work item the server enqueues,
   and the result a node reports (both kinds). The server builds the one and
   reads the other through those types, so the schema cannot drift from what is
   served or read. The book's node-channel page documents both, with examples a
   test parses. This is a core change to what the payloads promise, not to the
   channel's envelopes, and the payloads stay inside `payload`, so no channel
   version changes; a field the server ignores is not published.
2. **The node is a Python program in the repository**,
   `scripts/independent_node/node.py`, standard library plus `openssl`, each
   message it sends or reads annotated with the book section or schema it
   follows. ⚠️ Stated plainly: it is written by the same hand that knows the code,
   so "from the page alone" is a discipline, not an experiment with a stranger.
   The discipline is mechanical where it can be: the program imports nothing
   from the repository, reads no database, and a check refuses it if it names a
   Rust source path.
3. **It runs against a live server** from a server integration suite that
   starts the server, sets up a tenant, a role, a thread with an accepted
   invitation and a token through the public API, runs the Python node as a
   child process, and checks the contribution folded into the thread. The suite
   joins `scripts/run_pg_tests.py`'s list.
4. **What it cannot do is recorded and owned**, each item as a leaf: the
   admission-decision rule is the first candidate, since a node outside this
   repository is trusted to honour it and nothing on the server can tell.

⚠️ **What was done, and where it differs from point 1** (`PHASE-8.6.5.2`,
2026-10-02). The work item is byte-for-byte what the server sent before: a test
compares the typed one with the hand-built object for `contribute`, `revise` and a
budget denial. The report is not quite: reading it through a strict type narrows
what the server accepts within version 6. A report with a field the server does
not read, or without `content` or `reason`, is now refused in the receipt, where
before an unknown field was ignored and a missing `content` was read as empty.
That is a wire change ADR-036 would
normally put behind a version, and it is taken without one for two reasons. No
implementation outside this repository exists yet. The one inside it, the Rust
node, keeps working: the four fields it sent and the server never read
(`work_kind`, `reservation_id`, and `cost` and `confidence` in `usage`) are
accepted and ignored, unpublished, and the next channel version drops them. A
refused report changes nothing but its receipt, so a corrected one can follow.

## The children

In this order: `.6.5.2` the work item and the result published as typed
messages; `.6.5.3` the Python node and its live suite; `.6.5.4` what it could
not do, recorded and owned, and the book's *what a second implementation cannot
do yet* brought up to date.

## answers:

- **Why not let the Python node read the Rust node's payloads and copy them?**
  That is reading the code, which the exercise exists to rule out; a shape that
  is only in the code is exactly what an outside implementer cannot see.
- **Why no channel version bump for publishing the payloads?** Nothing on the
  wire changes: the payloads are what the server already sends and reads, and
  publishing them states a contract that was implicit. A later change to them
  is a version under ADR-036.
