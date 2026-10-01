# Channel 6 and `reasonbraid/0.5`, counted before they are built (`PHASE-8.6.4.1`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PHASE-8.6.4.1`
- **Work unit:** `REASONBRAID-DOC-0227`
- **Date:** 2026-10-01

## Context

ADR-036 (`docs/adr/036-protocol-compatibility-and-extension.md`) names channel
version 6 and command protocol `reasonbraid/0.5` as the first versions built under
it: each message gains an `extensions` slot, the server states the versions it
serves, and it serves the previous version unchanged. This record measures what
that change touches and settles the choices ADR-036 left to the build.

## What it touches

Measured with `git grep` on 2026-10-01:

- **The constants:** `PROTOCOL_VERSION` (`crates/reasonbraid-core/src/envelope.rs`)
  and `CHANNEL_VERSION` (server `crates/reasonbraid-server/src/node_channel.rs`,
  node `crates/reasonbraid-node/src/channel.rs`) are used 35 times in 11 product
  source files, among them the CLI, the MCP server (which builds envelopes) and the
  node.
- **The checks:** two exact-match checks on the command protocol
  (`crates/reasonbraid-server/src/api.rs`, `create_thread` and `thread_command`)
  and one on the channel (`check_version`, called by every channel handler).
- **The clients spelling a version by hand:** `scripts/load_harness.sh`
  (`reasonbraid/0.4`) and `scripts/demo_two_host.sh` (`channel_version: 5`); the
  book's examples on the CLI, node-channel and protocol pages, which tests already
  hold to the current version.
- **The tests:** 20 test files build envelopes or channel messages through the
  constants, so they move with the bump; none sends a previous version on purpose
  except the two refusal tests.
- **Enrolment:** carries no `channel_version`, and its `key_secret` is written to
  `node_keys` (both columns `NOT NULL`, `migrations/0008_node_enrollment.sql`) and
  read by nothing in product code; only two enrolment tests read the row.

## Decision

The choices ADR-036 left to the build:

1. **The slot is one type, in `reasonbraid-core`:** a map from key to JSON value,
   validated as ADR-036 §3 states: keys `<namespace>.<name>`, lowercase,
   dot-separated, at most 64 bytes; at most 16 keys; at most 4,096 bytes
   serialized. The bounds are deliberately small: a handshake today is a few
   hundred bytes, and the slot carries optional data, not payloads. A violation is
   refused `400` with one new reason code, `invalid_extensions`, registered in the
   book's error list.
2. **The range is stated as `{"min": N−1, "max": N}`**: in the version-6 handshake
   response, and in the message of every `protocol_incompatible` refusal on both
   protocols.
3. **A request is answered in its own version.** Request types gain the optional
   slot; a version-5 (or `0.4`) request that carries it is refused, because it is
   not that version's vocabulary. Response types gain the slot and the range as
   optional fields the server leaves out for the previous version, so a version-5
   node, which refuses unknown fields, reads exactly what it reads today.
4. **The previous version's schemas stay published, frozen.** Today's goldens are
   copied, unchanged, to a `5/` (channel) and `0.4/` (envelope) directory beside
   the current ones, which are regenerated for the new versions. The frozen copies
   are the previous version's contract and the window tests' reference.
5. **The window is proven against the frozen contract:** hand-built version-5
   requests (handshake, poll, events, ack, heartbeat) and `0.4` commands against a
   server at the new versions, each accepted, and each response holding only the
   fields its frozen schema names.
6. **Enrolment is versioned:** version 6 carries `channel_version`; an enrolment
   without one is version 5. `key_secret` is required in 5 and refused in 6, and a
   version-6 enrolment stores none.
7. **Every client moves to the new versions** through the constants; the two
   scripts are updated by hand.

## The children

In this order: `.6.4.2` the slot type and its bounds; `.6.4.3` `reasonbraid/0.5`
and its window; `.6.4.4` channel 6 and its window; `.6.4.5` versioned enrolment
and `key_secret`; `.6.4.6` the book and the error list. Each publishes its schemas
and keeps the published-protocol tests green.

## answers:

- **Why not keep the previous version's Rust types?** Two copies of every message
  would drift. Optional fields on one type, and a check that refuses the slot in
  the previous version, keep a single source and make the difference explicit.
- **Why freeze the old schemas rather than regenerate them?** Nothing generates a
  previous version any more; the frozen file is exactly what an older
  implementation was built against.
