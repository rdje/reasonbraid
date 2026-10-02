# Phase 8's gate: G8, Compatibility, judged line by line (`PHASE-8.6.8.4`)

- **Type:** decision
- **Status:** accepted; the director's signature pending
- **Owner:** `PHASE-8.6.8.4`
- **Work unit:** `REASONBRAID-DOC-0253`
- **Date:** 2026-10-02

## Context

G8 is `ROADMAP.md` §19.6's compatibility gate: *"upgrade/rollback, old-node
window, adapter conformance"*, blocking *"stable public protocol"*. It is Phase
8's exit (§20.10), whose two build items are *"protocol extension process and
independent implementation exercise"* and whose exit sentence is *"External
implementations interoperate without sharing ReasonBraid's database or trusting
its internal types."* On 2026-10-01 the census found G8's evidence mostly unbuilt
(`docs/decisions/2026-10-01_the-g8-census.md`); `PHASE-8.6.2`–`.6.7` built it.
This record judges each line against what was built, with the guard of record and
the subtraction record beside it.

## Each line, judged

| Line | Verdict | Evidence | Limit |
| --- | --- | --- | --- |
| Upgrade | **Met** | `crates/reasonbraid-server/tests/migration_upgrade.rs` moves existing databases forward: 11 of 11 in the guard of record | — |
| Rollback | **Met on the local guard; the remote run is consumed at the next push** | `PHASE-8.6.6.1`–`.6.6.5`: the previous binary starts on a database a newer one EXPANDED, server and node, under one rule (`reasonbraid_core::schema_window`); a contraction is named and refused plainly; the restore path rehearsed on the real release pair; `MIGRATION-EXPAND` keeps migrations additive; `scripts/rehearse_release.py` as the CI job `rollback-rehearsal` | binary rollback reaches back only to a release built with the window, and never across a contraction, which is a restore (`docs/decisions/2026-10-02_a-release-rolls-back-across-expansions.md`); the CI job has not run remotely |
| Old-node window | **Met** | ADR-036: one version back. Channel 6 serves version 5 in its own shape and `reasonbraid/0.5` serves 0.4, each proven by a hand-built client of the older version against its frozen schemas (`PHASE-8.6.4.3`–`.6.4.5`) | one version, by decision; the window slides at channel 7 |
| Adapter conformance | **Met for the published adapter contract** | `PHASE-8.6.7`: the kit's verdict made true (a failed run refused, every call and stream bounded, one record per adapter naming its seven checks, the book's record held to the produced one), §19.4's ten items mapped and held by a test | in-process Rust adapters only (`PHASE-8.6.7.5`); seven §19.4 items unchecked (`PHASE-8.6.7.6`) |
| *Stable public protocol* (what G8 blocks) | **Met** | ADR-036: a strict core with an extension slot, a registry, `EXTENSION-REGISTRY`; the node channel's messages, the command protocol's bodies, the events page and the work item and report published as JSON Schemas held to the types (`PHASE-8.6.3`, `.6.5.2`); the protocol page | OpenAPI and AsyncAPI are not built; the schemas and the page stand in for the two protocols (`PHASE-8.6.9`) |
| §20.10: protocol extension process | **Met** | ADR-036 §3 and its registry table on the protocol page (`PHASE-8.6.3.5`) | no `rb.` key is registered yet |
| §20.10: independent implementation exercise | **Met** | a node in Python, standard library and `openssl`, written from the published page alone, enrols, proves its certificate, takes work, reports, rotates, holds its lease and recovers, live: 6 of 6 in the guard of record (`PHASE-8.6.5`, suite `independent_node`, gate `INDEPENDENT-NODE`) | one outside node, by the same author, calling no provider |
| §20.10 exit sentence | **Met for the node channel and the command protocol** | the outside node shares no database and no Rust type | A2A is serialization-only (`SIGNOFF-REPAIR.6.3.2`); MCP is stdio and the minimal profile (`PHASE-8.3.6`) |

## The guard of record

`scripts/run_checkpoint.py` passed all eight of `docs/ci.md`'s commands on a clean tree at `7b21f961`: 1,364 workspace tests through the pinned browser runtime, 109 Python controls, 52 live suites with 615 tests and the two-host demonstration, the doctrine gate, the supply-chain check and the secret scan (`docs/evidence/2026-10-02_phase8-evidence-manifest.md`). Two earlier
runs stopped, each on a control that failed while the code it controlled was
correct, and each was repaired before the run that counts:
`SIGNOFF-REPAIR.11.83` (a browser control waiting on a zombie it never reaped) and
`SIGNOFF-REPAIR.11.84` (task-acceptance controls broken since `REPAIR-0605`).

## Verdict

**G8 is Met on the local guard of record, every line within its stated limit.**
Each limit is owned by a leaf with the event that reopens it and stated in the
qualification review; the subtraction record lists all of Phase 8's.

Two things this record does not discharge, and says so:

- **The remote run.** The authoritative pre-push gate, and the
  `rollback-rehearsal` job's first run, happen at the next push, which the
  push cadence has not reached. Their results are consumed then and recorded
  here; a failure there reopens the line it concerns.
- **A signature.** The director signs gate records; no gate record is signed
  yet, and signing them, with §19.7's machine-produced manifest, is
  `PHASE-9.6.1`'s.

Phase 8 closes with this record. Its deferred leaves stay deferred, each named
on the qualification review: `PHASE-8.1.5`, `.3.6`, `.5.3.3`, `.5.5`, `.6.7.5`,
`.6.7.6` and `.6.9`.

## answers:

- **Is G8 met?** Yes, on the local guard of record, every line within its stated limit; the remote run and the director's signature are pending.
- **What is not true while it is?** Every limit in the table, each owned with its
  trigger and stated in the qualification review; the subtraction record
  (`docs/decisions/2026-10-02_phase8-subtraction-record.md`) lists all of Phase
  8's.
- **What happens at the next push?** The remote run, the authoritative pre-push
  gate (`docs/decisions/2026-09-12_checkpoint-gate-authority.md`), and the
  `rollback-rehearsal` job's first run are consumed, and this record gains the
  result.
