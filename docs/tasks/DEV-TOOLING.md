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
  Children: DEV-TOOLING.1, DEV-TOOLING.2, DEV-TOOLING.3, DEV-TOOLING.4.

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
  Status: `active`
  Children: DEV-TOOLING.2.1, DEV-TOOLING.2.2, DEV-TOOLING.2.3.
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

- ID: `DEV-TOOLING.2.1`
  Status: `active`
  Children: DEV-TOOLING.2.1.1, DEV-TOOLING.2.1.2.
  Goal: baseline actual library inventory/rustdoc diagnostics, repair reference
    link and introduction defects and add meaningful executable examples.
  Startup: clean main80f99e4c/269 ahead, all26 hooks0, brief0/untracked/native
    handoff0. Scope: public library targets/default Cargo feature selection,
    current crate-root exports/contracts and Annex A; source/schema semantics
    remain unchanged. Baseline completes before editing its recorded inputs. Custody:
    target/dev_tooling/rustdoc_baseline/. Published generation is .2.2/.2.3.
  Acceptance: actual initial/final diagnostics, complete library target list,
    focused strict lint/doctests/fmt and proof that edits alter documentation
    only; live/book/canonical/task sync and per-leaf commit.
  Baseline qualification: native68065/public cargo83641 consume0 after4176.742s;
    all9 entry pages/21 warnings/core8-CLI1-server12 verified, source308 and
    schema47/frozen15 exact, raw11688B/a8c28992; copied parser faults4 refuse.
    Native handoff0. Earlier in-flight observation retained below:
  Initial runtime: baseline68065/public cargo83641 running with full initial.log;
    inventory metadata0 joins all9 library targets to an independent src/lib.rs
    census. All308 recorded tracked Rust/manifest/lock/toolchain/alias/local-
    environment inputs frozen before execution; not a transitive input census.
    Cargo defaults, no extra feature flags or inherited doc-warning flags.
    Previously absent target/api-reference-build is created/marked as owned
    generated cache; intermediates are preserved, no cargo clean. Do not edit
    source before baseline68065 and its identity check are fully consumed.
    Producer/raw/results in target/dev_tooling/rustdoc_baseline/.
  Measured defects before edits: core rustdoc reports8 warnings: private id/
    envelope/state/error modules, disabled fixture::Fixture, nonexistent
    AuthorizationRecord and unqualified FailedKnown/OutcomeUnknown links.
    CLI reports1 unresolved run_* wildcard. All are owned P2 reference fixes
    in this leaf. Current core/node/server introductions also remain owned.
    The three inline links require explicit doc-only substitutions beyond the
    root-prefix proof; preserve the remaining bytes and published/frozen schema
    identities. policy_digest's record is AuthorizationDecisionRecord; the two
    variants belong to ProviderAttemptState. Schema census finds no such enum
    or description in either published core/server schema tree (rg rc=1).
    Read canonical core-subject-json and offered-work allowance records: doc
    comments can affect schema descriptions, and frozen versions are immutable.
    Run actual core/server schema checks; regenerate only if an actual current
    description changes, with structural/frozen identity proof. No lint allow.
  Prepared custody: root_body_inputs.json pins9 original root bodies; the
    initial prefix-only proof is retained separately. Final
    verify_doc_only_final.py permits leading introductions plus exactly3
    declared inline doc-link substitutions, otherwise requires original bytes.
    Its copied per-site positive/code-fault/undeclared-doc-fault controls pass0
    before source edits; schemas47/frozen15 exact. These are source-classifier
    controls, not native Rust tests. Native argv also establishes compiler
    intermediates under target/debug/deps and rustdoc output under
    target/api-reference-build/doc; preserve the shared build cache. Six
    generated entry pages are observed, not a completed baseline exit.
  Flag-control ownership: an exclusively created ignored fixture under that
    custody runs the pinned public rustdoc directly with --deny warnings.
    Broken-link negative and valid-link positive must consume actual exits
    and full diagnostics, then remove only their owned scratch. These are
    compiler-policy controls, not extra project doctests or baseline edits.
    Consumed0: actual broken-link rustdoc1/valid-link0; positive HTML present,
    both complete logs retained, exclusive scratch removed, all308 original
    input hashes still exact. link_controls.json records source identities and
    actual argv/exits. This does not claim Cargo flag propagation by itself.
  Verification: pending.
  Commit: pending.

- ID: `DEV-TOOLING.2.1.1`
  Status: `done`
  Work unit: REASONBRAID-DOC-0295.
  Goal: qualify/archive the current original library reference before source
    edits; complete metadata/compiler/source controls and schema custody.
  Verification: native68065/public cargo0 after4176.742s, all9 generated entry
    pages and full11688B rawa8c28992 pinned. Source308/schema47/frozen15 exact.
    Complete21 warnings/core8-CLI1-server12 and source locations recorded;
    four copied parser faults refuse. Direct compiler broken1/valid0/scratch
    removed; copied source classifiers reject code/undeclared doc mutations.
    These are controls, not project doctests or a strict-warning pass.
    Native handoff0; baseline fully consumed before this commit.
  Evolution: the completed preparation checkpoint was about to commit while
    baseline verification ran; the baseline finished0 first. Final docs/subject
    now describe the completed original, with no obsolete pending-job claim.
  Required containment: runway1 at95152/96000/headroom848 versus p902116.
    Public rotation5463 consumes0: eightieth34 retired/46 kept, frozen74268B/
    headroom21732. Independent proof0 reconstructs all95152 working bytes
    using retained prefix and22390B suffix/old notice once in Git80f99e4c
    93276B/blob6fa4f69c. Show/cat-file agree; three copied byte/truncation faults
    refuse. Frozen rotation and subsequent owned entry edits verified
    separately; DEV/LIVE old history and all14 permanent values exact.
  Documentation: direct local-environment mdbook0, renderer694/zero missing
    anchors, pages/spelling42/links/docpaths/README/diff0; final runway and hooks
    precede commit. No Rust source changes; prior xtask strict/test evidence
    remains scoped to DEV-TOOLING.1. Book/live/canonical/task/pointer aligned.
  Next: .2.1.2 repairs all21 warnings and introductions/adds examples before
    strict rustdoc, focused lint/doctests/schema checks. .2.2/.2.3/.3 then .4.
    P2 host-cost owner remains PEER-COLLAB.4.3.2.2.2.3.16; no cause inferred.
  Commit: REASONBRAID-DOC-0295; resolve exact commit in Git.

- ID: `DEV-TOOLING.2.1.2`
  Status: `active`
  Work unit: REASONBRAID-TOOLING-0002.
  Goal: fix the21 owned baseline reference warnings/introduction defects, add executable
    examples and qualify the library documentation without code/schema drift.
  Acceptance: all9 actual library entry pages and initial diagnostics; final
    strict rustdoc, affected-crate all-target strict lint, doctests, meaningful
    schema checks, fmt and explicit byte/schema proofs; sync docs and commit.
  Startup: baseline68065/public cargo0, all9 pages/21 diagnostics and source308/
    schema47/frozen15 fully qualified in baseline_verified.json; no source edit
    before DOC0295 commit/brief0/clean native boundary.
  Defect ownership P2 immediate: server12 comprises private outbox/node_channel
    root links, AuthorizationOutcome→authorize_in_tx, ReadRefused→mcp_write,
    evaluation→workflows/policies, execute→authorized, expire_evidence→lock,
    enqueue→next_cursor_in_tx/enqueue_in_tx, replay→grant_is_live, and a disabled
    secret_store test link. Core8 and CLI1 are listed in the parent. Exact
    sources/lines are retained in baseline_verified.json. Extend explicit doc
    substitutions/byte proof for these sites before editing; expose no private
    API and add no lint allowance.
  Containment correction: the generic live-ledger plan was premature; public
    runway output identifies CHANGELOG, and DOC0295 .2.1.1 owns the required
    rotation now. Keep the14-row permanent status section unchanged; never raise
    thresholds or discard history. Recheck runway before this leaf's new entry.
  Verification: pending.
  Commit: pending.

- ID: `DEV-TOOLING.2.2`
  Status: `pending`
  Goal: fresh rustdoc output and derived library index through cargo xtask api,
    preserving build caches and refusing ambiguous/symlink/volume escapes.
  Acceptance: actual complete reference, meaningful stale-output/failure/
    locality/concurrency controls and strict lint/tests; each run's diagnostics
    remain reviewable. Output ownership is explicit before generated deletion.
  Verification: pending.
  Commit: pending.

- ID: `DEV-TOOLING.2.3`
  Status: `pending`
  Goal: combined book/reference command, honest standalone-book landing page,
    rendered reference navigation and stable reviewable artifact layout.
  Acceptance: make book remains a fast standalone narrative build with usable
    instructions; complete docs build links all selected libraries, with actual
    rendered-target checks and focused tests. No public deployment.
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

- ID: `DEV-TOOLING.4`
  Status: `pending`
  Priority: P2, small navigation repair after .3 before returning to engine work.
  Goal: repair the discovered stale PROGRAM execution routing without creating
    another copied frontier. Own PROGRAM's index-only text and task-index row.
  Reproduction: docs/TASK_TREE.md routes PROGRAM to SIGNOFF-REPAIR as “current
    executable”; docs/tasks/PROGRAM.md's frontier names
    SIGNOFF-REPAIR.7.3.3.2.2 and waits for a director PNT resume, while the actual
    authorized active pointer at discovery was DEV-TOOLING.2.1 and full PNT ran.
  Impact: following this secondary navigation can reopen old work or infer a
    pause; MEMORY.md remains the canonical working resume pointer.
  Acceptance: inspect the relevant PROGRAM record/history, route execution to
    the canonical pointer, preserve historical gate evidence and index-only
    role, relevant doc/doctrine checks and per-leaf commit. No product scope.
  Verification: pending.
  Commit: pending.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `DEV-TOOLING.2.1.2` | `active` | Consume the baseline, then qualify reference documentation |
| 2 | `DEV-TOOLING.2.2` | `pending` | Fresh generated reference after diagnostics qualify |
| 3 | `DEV-TOOLING.2.3` | `pending` | Combined build and rendered navigation |
| 4 | `DEV-TOOLING.3` | `pending` | CI and artifact integration after the reference works |
| 5 | `DEV-TOOLING.4` | `pending` | Small observed PROGRAM navigation defect, then engine work |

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

- 2026-10-23 DOC0295: native68065/public0 after4176.742s; all9 entry pages/21 exact-location warnings (core8/CLI1/server12), source308/schema47/frozen15 exact, raw11688B/a8c28992. Copied parser4/source faults refuse; direct compiler broken1/valid0/scratch removed, not project doctests. No source edits. Native handoff0, eightieth CH rotation34/46 reconstructs95152B losslessly; all14 values unchanged. Book/doc gates and hooks qualify the original baseline; .2.1.2 fixes warnings/examples next.

- 2026-10-23 DEV-TOOLING.1: final strict0/tests2/fmt0, actual alias help0/book0, source10 exact, public failure/signal/root/store controls and fixture cleanup qualify. Book renderer694/0 missing anchors/spelling42/links/README/release census0. Sample0 is a bounded launch observation, not a whole-delay cause. All14 status values unchanged.

## Commit Log

- DEV-TOOLING.2.1.1: REASONBRAID-DOC-0295, qualified original reference baseline and inventory/controls; exact commit through Git.

- DEV-TOOLING.1: REASONBRAID-TOOLING-0001, minimal task tool and first book delegation; exact commit through Git.

## Changelog

- `2026-10-23`: own the authorized adoption after clean R0756 closure.
