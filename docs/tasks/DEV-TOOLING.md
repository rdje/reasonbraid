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
  Status: `done`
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
  Verification: original baseline DOC0295 and final warning/example qualification
    TOOLING0002 complete; all9 libraries, strict lint/rustdoc, core/server schema
    checks and doctests qualify on documentation-only changes.
  Commit: through children DOC0295 and TOOLING0002; exact commits in Git.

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
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0002.
  Goal: fix the21 owned baseline reference warnings/introduction defects, add executable
    examples and qualify the library documentation without code/schema drift.
  Acceptance: all9 actual library entry pages and initial diagnostics; final
    strict rustdoc, affected-crate all-target strict lint, doctests, meaningful
    schema checks, fmt and explicit byte/schema proofs; sync docs and commit.
  Startup: baseline68065/public cargo0, all9 pages/21 diagnostics and source308/
    schema47/frozen15 fully qualified in baseline_verified.json; no source edit
    before DOC0295 commit/brief0/clean native boundary.
    DOC0295 committed aeefae20 at clean270 ahead, all26 hooks0, brief0/untracked
    and native postcommit handoff0. TOOLING0002 starts only after that boundary.
    Before editing: read all warning contexts, root exports, typed IDs and fake
    stream/fixture contracts, current schema producers/canonical records and
    Annex A. Own exactly leading introductions plus explicit doc substitutions;
    retain raw baseline and producer/proof versions, no algorithm change.
  Pre-edit proof extension: repair custody target/dev_tooling/rustdoc_repair/
    retains all baseline inputs;12 exact substitutions (core3/server9 contexts)
    declared before source edits. First classifier consumes1 because its own
    synthetic mutation changes /// item docs but leaves //! module docs at
    sites6/12 unchanged. Diagnostic census confirms both unchanged mutations;
    the initial helper/receipt are retained. Fix the mutation for both forms,
    require it changes the copy, then re-run all copied controls before edits.
    No production source is changed by this failure or its repair.
    Corrected classifier consumes0:12 copied positives,12 code faults and12
    undeclared-doc faults qualify both comment forms; no source changed yet.
  Candidate applied:14 documentation-only Rust files, five refreshed crate
    introductions and12 exact inline substitutions; three new doctest examples
    cover typed-ID roundtrip, compile-time brand refusal and scripted streaming
    completion. Byte verifier0 preserves all remaining source bytes and all47
    schema-tree JSON files/frozen15. Final formatter22415 consumes0.
  Runtime QA: serial driver38687/public rustdoc66826 starts on frozen source308,
    schema47 and4 instrument inputs (final_inputs.json). Strict rustdoc9 first,
    then strict all-target/all-feature Clippy for the five changed crates, core
    and server library/schema controls, and doctests for all9 libraries.
    Complete stage logs/results/history/running state are under repair custody.
    Consume actual exits before signoff; do not edit frozen code or producers.
    Strict rustdoc consumes0 after1523.489s, flags -D warnings; independent
    qualifier0 finds zero warnings/errors and all9 titled entry pages, with raw/
    page hashes retained in rustdoc_verified.json. All21 baseline warnings are
    removed without visibility/algorithm changes. Driver proceeds to strict
    Clippy child30114 subsequently consumes0 after2300.906s: all-target/
    all-feature strict lint for core/adapter/CLI/node/server, -D warnings.
    Core library29526 consumes0 after363.680s:85 passed/one intentionally
    ignored envelope::tests::write_schema_goldens/zero failed-filtered. The
    actual schema_goldens_are_in_sync_with_types check passes. Source at
    envelope.rs confirms the ignored helper deliberately writes goldens only
    when explicitly requested; no regeneration is needed or performed here.
    Independent reader0 joins all86 unique names to running/summary counts,
    binds full6722B raw/e84db3e6 and actual0 receipt, checks all359 frozen inputs,
    and refuses five copied name/outcome/summary/exit faults. These are parser
    controls, not extra native test outcomes. Server library32255 now runs;
    doctests for all9 libraries follow.
    Read the ignored writer's manifest-derived schema path before classifying it:
    SIGNOFF-REPAIR.11.2.1.2.1 and .11.31 distinguish tracked SOURCE beside a
    crate (explicitly including these schema goldens) from generated SCRATCH
    under target. Do not turn that documented source case into an inferred
    generated-storage defect or enable the ignored writer during this gate.
  Server invocation failure/recovery owner: QA38687 consumes actual101 at
    server_library after2156.616s (build32m52s, harness5.06s). Full output has
    274 passed/19 failed/four ignored/zero filtered; all19 fail at ephemeral
    loopback listener binds with PermissionDenied/Operation not permitted.
    The initial serial driver was launched in the restricted sandbox despite
    this repository's known native socket requirement. This is an invocation
    mistake, not evidence of a source regression. Preserve the original driver,
    raw failed log/actual101 receipt and all completed stage evidence. No
    doctest stage ran. First compare the same bounded loopback bind control in
    restricted/native contexts, then rerun only server library and remaining
    doctests through a new native driver on the same359 frozen inputs. Keep
    original failures visible; no source edits or ignored-test changes.
    Identical bind-control source a394c07d consumes restricted1/errno1 and
    native0/listening, both listener_closed=true. Native recovery owns a new,
    exclusively created native_retry directory, pins its own producer, and
    checks all359 original frozen inputs before/after each stage. It reruns
    server library first and executes all9-library doctests only on success.
    Initial driver tool101 is retained separately; original logs stay intact.
    Failure reader0 binds all297 names,274/19/4 outcomes, all19 permission-
    denied listener diagnostics, actual101 and full32580B raw/101c1c84;
    all359 input pins still match. Four copied name/section/error/exit faults
    refuse. Two initial reader attempts consume1: unbounded DOTALL header
    capture merges sections; bounded reader omits the observed credential-
    origin bind wording. Read full diagnostics, retain the initial helper,
    and qualify the corrected final reader0 without editing production inputs.
    Native retry97582/server55754 reuses the built binary (build2.63s) and
    subsequently consumes0 after156.016s:293 passed/four declared ignores/
    zero failures-filters. All297 names preserved and exactly the19 denied
    binds change FAILED→ok. Independent reader0 binds full24501B raw/b1723804,
    actual receipt/producer identity/all359 pins and rejects six copied name/
    outcome/summary/exit faults. The three schema writers remain intentionally
    ignored; the fourth Git environment probe is driven by its passing parent.
    Actual read/channel/command schema type/description checks pass, including
    version_6_is_version_5_with_exactly_adr_036s_changes; no golden regenerated.
    Native doctests child85860 now compiles all9 libraries with -D warnings;
    no doctest result or complete recovery exit is claimed yet.
    Source-only predeclared expected_examples.json binds the two core fences
    (lines14/run and25/compile_fail) and adapter fence19/run to frozen source
    hashes before native outcomes. Existing fixture.rs fence32/ignore is
    conditional test-support illustration, not a newly executed test claim.
    Native process snapshot confirms compiler children; no wait cause inferred.
  Reader correction: the first independent inline reader consumes1 because an
    overescaped regular expression cannot compile. A dependent progress edit
    prematurely calls that reader successful; this is a bookkeeping error,
    not a compiler result. Replace it with the retained byte-prefix reader
    verify_rustdoc.py, consume its actual0, and repeat0 after context recovery.
    It independently checks the actual rustdoc0 receipt, full diagnostics,
    all9 titled entry pages and three copied diagnostic/completion faults.
    rustdoc_verified.json binds the1513B raw log/6d0b700d and page hashes.
    No frozen input or required QA process changes during this correction.
  Book sync: Annex A documents reference scope, feature limits and the typed-ID/
    fake-stream examples; regenerate the derived Contents/Index. Direct local
    mdbook consumes0 while lint runs, renderer695/zero missing anchors,
    spelling42 and book links0. Repeated byte verifier0 still binds14 doc-only
    paths,12 substitutions, all remaining source bytes/schema47/frozen15.
    Native process snapshots show lint children completing between observations;
    the still-running stage has no consumed exit yet. No delay cause inferred.
    One bounded native sample of child37271 consumes diagnostic1: the requested
    one-second sample exceeds its20s subprocess timeout, producing no output
    file. Python kills/reaps its own sampler; native follow-up census0 finds no
    matching sampler. Required QA stays untouched. Receipt:
    clippy_sample_timeout.json. This supplies no completed sample or wait cause.
    A later bounded descriptor command returns1/empty for child43288; native
    ps then shows that PID absent, without treating empty lsof as closure proof.
    Third full descendant snapshot identifies a new group of lint drivers under
    the same Cargo parent. The stage is progressing through targets, not done.
  Bounded workflow probe ownership: check whether make book's new Cargo entry
    queues behind application compilation. A separate process group may run
    cargo xtask book for10s, retain complete output, then terminate/reap only
    that diagnostic group if needed. Keep the required QA untouched; this is
    a latency/control observation, not an extra project test or gate result.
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
  Final verification: native recovery97582 consumes0, doctests85860 consume0
    after5056.700s. All9 library groups match Cargo inventory;3 passed/one
    existing fixture ignore/zero failed-filtered. All three predeclared new
    source fences join native ok outcomes, including the compile-fail brand
    control. Full2824B raw/869a6c73 and actual receipts pinned; seven copied
    name/library/outcome/summary/exit/flag faults refuse. Native recovery producer
    identity and all359 frozen inputs exact. The final rustdoc reader retains
    original scope evidence and emits a completed-run scope; all9 page hashes
    and raw1513B/6d0b700d still agree. Repeated byte proof0 preserves14 doc-only
    paths/12 substitutions/remaining source/schema47/frozen15. Native handoff0.
  - [x] **ROOT CAUSE (WHY + WHERE)** — original native rustdoc0 records21
    private/disabled/nonexistent links at exact source locations; five crate
    introductions retain obsolete implementation descriptions. DOC0295 owns
    the original inventory/raw diagnostics before source edits.
  - [x] **ADDRESSED (verified)** — strict nine-library rustdoc -D warnings
    consumes0 with no warnings and all9 entry pages; new doctests3 pass/one
    existing ignored illustration. Public exports/algorithms stay unchanged.
  - [x] **NO REGRESSION** — cargo clippy --locked --offline --all-targets
    --all-features -p reasonbraid-core -p reasonbraid-adapter -p reasonbraid-cli
    -p reasonbraid-node -p reasonbraid-server -- -D warnings consumes0;
    core85/one ignore and native server293/four ignores/zero failures-filters;
    actual schema checks pass, fmt0, source/schema byte proof0, book gates0.
    Restricted server101 and native recovery0 retained separately; no skipped
    loopback assertions or manufactured initial pass. All required jobs consumed.
  - [x] **LOCKSTEP** — book/live/canonical/INDEX/task/frontier/pointer aligned;
    all14 permanent status values/G6G7G8 unchanged. Final doctrine hooks follow.
  Commit repair: first commit37873 consumes1 at SELF-TEST: the live pointer no
    longer parses. The ordinary pointer check was silent because the new prose
    omitted its carried frontier/status format. Read the actual parser contract
    and live-file positive control; restore `frontier leaf: .2.2 (pending)` in
    MEMORY rather than weakening either check. This leaf owns the correction.
    Retain first full hook output as commit_initial_refused.log; restage the
    pointer/tree; normal check0 and self-test17 controls0 qualify before retry.
    No frozen
    Rust/schema/instrument input changes, so prior successful QA remains valid.
  Commit: REASONBRAID-TOOLING-0002; resolve exact commit in Git.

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
  Owned defect P2 mandatory before foundation closure: the new make book route
    invokes Cargo, so it queues behind application builds even when its tool is
    already built. Bounded native probe70934/child95400 records only “Blocking
    waiting for file lock on build directory”, remains pending10s, then only
    its separate diagnostic group is terminated/reaped-15 and proven absent.
    Required QA38687 remains in rustdoc; direct local-environment mdbook build
    succeeds0 during that same gate. This is a latency observation, not a failed
    book build or an additional project test. Custody:
    target/dev_tooling/rustdoc_repair/book_lock_probe.json and
    target/dev_tooling/rustdoc_repair/book_direct_probe.log. Root: the first
    delegation makes book rendering acquire Cargo's build-directory lock.
    Restore direct rendering for standalone
    make book; keep cargo xtask book and the combined Rust docs command.
    Verify the standalone path during an active Cargo build, plus ordinary
    command/output parity before closing .2.3.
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
| 1 | `DEV-TOOLING.2.2` | `pending` | Fresh generated reference after diagnostics qualify |
| 2 | `DEV-TOOLING.2.3` | `pending` | Combined build and rendered navigation |
| 3 | `DEV-TOOLING.3` | `pending` | CI and artifact integration after the reference works |
| 4 | `DEV-TOOLING.4` | `pending` | Small observed PROGRAM navigation defect, then engine work |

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

- 2026-10-23 TOOLING0002: strict rustdoc9/Clippy5/fmt0, core85+1 and native server293+4/zero fail-filter, actual schema checks0, doctests3+1/all9 groups0; source14 doc-only/12 substitutions/schema47/frozen15/all359 pins exact. Initial restricted101 and native0 recovery retained; parser/source copied controls qualify, native handoff0/book gates0. No product gate change or push.

- 2026-10-23 DOC0295: native68065/public0 after4176.742s; all9 entry pages/21 exact-location warnings (core8/CLI1/server12), source308/schema47/frozen15 exact, raw11688B/a8c28992. Copied parser4/source faults refuse; direct compiler broken1/valid0/scratch removed, not project doctests. No source edits. Native handoff0, eightieth CH rotation34/46 reconstructs95152B losslessly; all14 values unchanged. Book/doc gates and hooks qualify the original baseline; .2.1.2 fixes warnings/examples next.

- 2026-10-23 DEV-TOOLING.1: final strict0/tests2/fmt0, actual alias help0/book0, source10 exact, public failure/signal/root/store controls and fixture cleanup qualify. Book renderer694/0 missing anchors/spelling42/links/README/release census0. Sample0 is a bounded launch observation, not a whole-delay cause. All14 status values unchanged.

## Commit Log

- DEV-TOOLING.2.1.2: REASONBRAID-TOOLING-0002, library documentation and qualified examples; exact commit through Git.

- DEV-TOOLING.2.1.1: REASONBRAID-DOC-0295, qualified original reference baseline and inventory/controls; exact commit through Git.

- DEV-TOOLING.1: REASONBRAID-TOOLING-0001, minimal task tool and first book delegation; exact commit through Git.

## Changelog

- `2026-10-23`: own the authorized adoption after clean R0756 closure.
