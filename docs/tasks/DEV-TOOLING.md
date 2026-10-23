# DEV-TOOLING: Rust API reference and gradual xtask adoption

## Metadata

- Tree ID: `DEV-TOOLING`
- Status: `active`
- Roadmap lane: contributor tooling and API documentation, ROADMAP §19/§24
- Created: `2026-10-23`
- Owner: repo-local workflow; explicit director authorization

## Goal

Generate the Rust library API reference with rustdoc and introduce a small
repository-owned `cargo xtask` entry point. Migrate workflows one at a time,
preserving their existing commands, environment, diagnostics and exit status.

## Non-Goals

- No product protocol, schema, authority, release-binary or feature change.
- Rustdoc does not replace mdBook, JSON Schema or HTTP/MCP/channel contracts.
- No wholesale script rewrite, global Cargo configuration or speedup claim.
- No public deployment or change to the frozen roadmap's qualification gates.

## Acceptance Criteria

- A locked development-tool binary and Cargo alias run through the existing
  repository-local environment before compilation.
- The first migrated workflow preserves its public Make command and behavior.
- Rustdoc builds the selected Rust library reference with qualified warnings,
  clear feature/scope limits, fresh output and mdBook navigation.
- Focused checks, strict lint, relevant examples and output checks pass.
- CI owns documentation verification; each completed leaf is committed.
- Resume PEER-COLLAB.4.3.2.2.2.3.20.6.4.4 and then
  PEER-COLLAB.4.3.2.2.2.3.20.6.4.5 after this foundation.

## Task Tree

- ID: `DEV-TOOLING`
  Status: `active`
  Goal: rustdoc reference and incremental, evidence-backed workflow adoption.
  Children: DEV-TOOLING.1, DEV-TOOLING.2, DEV-TOOLING.3.

- ID: `DEV-TOOLING.1`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0001.
  Goal: minimal dependency-free Rust xtask binary, Cargo alias and first book
    delegation; preserve make book and on-volume bootstrap before Cargo.
  Startup: clean main1abad7ea/268 ahead, brief0/untracked, all26 hooks0 and
    native handoff0. R0756 parent complete before pivot. Read full README,
    CLAUDE/COMMIT, task guide/template, Cargo workspace/manifests, Makefile,
    project_env public contract, release-binary ledger/census, book Annex A,
    ROADMAP §19.1/§19.2 and frozen-plan recommendation. No submodule inspection.
  Diagnosis: repository has no Cargo alias or xtask package; make book invokes
    project_env then mdbook build docs/book. Existing locality is required
    before building the task binary, so setup only inside Rust is too late.
  Acceptance: help/usage, actual book build and failing-child status/streams,
    nested-directory/runtime-root behavior; strict all-target clippy, crate
    tests, workspace formatting, release disposition and synchronized docs.
  Verification: strict clippy69693 rc=0 on final source, crate tests39551 rc=0
    (2 passed/zero fail-ignore-filter), fmt0; actual make book/help0; book renderer
    694/zero missing anchors, spelling42/links/README policy/release census0.
    Ten source/build/environment pins exact; fixture removed.
  Commit gate repair: first commit14856 consumes1 because SURFACE-JUDGEMENT
    correctly requires an adjudication for new binary xtask. This leaf owns
    the missing .doctrine/book_surface_verdicts.tsv row. Re-read the complete
    tool dispatcher/help and Annex A's invocation/bootstrap/failure contract;
    verdict covered, witnessed by its exact cargo xtask help command. Record
    that judgement and re-run the public census before retry; Rust inputs stay
    unchanged. Preserve first failed hook output as commit_initial_refused.log.
  - [x] **ROOT CAUSE (WHY + WHERE)** — git ls-tree HEAD .cargo/config.toml
    crates/reasonbraid-xtask rc=0 prints no paths at baseline1abad7ea; Make
    previously ran project_env mdbook directly. The missing tool is measured.
  - [x] **ADDRESSED (verified)** — cargo xtask help rc=0 prints ReasonBraid
    development tasks; make book rc=0 writes HTML. Tests39551 rc=0 pass2 and
    check child37/143, both streams, nested runtime root and local stores.
  - [x] **NO REGRESSION** — cargo clippy --locked --offline -p reasonbraid-xtask
    --all-targets -- -D warnings rc=0 (69693); cargo test --locked --offline
    -p reasonbraid-xtask rc=0 pass2/zero fail-ignore-filter, fmt rc=0. Release
    census/book renderer694/0 missing anchors/spelling42/links rc=0. Ten direct
    source/build/environment hashes exact and temporary fixture removed.
  - [x] **LOCKSTEP** — CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md, MEMORY.md,
    README.md, docs/TASK_TREE.md, book Annex A and canonical/INDEX synchronized.
    All14 qualification values unchanged. Rustdoc/CI remain owned .2/.3.
  Runtime: final all-target strict clippy69693 and tests39551 consumed0
    with complete output in target/dev_tooling/xtask/tests.log. Initial check0,
    final formatting0, book pages/spelling/links0 and release disposition0.
    Ten direct source/build/environment inputs frozen in inputs.json. No source
    changes after final Clippy; actual book/alias checks follow consumed tests.
  ROUTING EVIDENCE — PEER-COLLAB.4.3.2.2.2.3.16 keeps the P2 host/build-cost
    repair owner, after the P1 engine work unless this becomes a hard blocker.
    Native PID13451 is the newly built zero-test harness, not a product test
    body; two native ps observations show unchanged0:00.00 CPU. A bounded
    one-second/10ms native sample consumes0 in1.15s, sampler62956 reaped and
    target identity unchanged. Its86 observed main-thread samples are at
    _dyld_start+0; binary image descriptions are unavailable. This narrows one
    observed launch instant, not the cause of the whole delay or an OS/security
    actor. Retain sample.txt/log/result.json under target/dev_tooling/xtask/.
    The focused test command was pending at that observation; it subsequently
    consumes0 with2 passes. No outcome was promoted before consumption.
  Commit: REASONBRAID-TOOLING-0001; resolve exact commit in Git.

- ID: `DEV-TOOLING.2`
  Status: `pending`
  Goal: baseline actual workspace-library rustdoc output, fix observed link/
    example defects, generate fresh public library reference through xtask,
    document feature scope and link reference navigation from mdBook.
  Owned documentation defects: current core root says “At this point (WP1)”
    only minimal lifecycles exist; server root calls the API later work and
    node root calls the implemented supervisor later work. These historical
    introductions must describe the current library reference accurately.
    Reproduction: rg of crate-root //! text versus current public exports and
    the already qualified book; impact is misleading reference entry pages.
    Priority P2, fix in this API-reference leaf before publication.
  Acceptance: exact library inventory, actual rustdoc build and diagnostics,
    meaningful doctests, no stale removed pages, on-volume outputs; strict
    focused lint/tests for any changed Rust and book/output verification.
  Verification: pending.
  Commit: pending.

- ID: `DEV-TOOLING.3`
  Status: `pending`
  Goal: integrate reference build with the existing documentation CI job and
    retain a reviewable documentation artifact; close the adoption foundation.
  Acceptance: existing CI environment and book stay supported; generated
    reference and book navigation match the artifact layout, relevant controls
    pass, remaining gradual migrations have concrete owners and triggers.
  Verification: pending.
  Commit: pending.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `DEV-TOOLING.2` | `pending` | Rustdoc baseline and reference build follow the committed tool |
| 2 | `DEV-TOOLING.3` | `pending` | CI and artifact integration after the reference works |

## Decisions

- `2026-10-23`: explicit “go for both rustdoc and gradual adoption of xtask”
  supersedes the earlier DBIQNP discussion, recorded in PEER-COLLAB's R0756 leaf.
- `2026-10-23`: use the existing crates/* workspace layout, register `xtask`
  as a development tool, keep pre-Cargo project_env and retain Make compatibility.
- `2026-10-23`: primary references checked: Cargo configuration/cargo-doc
  manuals and matklad/cargo-xtask. This is a project binary plus Cargo alias.

## Open Questions

- Baseline rustdoc diagnostics and exact library/feature scope are measured
  in DEV-TOOLING.2; they do not block the small xtask entry point.

## Blockers

- None.

## Verification Log

- 2026-10-23 DEV-TOOLING.1: final strict0/tests2/fmt0, actual alias help0/book0, source10 exact, public failure/signal/root/store controls and fixture cleanup qualify. Book renderer694/0 missing anchors/spelling42/links/README/release census0. Sample0 is a bounded launch observation, not a whole-delay cause. All14 status values unchanged.

## Commit Log

- DEV-TOOLING.1: REASONBRAID-TOOLING-0001, minimal task tool and first book delegation; exact commit through Git.

## Changelog

- `2026-10-23`: own the authorized adoption after clean R0756 closure.
