# ADR-036 — Protocol compatibility and extension: a strict core, an extension slot, and one version back

- **Departs from:** `ROADMAP.md` §9.5, §9.1 — recorded in the book's *Where the build departs from the plan on purpose* (`docs/book/src/qualification-review.md`)
- **Status:** `accepted` (the director chose the rule and the window on
  2026-10-01, `REASONBRAID-DOC-0225`; the build is evidence-gated by
  `PHASE-8.6.3`–`.6.5`). Its first versions are **built** (2026-10-01,
  `PHASE-8.6.4`; see *As built* below); the independent implementation
  (`PHASE-8.6.5`) was built on 2026-10-02 (`REASONBRAID-REPAIR-0648`–`0652`).
- **Date:** `2026-10-01`
- **Leaf:** `PHASE-8.6.2`
- **Requirements:** `ROADMAP.md` §9.5 (compatibility policy), §17.6 (expand,
  migrate, contract), §19.6 G8 (*old-node window*), §20.10 (*protocol extension
  process*), §21 (*breaking changes require … a compatibility window and an ADR*)

## Context

ReasonBraid speaks two versioned wire protocols that an outside implementation
must be able to speak without its database or its Rust types (§20.10's exit):

- the **command protocol**, `PROTOCOL_VERSION = "reasonbraid/0.4"`
  (`crates/reasonbraid-core/src/envelope.rs`), carried by every
  `CommandEnvelope`;
- the **node channel**, `CHANNEL_VERSION = 5`
  (`crates/reasonbraid-server/src/node_channel.rs`), carried by every channel
  message.

Both are matched exactly today: any other version is refused
`400 protocol_incompatible`, and nothing negotiates. Every message is strict
(`deny_unknown_fields`), by `docs/decisions/2026-09-06_envelope-representation.md`.
Nothing says when a change needs a new version: the channel's required `nonce`
arrived under version 5 (`SIGNOFF-REPAIR.4.2.2`), so a node that predates it is
refused for a missing field, not as `protocol_incompatible`
(`docs/book/src/node-channel.md`). The census
(`docs/decisions/2026-10-01_the-g8-census.md`) found no extension process and no
old-node window.

## Options

The rule for growth: (1) strict everything and a bump for every change; (2) a
strict core and an extension slot; (3) tolerant readers, as §9.5 words it. The
window: one version back; two; exact match until Phase 9. The director chose (2)
and one version back (`REASONBRAID-DOC-0225`); the record carries why the others
were rejected.

## Evidence

The census's measurements (`docs/decisions/2026-10-01_the-g8-census.md`), each
re-derived by its own command: exact-match checks at
`crates/reasonbraid-server/src/api.rs:9962`, `:10077` and
`crates/reasonbraid-server/src/node_channel.rs:2130`; 184 strict attributes; no
version range anywhere. No new measurement is published here; the rules below
are built and tested by `PHASE-8.6.3`–`.6.5`.

## Choice

### 1. What a version promises

A version names one exact vocabulary: the set of messages (and, for the command
protocol, operations), each message's **core** fields, which of them are
required, and what each means. A reader that knows version N reads every message
of version N exactly. **Any change to that vocabulary is a new version:** a
field added, removed or renamed, a field turning required, a meaning changed, a
message or operation added. Versions only increase, and a server never answers in
a version the request did not carry.

The `nonce` precedent is ruled on, not rewritten: under this ADR it would have
been a new channel version. Version 5, as shipped, includes it.

### 2. The core stays strict

Every message's core is `deny_unknown_fields`, as today: a core field the reader
does not know is refused, so a forged authoritative field or a misspelling fails
loudly. The 2026-09-06 decision stands for the core.

### 3. The extension slot

Every top-level message of the node channel, and the command envelope (once,
not in each operation's body), may carry an optional `extensions` object:

- **Keys are namespaced:** `<namespace>.<name>`, lowercase, dot-separated. The
  `rb` namespace is ReasonBraid's; any other is a third party's.
- **Readers may ignore** a key they do not implement and **must not read an
  absent key as `false`** (§9.5: *"absence differs from `false`"*).
- **An extension carries no authority.** The server never authorizes, admits,
  spends or decides on an extension key. A key that should decide something moves
  into the core, with a version bump.
- **Preservation is declared, not assumed.** An `rb` key the registry marks
  *preserved* is stored with what it rides and returned on reads; every other key
  is accepted, ignored and not stored. A third-party key is never stored: the
  slot is not a way to put unbounded outside data into a tenant's record.
- **Bounded.** The object's key count and size are bounded, and a request over
  either bound is refused by name. The bounds are set and measured by the leaf
  that builds the slot (`PHASE-8.6.4`).
- **Registered.** Every `rb` key is listed in one registry the book publishes,
  with its messages, its type, whether it is preserved, and the leaf that owns
  it; a check refuses an `rb` key used in code and missing there
  (`PHASE-8.6.3`).

### 4. One version back

A server at version N serves peers at N and N−1, answering each request in the
version it carries. A peer below N−1, or above N, is refused
`protocol_incompatible`, and the refusal names the supported range. The handshake
(channel) and the refusal (both protocols) state that range, so a peer learns it
without guessing. Upgrade order is §17.6's: the server first, then the nodes; the
window slides at the next version bump, when N−1's shapes go.

The first version built under this ADR is the one that introduces the slot and
the stated range: channel version 6 and command protocol `reasonbraid/0.5`. A
server at those versions therefore serves today's version 5 nodes and
`reasonbraid/0.4` clients unchanged, and that is the window's first test
(`PHASE-8.6.4`).

### 5. The extension process

How something new reaches the protocol:

1. **A leaf first**, naming the message, the field, its meaning, and whether it
   is an extension (optional and ignorable) or core.
2. **An extension:** register the key, implement it, and document it in the
   book's registry; no version bump.
3. **A core change:** a new version; the previous version's shapes kept for the
   window; the published schemas regenerated and their golden fixtures updated
   (`PHASE-8.6.3`); the book's examples updated, which a test enforces
   (`SIGNOFF-REPAIR.11.78`); the change log entry names the version.
4. **A breaking change** (a removal or a changed meaning) is a core change that
   also needs an ADR and a migration note for operators (§21).
5. **Promotion:** an extension moves into the core at a version bump; during the
   window the old key is still accepted and ignored.

### What this does not cover

Rust crate APIs (SemVer once their contract is declared, §21); the adapter SDK
(`SDK_VERSION`, an in-process contract, matched exactly); the tenant export
bundle (its schema version is the migration level, matched exactly); portable
cards (their own schema version); MCP and A2A (pinned external profiles). How
long a *release* is supported is ADR 028's (`PHASE-9.4`); this ADR's window is
counted in protocol versions, not releases.

## Consequences

- `PHASE-8.6.3` publishes schemas that carry `extensions` and the registry, and
  the check that keeps the registry complete.
- `PHASE-8.6.4` builds channel version 6 and `reasonbraid/0.5` with the slot,
  the stated range and the N−1 window, and proves a version 5 node and a
  `reasonbraid/0.4` client still work against them.
- `PHASE-8.6.5`'s independent node speaks the published version from the
  schemas alone.
- The book's node-channel and command pages gain a *Versions and compatibility*
  section when `.6.4` ships the behaviour; until then they state the exact match
  that is true.

## As built (2026-10-01, `PHASE-8.6.4`)

The first versions under this ADR, and where each rule lives:

| Rule | Built in | Commit |
| --- | --- | --- |
| The slot: one type, `reasonbraid_core::Extensions`, 16 keys of at most 64 bytes in the `<namespace>.<name>` shape, 4,096 bytes in all, refused `400 invalid_extensions` | `PHASE-8.6.4.2` | `REASONBRAID-REPAIR-0642` |
| The registry, and `EXTENSION-REGISTRY` refusing an unregistered `rb` key in product code (no key registered yet) | `PHASE-8.6.3.5` | `REASONBRAID-REPAIR-0640` |
| `reasonbraid/0.5`: the envelope's slot; `0.4` served unchanged, the slot refused in it; the range in `protocol_incompatible`; `0.4`'s envelope schema frozen | `PHASE-8.6.4.3` | `REASONBRAID-REPAIR-0643` |
| Channel 6: the slot on the twelve versioned messages; `serves: {"min": 5, "max": 6}` in the version-6 handshake; version 5 answered in its own shape; the range in `protocol_incompatible`; version 5's fourteen schemas frozen in `schema/node-channel/5/` | `PHASE-8.6.4.4` | `REASONBRAID-REPAIR-0644` |
| Enrolment versioned: no version is 5 with its `key_secret`; version 6 carries `channel_version` and no secret, and stores none | `PHASE-8.6.4.5.1` | `REASONBRAID-REPAIR-0646` |
| The node and `rb-node` at 6; `--node-secret` accepted with a warning for the window | `PHASE-8.6.4.5.2` | `REASONBRAID-REPAIR-0647` |
| The work payloads published, `work-item` and `work-report`, the same in 5 and 6. The report is strict, which narrows what version 6 accepts without a new version: an exception to this ADR, taken because no implementation outside this repository existed, and because the four fields the Rust node sent and nothing read are accepted and ignored until the next version (`docs/decisions/2026-10-02_the-independent-node-census.md`) | `PHASE-8.6.5.2` | `REASONBRAID-REPAIR-0648` |

The previous versions are proven, not assumed: raw `reasonbraid/0.4` envelopes
(`the_command_protocol_serves_one_version_back`), a hand-built version-5 node
through every channel exchange (`the_channel_serves_one_version_back`) and a
hand-built version-5 enrolment (`the_enrolment_serves_one_version_back`), each
answer checked against the frozen schema; and a test holds every version-6
schema to its frozen version-5 copy plus exactly the changes above. Choices the
build made within this ADR: the range is a field named `serves`, the command
catalogue's name for it; the slot is outside the certificate proof's signed
bytes, since an extension decides nothing; an enrolment field outside its
version's vocabulary (`key_secret` in 6, none in 5, an explicit
`"channel_version": 5`) is refused `422 invalid_command`, as an unknown field
is, while a slot sent in a previous version is `400 invalid_extensions`. The book's
*Versions and compatibility* section is on the node-channel page, and the
command protocol's is the published protocol page's *The two protocols*.

## Rollback / revisit

Revisit if an extension key is found carrying a decision (the rule in §3 was
bypassed), or if an operator cannot upgrade its nodes within one version bump.
Rolling this back means returning to exact match, which a server at version N can
do by refusing N−1 again; nothing stored depends on the window.

## Channel7 follow-through (2026-10-26)

R0772 activates7/6 after R0771's separate core types. Channel7 adds work_failed
and removes the four ignored legacy work-report fields as the6 publication
promised. Freeze6's sixteen schemas and preserve its extension/range/enrolment
vocabulary and legacy reads; version5 now receives protocol_incompatible,
including unversioned legacy enrolment. Both supported enrolments reject a dev
secret and replacements remove a lost machine's stored secret. Upgrade the
server first. R0774 moves the Rust node to7 with atomic known-failure emission
and removes the retired secret CLI flag; old journals still need recovery. The
independent Python node uses7's unchanged success fields. Older server binaries
lack failure settlement/logical retry protection; protocol readability is not
operational rollback qualification. Runtime/window/provider and release checks
remain in the later batch, with no promotion of G8's historical6 evidence. Method
and limits: docs/decisions/2026-10-26_server-7-known-failure-settlement.md.

## Prepared counted usage follow-through (2026-10-26)

R0784 adds separate prepared channel8 work-report types with optional measured
usage.calls. A host turn can contain multiple inner provider calls, so folding
that known count through the old one-call path would lose accounting data.
The field affects accounting and belongs in the core, with a new version; no
extension key carries it. Missing/invalid counts retain unknown semantics and
parent holds. No implicit legacy conversion discards calls, and SDK1 stays
unchanged. Current server7/6/node7 and publications remain active in this slice.
Server8/7 parsing/settlement, frozen7 publication, local counted reporting and
actual issuer integration follow before any producer opt-in. Remaining6 nodes
must advance during the existing7 window before server8 activation, then the
server precedes8 nodes. No old G8 evidence qualifies that future rollout.
Decision, focused evidence and limits:
docs/decisions/2026-10-26_prepared-counted-channel-8-usage.md.

## Channel8 follow-through (2026-10-26)

R0786 implements8/7 after R0784's counted types and R0785's decoder/settlement
wiring. Sixteen exact7 publications remain frozen;8 adds only optional measured
usage.calls to the strict work report. The fourteen envelopes and work item
remain byte-identical. Version6 is outside the window, with its publications
retained as history. Enrollment still refuses unversioned5 before effects.
Advance any remaining6 nodes within an existing7 server window before the8
server transition, then upgrade the server before8 nodes. Current Rust/Python7
nodes remain supported; SDK1 is unchanged. The focused core publication check
passes after restoring direct Schema serialization to retain unchanged bytes.
Full server type/runtime/window/HTTP/PG and old-journal/rollback qualification
remain in the later batch; no historical G8 promotion or provider opt-in follows.
The full schema writer now derives its write root at runtime, replacing its
compile-time checkout destination; actual full-writer relocation proof remains
separately pending. Method, first failed publication and exact limits:
docs/decisions/2026-10-26_server-8-window-and-publication.md.

## Source-only storage follow-through (2026-11-18)

The director's generated-artifact rule supersedes §5's instruction to commit
updated generated goldens. Version authored contract sources, generators and
conformance inputs; export schemas into ignored repository-local storage. The
current core envelopes migrate first, with authored vocabulary/requiredness and
strictness checks plus existing round-trip/refusal controls. The exporter keeps
its paths and command name and locates the repository at runtime.

Current core/server contracts and historical envelope0.4/channel5/6/7 contracts
now regenerate from authored source recipes. Their exports reproduce the old
publication bytes under the current toolchain, without old-server runtime replay.
`make schemas` exports the complete set; CI's schema artifact is configured with
actual Linux/upload qualification pending. This changes storage, with no
vocabulary/version/window change. The two response strictness exceptions remain
separately owned and no new runtime compatibility qualification is implied.
Decision and migration ownership:
`docs/decisions/2026-11-18_source-only-contract-generation.md`.


## Current response-core enforcement (2026-11-19)

POL0103 closes the response enforcement exceptions found during source-only
migration. Current8 enrollment and rotation publications now forbid unknown
core fields, and Rust enrollment validates the original response text with its
mirrored strict type before returning the existing JSON value. Raw validation
also refuses duplicate core fields that generic JSON parsing would collapse.
Valid values retain optional-field absence and timestamp representation.

This enforces §2's already-required core. It changes no field, requiredness,
meaning, serialized server answer or extension slot, so it introduces no new
vocabulary/version or window transition. Channel8/7 remains served. The exact
14-envelope comparison allows only the two current root additionalProperties
corrections; all other fields/descriptions and the work item remain equal to
frozen7. The older5/6/7 publication sources and exports retain their original
bytes, including those historical permissive response flags. Their retention
is history, not an instruction to accept unknown current core fields.

Four actual current-node HTTP controls and the focused schema comparison/export
pass. Full live server/window qualification remains in GENERATED-ARTIFACTS.6;
no historical guest action or old-server qualification is renewed here.
