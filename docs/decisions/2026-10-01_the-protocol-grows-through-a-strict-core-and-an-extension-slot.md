# The protocol grows through a strict core and an extension slot, and a server serves one version back (`PHASE-8.6.2`)

- **Type:** decision
- **Status:** accepted
- **Owner / source:** the director's decision, 2026-10-01, answering `PHASE-8.6.2`'s question; leaf `PHASE-8.6.2`
- **Work unit:** `REASONBRAID-DOC-0225`
- **Date:** 2026-10-01

## Context

G8 requires an old-node window and a protocol extension process
(`docs/decisions/2026-10-01_the-g8-census.md`). Both depend on one choice the
repository answered two ways: `ROADMAP.md` §9.5 says *"Readers ignore known-safe
additive fields and preserve opaque extensions where required"*, and
`docs/decisions/2026-09-06_envelope-representation.md` made the wire strict, so
that a forged authoritative field or a misspelled one is refused rather than
ignored (184 `deny_unknown_fields` attributes in 35 source files today). The
accountable owner for architecture decisions is the director
(`docs/decisions/2026-09-06_accountable-owners.md`), so the question went to them,
with three options for the rule and three for the window.

## Decision

The director chose, 2026-10-01:

1. **A strict core and an extension slot.** The core fields of every message stay
   strict: a field the reader does not know is refused. Each message gains an
   `extensions` area that readers keep and may ignore. A new optional feature
   starts there and moves into the core only with a version bump. This keeps the
   protection the 2026-09-06 decision exists for, satisfies §9.5's *"known-safe
   additive fields"* and *"opaque extensions"*, and is the extension process G8
   asks for.
2. **One version back.** A server at protocol version N also serves peers at
   N−1, so an operator can upgrade the server first and its nodes afterwards.

Rejected: *strict everything, bump always* (every addition costs a bump and dual
handling, with no slot for a third party's optional data) and *tolerant readers
as the roadmap words it* (a misspelled or forged field would be silently
ignored, reversing the 2026-09-06 decision in 184 places). For the window,
rejected: *two versions back* (twice the compatibility code for slack nobody has
asked for) and *exact match until Phase 9* (G8 would pass only on a stated
limit).

ADR-036 (`docs/adr/036-protocol-compatibility-and-extension.md`) turns the two
choices into rules.

## answers:

- **Does a reader still refuse an unknown field?** Yes, in the core. Only keys
  inside `extensions` may be ignored, and only because they are optional by
  construction.
- **Can the extension slot carry authority?** No (ADR-036): the server decides
  nothing on an extension key; a key that should decide something moves into the
  core with a version bump.
- **What does "one version back" cost?** The server keeps the previous version's
  message shapes for one bump, and answers each request in the version it came in.
