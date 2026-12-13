# DEV-TOOLING: Rust API reference and gradual xtask adoption

## Metadata

- Tree ID: `DEV-TOOLING`
- Status: `done`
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
- After the foundation, restore priority to the peer-engine prune and
  adjudication repairs. Both have since closed in
  `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4` and `PEER-COLLAB.4.3.2.2.2.3.20.6.4.5`.

## Task Tree

- ID: `DEV-TOOLING`
  Status: `done`
  Goal: rustdoc reference and incremental, evidence-backed workflow adoption.
  Children: DEV-TOOLING.1, DEV-TOOLING.2, DEV-TOOLING.3, DEV-TOOLING.4, DEV-TOOLING.5, DEV-TOOLING.6, DEV-TOOLING.7.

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
  Status: `done`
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
  Verification: complete qualification in child .2.3.2.2.2.4 plus earlier
    strict/native/example and standalone-control children closes this parent.
  Commit: REASONBRAID-TOOLING-0013 parent closure; exact commit through Git.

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
  Status: `done`
  Children: DEV-TOOLING.2.2.1, DEV-TOOLING.2.2.2.
  Goal: fresh rustdoc output and derived library index through cargo xtask api,
    preserving build caches and refusing ambiguous/symlink/volume escapes.
  Acceptance: actual complete reference, meaningful stale-output/failure/
    locality/concurrency controls and strict lint/tests; each run's diagnostics
    remain reviewable. Output ownership is explicit before generated deletion.
  Startup: TOOLING0002 committed217ca048, all26 hooks0, clean271 ahead,
    brief0/untracked and native postcommit handoff0 before activation. Read the
    complete dispatcher/tests/tool manifest, root workspace/alias, project_env
    contract/implementation, Cargo metadata/doc primary manuals and Annex A.
    Cleanup06:03:45+02:00 remains under24h. No library/schema change planned.
  Owned implementation: add cargo xtask api with serde_json metadata parsing
    (already locked elsewhere in this workspace), runtime workspace membership
    and all library crate kinds; derive the HTML index from selected targets,
    default features, --lib/--no-deps/--locked, forced -D warnings. Keep the
    existing bootstrap before Cargo and all book behavior until .2.3.
    Marker-owned target/api-reference-build is the existing generated cache;
    remove only its doc subtree after recursive regular-file/directory/device
    checks. Refuse symlinks, nested Git boundaries, special files, unknown
    ownership and simultaneous cooperative writers. Preserve compiler caches,
    raw historical evidence and source/schema banks; no cargo clean. Publish
    the index only after successful generation and complete library-page checks.
    Guard cleanup with an exclusive lock whose removal checks its own identity.
  Verification plan: focused strict all-target xtask lint/tests/fmt; isolated
    project-owned fixtures for dynamic inventory, stale pages, failure/streams,
    ownership/symlink/device controls and writer exclusion. Fixtures are data
    under this repository, not other Git repositories. The real launcher
    prepends compiler PATH, so instrumented controls use an explicit local fake
    read-only-toolchain directory rather than assuming PATH can shadow Cargo.
    Native device-positive plus explicit injected mismatch controls do not
    claim an off-volume write experiment. Actual full-project API invocation,
    all9 linked entry pages, stale sentinel removal/cache preservation, and
    real tiny-workspace valid/broken-link controls qualify the end-to-end path.
    Keep streams visible and actual child status; captured diagnostics remain
    repository-local. State the cooperative-workspace concurrency limit; no
    hostile concurrent filesystem-change qualification is claimed.
  Candidate: API dispatcher/module, explicit owner marker and inode-checked
    exclusive lock, recursive pre/post generation output checks and atomic
    derived index. Controls exercise rlib/proc-macro inventory, omitted binaries,
    inherited warning-flag replacement, stale/missing pages, preserved compiler
    data, child37/streams, ambiguous inventory/ownership, links/nested Git/FIFO,
    native device identity plus injected mismatch, and16 concurrent lock attempts
    while one owner holds the file; a replaced lock successor is preserved.
    Fixtures never git-init another repository and retain themselves on panic.
    Dependency resolution0 changes only xtask's existing serde_json dependency
    edge in Cargo.lock; no version/source changes. Formatter0 before freezing.
    Direct candidate bank pins310 source/build/environment files and47 schemas
    (357 total, not transitive); focused driver3526/native Clippy child61112
    starts, then xtask tests and formatting. Full raw/results/history in
    target/dev_tooling/api_reference/. Do not edit frozen sources while running.
    Focused driver3526 fully consumes0: strict all-target Clippy0, xtask tests
    2 unit+4 API+2 legacy command tests/zero fail-ignore-filter, fmt0; all357
    recorded inputs exact. Synthetic real-Cargo control74886 fully0: rlib/
    proc-macro reference positive0, deliberate broken-link101 with -D warnings
    despite inherited plain/encoded/build allow flags. Source/page/raw/actual
    exit/producer/binary identities retained in tiny_control-1; stale probe
    removed, no failed task index, compiler-area sentinel/marker exact, lock
    removed. These are synthetic compiler-policy controls, not extra native
    ReasonBraid tests; marked workspace retained for reproducibility.
    Actual project driver30564/alias child78028 now runs after independent
    metadata inventory agrees with tracked9 src/lib.rs targets. It seeds only
    an exclusive owned stale-document probe and compiler-area sentinel, retains
    full API stdout/stderr/results and checks all357 inputs before/after.
    Root cache marker/type/device/native layout checked before seeding. No
    actual project success is claimed until this child and verifier complete.
    Final artifact qualification also scans generated documentation bytes for
    this checkout's absolute root, independently of the derived-index check,
    so the published reference does not accidentally depend on this machine's
    checkout location. This is an output check, not a transitive input census.
  Pre-rename verification: actual alias/driver30564 consume0 after2510.921s;
    all9 titled pages and nine index links qualify, independent metadata versus
    tracked lib roots agrees. Source310/schema47 (357 direct inputs) exact;
    stale probe absent, compiler sentinel/marker exact, lock removed and core's
    optional fixture absent. Full1878B raw/bf5436af, index1400B/a622ee15 and all
    page/producer identities retained. Four copied index/page/exit faults refuse.
    Focused reader0 binds native8/zero fail-ignore-filter/full1450B raw/a6cd4409;
    independent rg source310 matches Git bank, five copied test and three copied
    input faults refuse. Real tiny control0/expected broken-link101 remains
    distinct from native tests. Artifact scan0 joins os.walk/rg1890 files,
    no current checkout-root bytes, injected copy refused by same detector/gate;
    all artifact hashes reconsume. Native public handoff0.
  - [x] **ROOT CAUSE (WHY + WHERE)** — pre-edit dispatcher cat0 lists book/help
    only, without an API task; Cargo's public doc contract is cumulative.
    Missing/stale output
    and namespace ambiguity are owned before generated deletion, with the
    existing baseline marker proving cache ownership.
  - [x] **ADDRESSED (verified)** — actual cargo xtask api0 builds nine entry
    pages/derived index and removes the owned stale probe while preserving the
    compiler area/marker. Native tiny positive0/broken101 and public refusal/
    failure/writer controls qualify the workflow; no failed task index publishes.
  - [x] **NO REGRESSION** — cargo clippy --locked --offline -p reasonbraid-xtask
    --all-targets -- -D warnings0; cargo test --locked --offline -p
    reasonbraid-xtask0, native8/zero fail-ignore-filter; fmt0. Source357 exact,
    schema47/frozen15 unchanged, actual API9, portability scan1890 and book
    renderer695/zero missing anchors/spelling42/links0. No engine or wire change.
  - [x] **LOCKSTEP** — book/live/canonical/INDEX/task/frontier/pointer aligned;
    all14 permanent statuses/G6G7G8 unchanged. Final doctrine hooks follow.
  README review: its existing contributor-command route to Annex A stays valid;
    this slice adds no Make entry point or change to the project objective/layout.
  Commit repair ownership: first commit71122 consumes1 at POSITIONAL-REF.
    Adding src/api.rs and tests/api.rs makes existing historical api.rs:N
    citations name three tracked files, including the original server module.
    The full refusal is retained; no historical citation or gate is weakened.
    Reopen this leaf, use unique api_reference.rs/api_reference_commands.rs
    names (independent rg finds neither name), preserve source/body/binding
    equivalence and all pre-rename evidence, then renew focused, real-compiler
    and actual-project qualification under final_names before retrying commit.
    Current inputs/bodies are archived before the move. This is a filename/
    private binding repair; no generator algorithm or public command changes.
    Rename proof0: both file bodies exact, main inverse substitution exact,
    all357 final inputs pinned. Final-name focused driver74252/native child64429
    starts; all v1 producers/diagnostics retained without overwrite.
    Final-name focused74252 consumes0: strict lint0/native8/fmt0, full1442B
    test raw/765c3f8a; independent reader0/all357 exact/eight copied faults refuse.
    Rename classifier0 and three copied body/binding faults refuse; positional
    gate0 resolves all883 occurrences after staged filenames update. Tiny real
    compiler driver0: valid0/broken101, strict override/no failed index/cache
    preservation qualify again. Actual full-project API now starts on final
    inputs; prior raw/artifacts remain separate from final_names evidence.
    Actual final-name driver55649/alias79950 remains pending. Native descendant
    observation0 at05:23 shows Cargo plus six Rustdoc processes; each Rustdoc
    has about13s CPU. One cert-spike entry is visible, not a complete reference.
    No delay cause is inferred; existing PEER P2 build-cost ownership remains.
  Commit: REASONBRAID-TOOLING-0003; resolve exact commit in Git.

- ID: `DEV-TOOLING.2.2.1`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0003.
  Goal: commit the qualified API generator before waiting on its final artifact
    refresh, following the director's commit-before-wait continuity rule.
  Acceptance: final-name strict lint/tests/fmt, real compiler positive/negative,
    exact rename proof, prior actual nine-library generation and explicit scope
    of the still-pending final-name artifact run. No premature final success.
  Verification: focused74252 fully0, cargo clippy --locked --offline -p
    reasonbraid-xtask --all-targets -- -D warnings0; cargo test --locked --offline
    -p reasonbraid-xtask0/native8/zero fail-ignore-filter, fmt0. Independent
    reader joins full1442B raw/765c3f8a and actual0, all357 pins exact/eight copied
    result/input faults refuse. Real compiler controls0: valid0/broken101 despite
    inherited allow flags, stale output removed/no failed index/cache preserved.
    Both renamed bodies exact, dispatcher inverse substitution exact, three
    copied body/binding faults refuse. POSITIONAL-REF0/all883 references resolve.
    Actual complete project generation30564 was0 before the filename repair;
    its libraries and generator bodies are unchanged. Renewed final-name
    driver55649/alias79950 remains pending and belongs only to .2.2.2.
  - [x] **ROOT CAUSE (WHY + WHERE)** — original dispatcher supports book/help
    only; cumulative Cargo documentation needs explicit fresh-output ownership.
  - [x] **ADDRESSED (verified)** — real generator builds complete nine-library
    reference before rename; final-name command controls and real compiler
    positive0/strict broken101 pass on identical generator bytes. The final
    all-library refresh is explicitly pending in the next verification child.
  - [x] **NO REGRESSION** — cargo clippy --locked --offline -p reasonbraid-xtask
    --all-targets -- -D warnings0 (focused74252); cargo test --locked --offline
    -p reasonbraid-xtask0/native8, fmt0 on final names. Exact357 recorded
    inputs/schema47/frozen15, copied fault controls and citation
    gate0. Previous book695/zero missing anchors/spelling42/links0 stays scoped
    to unchanged book source. No engine/wire behavior changes.
  - [x] **LOCKSTEP** — book/live/canonical/INDEX/task/pointer distinguish prior
    complete generation from pending final-name refresh;14 macro values unchanged.
  Commit record repair: attempt42977 consumes1, only TASK-ACCEPTANCE fails:
    strict lint command was in Verification prose, absent from the ticked box.
    Add the already qualified command/result inside NO REGRESSION; no rerun or
    weaker gate is needed. Other25 hooks pass, original full refusal retained
    in final_names/commit_implementation.log. Frozen source357 stays exact.
  Commit: REASONBRAID-TOOLING-0003; exact commit through Git; verification pending.

- ID: `DEV-TOOLING.2.2.2`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0004.
  Startup: implementation committed43ee1537516a9c699d302363152b1084c1685435,
    all26 hooks0, clean272 ahead and brief0/untracked. Required reference job
    remains active, so no handoff or safe-to-clear state is claimed. No code
    changes are planned in this verification child; all357 source pins stay exact.
  Goal: consume final-name actual API run and qualify the complete generated
    artifact before closing .2.2 or selecting the next implementation slice.
  Ownership: driver55649/alias79950, immutable source357 bank and producers under
    target/dev_tooling/api_reference/final_names/. Do not edit their inputs.
  Acceptance: actual alias/driver0, all9 titled library pages/relative index,
    stale probe removal/compiler sentinel and owner marker exact/lock removed,
    independent complete output scan/root-path refusal, joined exit/raw/page/
    producer identities, copied fault controls and public native closure.
    Update live/canonical/task/pointer records, close parent and commit.
  Verification: native driver55649 and actual cargo xtask api consume0 after
    1547.660s on final names. All9 titled entry pages/nine relative index links
    join independent metadata/tracked library roots. Full1406B raw SHA256
    8c5ea1d2375b4d68f6a62d24bd8afbb101540e2d473ebbb37b242840a34e31ff;
    index1400B/a622ee15 is exact versus pre-rename. All357 recorded inputs exact,
    schema47/frozen15 unchanged. Stale probe absent/compiler sentinel and owner
    marker exact/lock removed/core optional fixture absent. Final reader0 joins
    actual exits/raw/pages/producers and refuses four copied link/page/exit
    faults. Independent walk/rg manifests agree on1890 regular generated files,
    no current checkout-root bytes; injected copied root is refused by the same
    detector/gate. All output hashes reconsume. Focused native8 and real compiler
    valid0/broken101 remain separate populations, with no summed repeated tests.
    Custody final_names/completion_verified.json and all producer/raw/page banks.
    Final native public handoff60990 consumes0; all required jobs close. Book
    renderer695/zero missing anchors, derived pages/spelling42/links0; live-ledger
    history and complete14-row permanent section byte-exact, all357 inputs exact.
  Bounded diagnostic ownership: while the required job stays untouched, select
    one current Rustdoc descendant by native parent identity and take a read-only
    one-second/10ms public sample, bounded20s. Retain output/receipt and recheck
    identity; timeout reaps only the sampler. This can narrow one observation,
    not qualify the whole delay. Existing PEER P2 build-cost owner stays intact.
    Sample driver31576 consumes0 as a diagnostic receipt: its sampler times out
    at20s and is killed/reaped by subprocess.run; no sample file is produced.
    Native Rustdoc80053 stays under Cargo80010 with unchanged13.24s CPU from
    elapsed21:51 to22:11. This is not a completed sample or a root cause. Retain
    rustdoc_sample.log/result.json; required reference driver55649 stays running.
  - [x] **ROOT CAUSE (WHY + WHERE)** — final source filenames differ from the
    first qualified run; explicit final-name actual invocation closes that gap.
  - [x] **ADDRESSED (verified)** — driver55649/actual alias0,9 titled pages and
    relative index links, full1406B raw/8c5ea1d2 and index1400B/a622ee15 pinned;
    all357 inputs exact and complete generated artifact independently qualified.
  - [x] **NO REGRESSION** — final source strict all-target Clippy0/native8/fmt0
    in .2.2.1 remains exact, schema47/frozen15 untouched, copied artifact faults
    refuse and cache/stale/lock checks pass. No code changes in this child.
  - [x] **LOCKSTEP** — live/canonical/book/INDEX/task/frontier/pointer align;
    all14 permanent values/G6G7G8 unchanged. Required compilation is consumed.
  promotion: declined (Per-run artifact renewal; the existing canonical record already answers the general rustdoc/xtask questions.)
  Commit record repair: attempt27965 consumes1 solely at LESSON-PROMOTION;
    the new dated verification note lacks an explicit decision, while its
    canonical record already has the same answers header. Record the per-run
    decline above instead of manufacturing another question. Other25 hooks0;
    full original refusal retained in final_names/commit_qualification.log.
    Targeted47726 first refuses a wrapped decline: its parser requires the token
    and parenthesized reason on one physical line. Unwrap that declaration,
    preserve the gate, and recheck before retry. No source/output/input changes
    or renewed Rust compilation are needed.
  Commit: REASONBRAID-TOOLING-0004; exact commit through Git.

- ID: `DEV-TOOLING.2.3`
  Status: `done`
  Children: DEV-TOOLING.2.3.1, DEV-TOOLING.2.3.2.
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
  Verification: complete qualification in child .2.3.2.2.2.4 plus earlier
    strict/native/example and standalone-control children closes this parent.
  Commit: REASONBRAID-TOOLING-0013 parent closure; exact commit through Git.

- ID: `DEV-TOOLING.2.3.1`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0005.
  Goal: restore direct standalone make book rendering, preserving optional Cargo
    book/API commands and removing the measured Cargo build-lock queue.
  Startup: clean843e6930/273 ahead, all26 hooks0, brief0/untracked and native
    handoff18413 consumes0. Read Makefile, Annex A, workspace/launcher contract,
    parent latency evidence and current complete API qualification. No Rust or
    schema changes planned; README's make book description remains accurate.
  Acceptance: one recipe change only; before/after actual make book during the
    same controlled Cargo build, direct-render artifact parity, failed renderer
    diagnostics/failure propagation, native closure and synchronized records.
  Verification plan: own synthetic Cargo workspace under
    target/dev_tooling/book_standalone/ (no Git repository). Its build script
    derives storage from runtime cwd, writes ready and waits at most180s for
    release, then intentionally exits42 so Cargo101 is the expected holder
    control result; it does not run project tests. The real project_env invokes
    Cargo against its manifest while using this repository's actual build store.
    Bound the old make book probe10s in its own process group, capture queue
    text, terminate/reap only that group and prove it absent. After the model
    changes the recipe, the driver renders actual make book while the holder
    remains active, compares direct-render artifact hashes, and exercises a
    renderer37/streams control. Finally release/reap the Cargo holder; preserve
    every raw/receipt and expected negative separately from project test results.
    The driver never writes tracked files. All fixtures/stores remain local;
    no global cache, cargo clean or foreign repository writes.
  Runtime: driver50189/native holder53553 starts; baseline must qualify before
    recipe mutation. Producer syntax0; initial lockfile creation is
    explicitly offline before the subsequent locked Cargo build. All357 existing
    direct Rust/schema inputs are checked throughout. No tracked code changed.
  Verification: native driver50189 consumes0. Actual old make book waits10s
    with the public build-directory-lock diagnostic while the controlled Cargo
    holder stays active; only the probe group is terminated/reaped-15 and its
    absence verified. One recipe changes to direct local-environment mdbook.
    Actual candidate make book0 and direct renderer0 complete while that same
    holder remains active; all80 artifact files match byte-for-byte. Failed
    renderer37 keeps stdout/stderr/Error37 and Make returns2; the existing
    artifact stays exact. Holder is deliberately released to build-script42/
    Cargo101, both explicitly expected controls, then its group is absent.
    Independent reader0 joins raw exits/producers, os.walk/snapshot population80
    and all hashes, refuses four copied workflow faults. Full Makefile inverse
    proof0/copy fault refused; all357 prior direct Rust/schema inputs exact.
    Snapshot/raw/source/receipt custody target/dev_tooling/book_standalone/.
    No extra project Rust test outcome or broad performance claim is implied.
  - [x] **ROOT CAUSE (WHY + WHERE)** — old actual make book probe50189 waits10s
    on Cargo's build-directory lock under the controlled holder; prior bounded
    probe70934 independently observes the same queue during real project QA.
  - [x] **ADDRESSED (verified)** — python3 -B scripts/project_env.py python3 -B
    target/dev_tooling/book_standalone/run_control.py rc=0 (50189); actual
    make book rc=0 renders while
    the same holder is active after only the recipe changes to direct mdbook.
    Independent reader0 binds exits and the complete80-file parity snapshot.
  - [x] **NO REGRESSION** — python3 -B
    target/dev_tooling/book_standalone/verify_control.py rc=0; direct renderer
    rc=0/artifact80 byte-exact, child37
    stdout/stderr/failure preserved (Make2), expected Cargo101 holder and probe
    groups reaped. Makefile full-body inverse proof0/copied fault refused,
    all357 Rust/schema pins exact; no Rust source or wire change.
  - [x] **LOCKSTEP** — book/live/canonical/INDEX/task/frontier/pointer align;
    new canonical answer explains standalone rendering without Cargo; all14
    permanent statuses/G6G7G8 unchanged. Actual make book/derived pages/spelling42/
    links0, renderer695/zero missing anchors and native handoff0 qualify. Final
    commit hooks follow.
  Documentation containment: first runway23526 consumes1 because the new live
    entry leaves1522B under55000 versus p902122. Condense only this uncommitted
    digest, retaining complete canonical/task/raw evidence and every prior entry;
    do not raise thresholds. Same runway recheck0 at2291B headroom. Native
    closure93588 consumes0; no required job remains.
  Retrieval finding: preview79433 refuses the diagnostic's assumed map change;
    direct no-index comparison0 proves the candidate is identical, despite the
    staged new decision question and passing promotion gate. Native generator
    decision loop emits filenames only. DEV-TOOLING.5 owns the small fix next;
    current map stays faithfully derived, with no manual patch or gate change.
  Commit record repair: first97905 consumes1 solely at TASK-ACCEPTANCE: compact
    make0/reader0 labels match no tool-output signature. Paste the existing
    invocation and actual rc=0 into the ticked boxes, keeping all evidence and
    the gate unchanged. Other25 hooks pass; full refusal retained in commit.log.
    No implementation, runtime control or source-bank change is needed.
  Commit: REASONBRAID-TOOLING-0005; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2`
  Status: `done`
  Children: DEV-TOOLING.2.3.2.1, DEV-TOOLING.2.3.2.2.
  Goal: combined book/API command, honest standalone landing/navigation and
    complete reviewable artifact layout after standalone rendering is restored.
  Acceptance: actual complete combined artifact and rendered navigation, no
    stale pages, guarded publication and meaningful failure controls; focused
    strict lint/tests/fmt for changed Rust and synchronized book/live records.
  Startup order: DEV-TOOLING.5.1 owns the required lossless LIVE_STATUS rotation
    at the clean boundary before the intervening source slice; recheck runway
    before combined-source changes. Preserve permanent rows and prior bytes.
  Verification: complete qualification in child .2.3.2.2.2.4 plus earlier
    strict/native/example and standalone-control children closes this parent.
  Commit: REASONBRAID-TOOLING-0013 parent closure; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2.1`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0008.
  Goal: an honest API landing route in the standalone book, with current build
    instructions and a source-owned publication marker for the combined builder.
  Startup: clean224c3200/277 ahead, all26 hooks0, brief0/untracked and native
    handoff5915 rc=0. Read current Annex API/xtask section, book configuration,
    standalone recipe and .2.3 acceptance. No Rust/schema/interface changes.
  Acceptance: actual pinned renderer copies the HTML/marker byte-exactly;
    rendered book links reach the landing, its relative links/anchors resolve,
    and instructions invoke only existing commands. Focused book/source checks,
    synchronized live/canonical/task records and per-leaf commit.
  Plan: add docs/book/src/api/index.html plus reasonbraid-api-owner.txt, link
    the route from Annex A, and validate actual output with independent HTML/link
    and file/device identities. The page describes cargo xtask api and its
    existing output; combined-command instructions wait for .2.3.2.2.
  Verification: actual make book rc=0 copies1205B HTML/58bab6e5 and31B owner/
    831c6b8f byte-for-byte. Independent reader rc=0 validates same-volume regular
    files, Annex-to-landing link, both relative target pages and the API-section
    anchor; no checkout root. Three copied command/link/anchor faults refuse.
    The initial reader is retained: its equality check short-circuits copied
    link mutations. Final reader moves asset identity outside link qualification,
    so negative copies exercise command, missing target and missing anchor gates.
    Complete source/rendered/owner/qualifier identities in api_landing custody.
  - [x] **ROOT CAUSE (WHY + WHERE)** — Annex names the existing generated path
    but has no API landing link at baseline224c3200; source api/ is absent.
    This leaf owns the static route before the combined publisher.
  - [x] **ADDRESSED (verified)** — make book rc=0 and verify_landing.py rc=0:
    landing/marker copied exactly, Annex link and both relative targets/anchor
    resolve. Instructions invoke the already qualified cargo xtask api command.
  - [x] **NO REGRESSION** — source/rendered1205B/owner31B identities equal,
    three copied command/link/anchor faults refuse; no Rust/schema/CLI change.
    Focused book gates and source identity checks precede the commit.
  - [x] **LOCKSTEP** — book/live/canonical/INDEX/task/frontier/pointer align;
    only current commands are shown. Combined command remains .2.3.2.2 and all14
    macro values/G6G7G8 stay unchanged.
  Final book pages/renderer696 with zero missing anchors/spelling42/links/
    runway rc=0; source357 Rust/schema pins and all prior ledger history/complete
    permanent14-row section remain exact. Native handoff39746 rc=0; no required
    job remains. New canonical question is staged before deriving the Map.
  Commit: REASONBRAID-TOOLING-0008; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2.2`
  Status: `done`
  Children: DEV-TOOLING.2.3.2.2.1, DEV-TOOLING.2.3.2.2.2.
  Goal: cargo xtask docs/make docs build and publish a complete book/API tree,
    retaining the standalone landing route and adding the API-to-book backlink.
  Acceptance: guarded fresh API publication/no stale library pages, all assets
    and relative navigation, actual complete artifact, meaningful failure/
    ownership/concurrency controls, focused strict lint/tests/fmt and book sync.
  Implementation plan: retain direct make book. Add cargo xtask docs/make docs;
    keep the API cache writer lock through generation, book rendering and copy.
    Extend the existing generator with a completion callback while preserving
    cargo xtask api behavior. Preflight complete book output/ancestors before
    rendering; clear only marker-owned previous API publication. Renderer copies
    the current landing/owner; copy all fresh rustdoc assets under book/api while
    keeping its landing index until the complete API index/backlink publishes
    last. Validate file/device/Git boundaries before removal and after copy.
    Preserve API compiler caches/raw custody. Book-output writers are serialized
    by workflow; independent make book during combined publication is outside
    the qualified concurrent workflow. No deployed/public serving guarantee.
    Use existing FS guards with clear internal visibility rather than duplicate
    safety logic. Fake public command controls precede actual full combined
    artifact qualification; strict xtask lint/tests/fmt and complete linked
    asset/portability checks are required. First read affected Rust interfaces.
  Startup: clean695b6cbc/278 ahead, all26 hooks0, brief0/untracked and native
    handoff41230 rc=0. Re-read dispatcher/exit mapping, API FS guards/generate/
    lock closure and complete public command fixtures; current Annex/static
    landing/owner and Make interfaces reviewed. Relevant roadmap/tooling scope
    stays contributor documentation, no product/schema/interface promotion.
  Verification: complete qualification in child .2.3.2.2.2.4 plus earlier
    strict/native/example and standalone-control children closes this parent.
  Commit: REASONBRAID-TOOLING-0013 parent closure; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2.2.1`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0009.
  Goal: implement and qualify the guarded combined builder before waiting on
    the full-project artifact confirmation; commit verified code promptly.
  Ownership: dispatcher/docs target, completion callback keeping the API lock,
    shared FS guards, book_reference module, public command controls and docs.
  Acceptance: strict xtask all-target lint/tests/fmt; meaningful fake CLI child/
    ownership/cache/backlink/asset/writer controls and real compiler/renderer
    synthetic artifact; exact source/schema pins and synchronized book/live
    records. Full-project artifact remains explicitly pending in .2.3.2.2.2.
  Runtime: frozen359 direct inputs (311 Rust/build/environment,47 schemas,
    Makefile1; not transitive), focused driver53764. Strict cargo clippy --locked
    --offline -p reasonbraid-xtask --all-targets -- -D warnings rc=0 in48.485s;
    tests50426 rc=101: four integration tests pass, three combined controls
    invoke installed mdBook instead of the fixture. Launcher PATH diagnostic
    proves fixture bin was never selected; tests must explicitly prepend it.
    Original producer/input bank/raw/results and test source retained under
    target/dev_tooling/combined_docs/attempt-1; corrected controls require a new
    frozen bank and complete focused rerun. This fixture defect is owned here.
  - [x] **ROOT CAUSE (WHY + WHERE)** — prior dispatcher/Make provide api and
    book separately; standalone fallback links instructions, not a complete
    linked reference. Original focused three fixture failures are owned here:
    launcher diagnostic selects installed mdBook because fake bin is absent
    from PATH. Explicit fixture PATH repairs that setup; original evidence stays.
  - [x] **ADDRESSED (verified)** — completion callback retains the API lock;
    guarded marker-owned book/api refresh, full asset copy and index-last book
    backlink. Corrected native11 (groups2/7/2) rc=0; real Cargo/rustdoc/mdBook0.5.4
    synthetic two-library artifact rc=0/all63 API files; broken doc link rc=101
    leaves published book exact. Ownership, stale-page, stream/status, lock and
    cache controls pass. Separate copied faults refuse8 focused/5 synthetic.
  - [x] **NO REGRESSION (verified)** — cargo clippy --locked --offline -p
    reasonbraid-xtask --all-targets -- -D warnings rc=0 (41.933s); cargo test
    --locked --offline -p reasonbraid-xtask rc=0 (352.098s), zero fail/ignore/
    filter; cargo fmt --all -- --check rc=0. All359 direct inputs remain exact
    through qualification (311 source/build/environment,47 schema,Makefile1;
    not exhaustive transitive inputs). Existing standalone api/book behavior
    remains qualified. Full-project artifact is pending .2.3.2.2.2, no CI claim.
  - [x] **LOCKSTEP** — README60/2322B, Annex/fallback, derived book pages,
    canonical answers/index and live/task records sync. Book pages/links/
    spelling rc=0. All14 macro values/G6G7G8 unchanged; no product/schema change.
  Evidence: target/dev_tooling/combined_docs/attempt-1 and renderer selection
    diagnostic retain initial rc101; attempt-2 holds final frozen bank, raw,
    actual exits and independent named-source reader. tiny_control-1 preserves
    real tool inputs/logs/artifact/binary/producer hashes and independent reader.
    Synthetic/compiler/copied controls are not extra native tests. Commit verified
    implementation now, then activate full-project confirmation from clean Git.
  Commit: REASONBRAID-TOOLING-0009; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2.2.2`
  Status: `done`
  Goal: consume the actual full-project make docs/cargo alias result, verify
    complete book/API assets, navigation and portability, then close parents.
  Acceptance: native actual exit0/all9 API entries and complete source-to-output
    asset identity graph, book links/backlink, fresh old-page removal/owner/cache
    preservation, source/schema/book input identities, meaningful copied faults,
    public native closure and a follow-up verification commit before CI.
  Startup: implementationc9698dd3/279 ahead, clean/all26 hooks0/brief0-untracked;
    native handoff61260 rc=0. Read actual make docs producer, current Annex/API
    source/owner/config and complete publication contract. No code change is
    planned: consume actual make docs and independently qualify the full tree.
  Runtime: native driver8423/child20973 make docs selected all9 libraries;
    frozen359 direct plus49 book/config/assets/README inputs. Source walk/rg
    sets agree. Consume actual outer/child exit before qualification; no frozen
    code/book edits. Prepared independent full-copy/navigation reader must pass.
  Runtime diagnostic: native process observation records owned Rustdoc children;
    doc/.lock lsof has no holder. One-second sample collects, then symbol work
    exceeds the useful interval; terminate only identified sampler23450, native
    exit143/PID absent/no children/same Rustdoc parent proved. No sample file or
    whole-delay cause established. Raw receipts retained under project_run/;
    existing P2 PEER-COLLAB.4.3.2.2.2.3.16 keeps host/build-cost ownership.
  Documentation closure plan: first consume/qualify the actual frozen-source
    artifact and retain its complete tree plus source commitc9698dd3. Then add
    the book's qualification note. Render that narrative through direct make
    book and compose it with the unchanged retained API subtree, with checked
    owner/types/device/Git boundaries and no competing writer. Re-derive the
    complete final asset/navigation graph and current49 book inputs separately.
    This one-off evidence narrative refresh is not another public build command;
    the actual make docs run retains its own frozen49 source/receipt evidence.
  Result: actual make docs/driver8423 rc=0 after2002.371s; all9 entry pages,
    source1890/published1891/book1971 file identity graph passes, stale probes
    absent/owner exact/cache sentinel retained/lock removed. Direct359 and49
    source inputs exact. Independent whole-artifact navigation then refuses;
    do not promote compiler/copy success into a complete-navigation claim.
  Children: .2.3.2.2.2.1 baseline/triage, .2.3.2.2.2.2 book links/source gate,
    .2.3.2.2.2.3 Rustdoc link compatibility, .2.3.2.2.2.4 final qualification.
  Verification: complete artifact qualified in child .2.3.2.2.2.4; original
    failures and their repair children remain retained separately.
  Commit: REASONBRAID-TOOLING-0013 parent closure; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2.2.2.1`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0010.
  Goal: retain and independently triage the actual successful builder's failing
    navigation baseline; commit bounded findings before separate repairs.
  Ownership: exact frozen source/raw/asset graph and failing artifact, reader
    correctness controls, canonical/live/book/task synchronization.
  Reproduction: run actual make docs, then the retained verify_project_docs.py.
    Its href/src target check refuses despite strict compiler success. Snapshot
    target/dev_tooling/combined_docs/project_run/navigation_baseline/artifact
    retains the complete1971-file failing publication, exact to producer bank.
  Findings: book adapter-boundary/about citations escape book source/output;
    source check only tests checkout existence, allowing this publication gap.
    Rustdoc inherited Instrument docs contain dispatcher#setting-the-default-
    subscriber and super::Subscriber URLs. Two trait.impl JS paths are absent.
    Separate checker path normalization also mishandles root '/' in404.html.
    Diagnose each family before classifying/counting genuine defects; upstream
    generated output is observed through public HTML, no dependency edits.
  - [x] **RE-DERIVE** — actual make docs/driver8423 rc=0 after2002.371s;
    independent archived graph is source1890/published1891/book1971 exact.
    DOM and independent raw href counts agree:72 escaping book references
    (36 source occurrences, repeated in print),288 inherited dispatcher URLs,
    1152 invalid Rust-scheme URLs; two absent implementation scripts remain
    unclassified. Total1514 occurrences are candidates including those two,
    not1514 distinct defects. Original source gate rc=0 reproduces false pass.
  - [x] **FALSIFY** — copied missing/duplicate/wrong-family/exit faults refuse;
    HTTPS stays external while super::Subscriber is diagnosed. Original reader
    skipped Rust schemes and mishandled root '/' in404; revisions retained.
    Final reader records that site-root URL separately from relative targets.
  - [x] **DURABILITY** — complete failing artifact/raw/producer/reader/input
    banks retained under project_run/navigation_baseline. All408 direct/book
    inputs match exact Gitc9698dd3 through independent batch object reads.
    Raw API source reconstructs exactly from retained publication and its raw
    index. Final reader uses that Git revision/archive, so later docs/cache
    changes cannot silently alter this historical baseline.
  - [x] **LOCKSTEP** — MEMORY.md, CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md,
    task/index, canonical question/index and Annex align. Current narrative
    explicitly reports open navigation qualification; no Rust/schema change.
    All14 macro values/G6G7G8 unchanged. Book/normal hooks precede commit.
  Limits: this qualifies a failing baseline, not complete navigation. Existing
    native11/compiler controls remain separate; no new project Rust test run.
    Missing script diagnosis/repair belongs .2.3.2.2.2.3; book/gate repair .2.
  Cleanup steering: current record2026-10-23T06:03:45+02:00 was18h12m old
    at2026-10-23T22:15:59Z; next due2026-10-24T06:03:45+02:00. No cleanup
    performed or record overwritten; all cited artifacts/caches retained.
  Commit: REASONBRAID-TOOLING-0010; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2.2.2.2`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0011.
  Priority: P1 documentation correctness/gate scope, before artifact signoff.
  Goal: repair book repository citations as repo-relative references and ensure
    the source link gate rejects targets outside the book even when they exist.
  Acceptance: original false-pass reproduction, meaningful boundary/CLI controls,
    rendered book checks, exact unrelated source/API preservation and book sync.
  Startup: cleanbdcfb1bb/280 ahead/all26 hooks0/brief0-untracked/native
    handoff97097 rc=0. Read full source gate/caller contract and all36 citation
    contexts in adapter-boundary/about; canonical baseline source manifest and
    current Annex qualification limits reviewed. Scoped roadmap §19/§24 stays
    contributor documentation, no product/Rust/schema change.
  Plan: seven public Bash controls use a virtual worktree with this same Git
    directory read-only, no new Git repository or index mutation. Pair unchanged
    test source against original/repaired gate; resolve each target and require
    containment in source root, including symlinks. Convert only the36 archived
    escaping Markdown citations to label plus repository-relative inline path,
    preserving every target record and all surrounding prose. Keep existing
    self-test/CLI. Actual rendering must remove all72 escaped references; API
    inherited-link/script defects remain explicitly owned by the next leaf.
  - [x] **ROOT CAUSE (WHY + WHERE)** — original python3 -B scripts/project_env.py
    python3 -B -m unittest discover -s scripts/tests -p test_book_links.py -v
    rc=1 (three intended outside-existing/symlink failures, four passes); gate
    only calls exists after resolution. Copied real-book source with35 existing
    record targets returns0 on original gate despite36 escaping citations.
    Same project Git directory is read-only; main index remains unchanged.
  - [x] **ADDRESSED (verified)** — resolved target must remain inside source
    root. Final unchanged5115B/5f90790c tests rc=0/all7 pass. The copied real book
    now refuses1 with36 outside-source diagnostics. Exact36 source replacements
    across two files reconstruct old bytes inversely; all35 target records exact.
    Actual rendering removes72 escaped href occurrences to0. Full API navigation
    remains open in the next leaf, not promoted by this narrative repair.
  - [x] **NO REGRESSION (verified)** — python3 -B scripts/project_env.py python3
    -B -m unittest discover -s scripts/tests -p test_book_links.py -v rc=0,
    seven passes/zero failures-errors-skips. Bash syntax/legacy self-test8/source
    gate rc=0; make book/pages/renderer697 with zero missing anchors/spelling42
    rc=0. Independent reader rc=0 checks2593 narrative relative page/asset
    occurrences with0 missing and refuses6 copied result/HTML faults. All359
    direct Rust/build/schema/Make pins and archived1971-file baseline exact.
    Python7, legacy8 and copied controls are separate populations; no Rust run.
  - [x] **LOCKSTEP** — MEMORY.md, CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md,
    task/index, canonical question/index and book/derived index sync. Annex
    documents sibling links, root-relative inline record paths, resolved source
    containment and current API qualification limit. make book rc=0; pages/
    renderer/spelling/source-link checks rc=0. All14 macro values and
    G6G7G8 unchanged. No Rust/schema/API/dependency pin or public CLI change.
  Evidence: target/dev_tooling/book_link_boundary/ retains original/final test
    and gate sources, paired full raw/exits, original failed fixtures, copied
    real-source counterfactual and input owner, exact replacement/inverse banks,
    independent reader,35 record pins and closure logs. Current standalone82-file
    rendering reconstructs from retained baseline plus50 changed/new files;
    manifest/delta retained separately from the failing full API artifact.
  Commit: REASONBRAID-TOOLING-0011; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2.2.2.3`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0012.
  Priority: P1 complete reference navigation, before artifact signoff.
  Goal: diagnose inherited Rustdoc links/missing implementation assets against
    primary public docs and repair project-owned generation without changing
    dependency sources, pins, Rust public API or product behavior.
  Acceptance: explicit narrow root causes and qualified compatibility strategy,
    focused tests/strict lint for Rust edits, actual compiler/artifact controls,
    copied bad-link/asset faults and truthful upstream/feature scope.
  Startup: clean6c396077/282 ahead/all26 hooks0/brief0-untracked/native
    handoff61786 rc=0. Changelog runway restored before code changes. Review
    API generator/index/lock callback, book publisher/index-last, launcher and
    complete public command fixtures; current Annex/default API scope and
    failing artifact/corrected historical reader are canonical inputs.
  Investigation/implementation plan: inspect actual borrowed-impl HTML context,
    primary tracing docs and pinned Cargo.lock; reproduce empty versus populated
    trait implementor scripts through a real owned std-only compiler control.
    Only after root causes are proven, add a narrow project-owned link repair/
    validation helper using Python standard-library HTML/TOML parsing, invoked
    by the existing Rust orchestration under its writer lock before publishing
    the API index. Version-bound fallback shapes, scoped borrowed-trait contexts,
    missing empty implementation loader handling and all other bytes need
    explicit positive/negative controls. Validate the combined book before its
    final index publication too, so builder success owns rendered target checks.
    No dependency source/pin/public Rust API change. Reject unknown broken
    targets rather than broad rewrites. Keep root discovery runtime-relative,
    Unix file/device/Git guards and same-volume storage; no network build gate.
    Focused strict lint/native/script tests and real tiny compiler/renderer
    controls precede an implementation commit. Full-project fresh confirmation
    remains the next .2.3.2.2.2.4 leaf; commit before waiting on that build.
  Proven investigation: trait_probe std-only actual API rc=0 in0.759s.
    Empty has a private implementor, empty implementors-list and absent async
    JS; Populated has public Visible inline and its data JS. Actual AttemptStream
    handles are private; ListenUpstream implementation occurs in test code.
    Native --extern-html-root-url capability probe rc=1 explicitly requires
    -Z unstable-options; do not enable it. Public Rustdoc manual states imported
    link failures emit no warning. Real borrowed impl headers are plain names
    without dependency namespace/source hrefs, so do not guess destinations.
    Decision: recognize only pinned tracing0.1.44 Instrument/WithSubscriber
    summary method/href/label shapes with no source link, unwrap the unresolved
    anchors to their unchanged labels. All other broken URLs refuse. The book
    can point to complete upstream docs separately. Omit only a missing async
    trait.impl loader immediately after a confirmed empty list; populated or
    otherwise missing scripts refuse. Preserve every other byte. No JS data is
    fabricated. Parent writer lock/same-volume typed trees remain required.
    Evidence: target/dev_tooling/rustdoc_links/trait_probe/observed.json,
    extern_option_probe.log/result and actual API output. Primary references:
    https://doc.rust-lang.org/rustdoc/write-documentation/linking-to-items-by-name.html
    and docs.rs tracing0.1.44/trace-core0.1.36 pages. All native probe jobs consumed0;
    capability rc1 is an expected scoped result, not a failed project gate.
  Implementation: scripts/rustdoc_reference.py prepares all narrow HTML edits
    in memory and checks every local href/src file target before writing. Only
    recognized borrowed tracing0.1.44 contexts lose their anchor wrappers;
    labels, native signatures and all other bytes remain. Only an absent async
    trait.impl loader immediately after the exact empty list can be omitted.
    Parent PID lock/owner, regular same-device files, ancestors and nested Git
    boundaries are checked. Unknown schemes, missing targets and escapes refuse.
    Per-file exclusive temporary write/fsync/rename follows complete validation.
    Rust calls prepare before root index publication and read-only book checks
    after copying/before linked index publication; child statuses propagate.
  Control-driven corrections: initial HTMLParser method offset collided with
    its integer field; original failed output/source retained in attempt-1.
    Rename character_offset and require no Traceback in expected-refusal tests.
    Real tiny control then exposed root404 base href=/; the pinned renderer and
    actual book both emit this hosting fallback. Permit exactly one such base
    on root404 only, reject other bases; no remote-host availability claim.
    Initial native QA was stopped143 with exact owned descendant census; no
    test completion is claimed. Tiny-2 then correctly refused its incomplete
    fixture (copied landing linked absent Annex A); add the referenced chapter,
    leaving production code unchanged. Tiny-3 compiler/renderer valid0, broken
    book1 before final index, broken Rustdoc101 preserving book; actual70-file
    API copy graph/public implementation JS match, empty loader omitted.
    Root-directory positive probe further showed ../ incorrectly mapped to
    /index.html. Append index component before joining, including encoded slash.
    Final identical positive control is red on prior helper1, green on repair.
    Second native bank therefore becomes superseded; final frozen run required.
    All failed attempts/sources/owned fixtures stay in rustdoc_links custody.
  Verification: final attempt-3 strict cargo clippy --locked --offline -p
    reasonbraid-xtask --all-targets -- -D warnings rc=0, cargo test --locked
    --offline -p reasonbraid-xtask rc=0/186.212s, cargo fmt --all -- --check rc=0.
    Native11 groups2/7/2 all pass; raw1608B/3d567097 joins all source names/exits,
    independent rg population and361 direct input identities; eight copied
    result/input faults refuse. Final Python7 pass, root prior-helper positive1
    versus final0, no traceback accepted. Tiny-4 final compiler/renderer valid0,
    broken book1/fallback retained, Rustdoc101/book exact;70 API files/public
    populated JS exact, missing empty loader omitted. Final actual_copy-3 helper
    and independent flat/raw reader1442→0,1440 label wrappers/two loaders only,
    all1889 files/290 changed HTML/remaining bytes exact;27256 local references,
    five copied faults refused. Mixed composition1971 files checks read-only0
    with fallback and linked index separately; not fresh full-project output.
    Book/pages/renderer697-zero-anchors/spelling42/links pass. Fresh full-project
    .2.3.2.2.2.4 remains required before signoff/CI. No required QA job in flight.
    Attempt-2 tests0 later hit the source-identity guard1 after the known root fix;
    it is superseded and never claimed as final frozen qualification. First
    owned native driver/children were stopped143; all results consumed.
  - [x] **REPRODUCE / ISSUE** — retained nine-library native output contains1442
    malformed/missing API reference occurrences; independent old/new reader
    re-derives exact hrefs and native trait probe distinguishes empty/populated.
  - [x] **ROOT CAUSE (WHY + WHERE)** — imported tracing summaries retain relative
    Rust-style references without warnings; missing async JS emitted beside
    private-only empty trait list. Primary manual/native probes corroborate.
  - [x] **FIX** — narrowly unwrap recognized pinned borrowed anchors and omit
    only missing empty-list loader; validate local href/src targets under parent
    writer lock before both indexes; preserve other bytes/implementation data.
  - [x] **ADDRESSED (verified)** — independent before1442/after0 plus exact raw
    byte reconstruction; real compiler/renderer70-file control0 and broken
    book1/API101 distinguish pre-index failure behavior. Copied faults refuse.
  - [x] **NO REGRESSION** — cargo clippy --locked --offline -p reasonbraid-xtask
    --all-targets -- -D warnings0; native11/fmt0, Python7, immutable361 direct
    inputs, mixed1971-file readonly target check0 and book gates0. No product
    source, schema or dependency pin change. All14 macro values unchanged.
  - [x] **LOCKSTEP** — MEMORY/CHANGELOG/DEV_NOTES/LIVE_STATUS, canonical/INDEX,
    Annex A/task/index synchronized; README/Map contract unchanged. Complete
    fresh artifact and CI remain explicitly pending; no complete signoff claim.
  Commit gate correction: first hook1 preserves initial_commit.log/result.
    Pointer-currency main check passed, but its self-test correctly refused my
    shortened active_work_unit field without the required frontier token. Restore
    canonical frontier-leaf syntax; no checker change. Redacted staged secret
    report identifies only canonical line632's slash-concatenated result prose
    after the words API files. It is a generic-api-key heuristic false positive,
    with no credential involved. Rewrite as ordinary result sentences; do not
    allowlist or weaken the scanner. Re-run staged scan/pointer self-test and
    complete hooks; all361 code/verification inputs remain exact.
  Commit: REASONBRAID-TOOLING-0012; exact commit through Git.

- ID: `DEV-TOOLING.2.3.2.2.2.4`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0013.
  Goal: re-qualify the complete real-project book/API graph after both repairs;
    only then close the publication parents and proceed to CI.
  Acceptance: actual successful builder, independently checked complete assets/
    navigation, source identities and failure controls, docs and native closure.
  Startup: clean2fd68ad0/283 ahead/all26 hooks0/brief0-untracked/native
    handoff21915 rc=0. No owned background job. UTC00:01:06 confirms cleanup
    not due until04:03:45UTC (06:03:45+02:00); no deletion/record refresh.
  Plan: freeze361 direct code/schema/build inputs plus current49 book/README
    inputs, all bound to committed Git2fd68ad0; not exhaustive transitive inputs.
    Confirm old native1890-file source reconstructs from retained baseline before
    documented owned API refresh. Run actual make docs with same-volume stale
    API/book probes and preserved compiler sentinel; consume driver and child.
    Independently enumerate every source/publication/book file (walk plus rg),
    compare full byte graphs/index/backlink/library inventory/owner/cache/lock,
    validate all local href/src file targets including invalid schemes and root
    escapes; root404 hosting fallback stays explicit. Compare every fresh API byte
    to the independently byte-qualified normalized native corpus and every fresh
    book byte to the prior qualified current-source composition; diagnose any
    difference before accepting it. Retain whole final artifact
    and manifests/raw/receipts. Copied missing/corrupt/owner/exit/scheme/escape
    controls must refuse. Fragment/browser/remote availability scope stays honest.
    Book/docs/live closure and commit precede CI .3; no product/pin changes.
  Narrative closure follows the parent .2.3.2.2.2's existing plan: retain and
    qualify the actual frozen artifact first; only then update the book note,
    render direct make book and compose unchanged archived API under exclusive
    cache writer lock/typed same-volume guards. Check before/after final index,
    independent targets/full API identity and final49 publication inputs. Keep
    original410-input actual evidence separate from this one-off narrative
    refresh; retain final manifest/changed-file delta for exact reconstruction.
    No extra public builder or Rust source change. Prepared reader's synthetic
    positive graph/navigation and ten copied faults pass; actual result pending.
  Running: tool session82268, make PID61192; durable
    target/dev_tooling/docs_confirmation/project_running.json names the job.
    Producer preflight confirms361+49 direct inputs exact against Git2fd68ad0,
    old1890 native files reconstruct byte-exact from retained baseline before
    refresh. Actual compiler starts all9 libraries; completion not claimed.
  Fresh result: actual make docs/driver0 after2184.309s, raw1814B/cd72af10;
    source1890/published1891/book1971 complete graph, all9 entries,410 input
    identities/cache/stale/lock controls pass. Full fresh qualification pending.
  Owned suspicious difference: first independent reader1 on exact prior-byte
    oracle. Preserve reader_before_triage.py and full fresh1971-file artifact
    under project_run/byte_triage/. Same1890 file count; eight removed/eight new
    content-addressed search chunks, search.index/root.js changes, plus help/
    settings data-current-crate metadata. All other shared filenames are exact.
    Priority P1 verification, impact not yet classified: establish shared-output
    root cause and search integrity through native public controls and runtime
    behavior before accepting any exception. Do not broadly ignore differences.
  Diagnosed: native two-crate order control changes only help/settings selected
    crate. A second native public/private-type control reproduces absent versus
    empty detailed signature metadata; both orders'12 query tables are exact.
    Official rustdoc1.98.0 Node test integration, pinned source SHA, decodes all
    search rows. An explicit15-ID bijection preserves every name/path/entry/
    function/type/description and inverted membership under three narrowly
    defined empty/absent signature encodings. Fourteen main and nine edge query
    tables match exactly; seven semantic corruptions refuse. Initial semantic
    reader's assumption that empty-detail rows had zero inverted memberships was
    false: each of the three has one, preserved on both sides. Retain/refuse
    that attempt; correct the observer without changing native output.
  Durability extension owned here before source edits: keep the verification
    producer, complete index dumper/comparator, native order reproducer and
    pinned official-helper adapter preparation as tracked evidence instruments
    under docs/tasks/artifacts/dev-tooling/. No new normal-build dependency or
    public task; Node is an optional read-only diagnostic runtime. Record public
    tagged upstream helper URL/hash and exact adapter changes; output/caches
    remain under target/. Re-run meaningful positive/corruption controls on
    tracked sources. Narrow final reader to proven native variations and bind
    complete per-run file hashes; never skip the search subtree wholesale.
  Final qualification: tracked dumpers enumerate31 query tables, including the
    earlier edge cases and eight tiny-control queries; all match. Complete search
    census12503 names/976 paths/11980 entries/10732 functions/763 types/2635
    descriptions;15-ID bijection and all references/signatures/memberships exact
    under only three native empty/absent encodings (IDs5164,5178,12224).
    Seven semantic and four shared-resource copied faults refuse. Official
    unmodified helper CLI's ten expected cases pass for both corpora; wrong
    expectation1. No browser/remote/full-fragment or bitwise reproducibility claim.
  - [x] **ROOT CAUSE (WHY + WHERE)** — first full-byte reader1 retained with
    all fresh output. Native reversed-order controls reproduce help/settings
    selected-crate metadata and private-type empty/absent signatures. Eight
    changed hash-named chunks/root are bound to complete decoded projections;
    all other common files are byte-exact. Observer's false zero-membership
    assumption is corrected and failed attempts retained, no native edit.
  - [x] **ADDRESSED (verified)** — actual make docs/driver0 after2184.309s,
    raw1814B/SHA256cd72af10ae6b949c9480827006106a44a94be492b2c11214bb60d0fbd74156d8.
    Independent reader0:1890 source/1891 publication/1971 book files, all9
    library entries,29859 local-reference occurrences/zero missing-invalid.
    Ten graph/navigation faults refuse; owners/cache/sentinel/stale/lock checks0.
    All410 input identities exact against committed2fd68ad0. Narrow shared
    resource qualifier binds every per-run asset hash and semantic dump hash.
  - [x] **NO REGRESSION** — committed TOOLING0012 strict Clippy/native11/fmt
    inputs361 stay exact; no Rust/helper/product source changed. Tracked search
    adapter preparation/dumps/semantic/shared-resource controls consume0;
    output guards refuse dangling/out-of-namespace destinations. Final note
    reader0 preserves all1891 API files, reconstructs1971 files from original
    plus49 deltas, checks29859 targets/zero missing,361 direct inputs and final49
    publication inputs; only Annex changed with exact bounded inverse. Five
    narrative faults refuse. Final book pages/renderer697/0/spelling42/links0.
  - [x] **RE-DERIVE / FALSIFY / DURABILITY** — complete producers tracked under
    docs/tasks/artifacts/dev-tooling/ with replay preconditions and limits.
    Pinned official rustdoc1.98.0 helper URL/SHA256 recorded; observed Node26.8.1
    read-only runtime. All raw results, failed observers/native controls/full
    original artifact, final manifest/delta and source banks retained under
    target/dev_tooling/docs_confirmation/. Final narrative reader4965B/
    SHA2560600ac21da244157cb8c3276b0dcddd032cc4cb0c7fd05fc30e625c82d846a64.
  - [x] **LOCKSTEP** — Annex qualification and keep-one-build-together advice,
    live/canonical/INDEX/task/pointer align. All14 macro rows/G6G7G8 unchanged;
    CI artifact/migration follow-up remains .3, PROGRAM routing .4, then PEER P1.
    Native closure and normal commit hooks follow; no cleanup/deletion/pin change.
  Verification: all required qualification jobs consumed0; final runway0 and
    native handoff94865 rc=0. Normal hooks are recorded at commit. Prior failed/superseded runs
    remain evidence and are not promoted into final success.
  Commit: REASONBRAID-TOOLING-0013; exact commit through Git.

- ID: `DEV-TOOLING.3`
  Status: `done`
  Goal: integrate reference build with the existing documentation CI job and
    retain a reviewable documentation artifact; close the adoption foundation.
  Acceptance: existing CI environment and book stay supported; generated
    reference and book navigation match the artifact layout, relevant controls
    pass, remaining gradual migrations have concrete owners and triggers.
  Integration notes recovered while .2.3.2.2.2 waits (no CI edit yet): existing
    job installs mdbook in .project-data/cargo/bin and calls it by explicit path;
    cargo xtask docs will need that bin on PATH. Keep ci_env --rust bootstrap.
    Prior verified1890-file API manifest includes hidden .lock; narrow complete
    docs/book/book artifact upload must preserve hidden generated files too.
    Existing workflows use actions/upload-artifact@v4; primary GitHub artifact
    docs still show v4, directory path, missing-file error and hidden-file opt-in.
    Local workflow/body checks are distinct from pending remote execution.
  Adjacent owned P2 documentation defect: actual make help says clippy runs
    --all-targets -- -D warnings, while make --dry-run clippy shows --all-features
    too. The command description understates feature coverage. Correct that
    help line with .3 migration/CI docs after .4's frozen Make input is released;
    no Make/code change during the current actual artifact qualification.
  Work unit: REASONBRAID-TOOLING-0014.
  Startup: clean2a3b9cdc/284 ahead/all26 hooks0/brief0-untracked/native
    handoff50291 rc=0. Read workflow book/check/PG jobs, ci_env/project_env
    boundaries, Make/help/dispatcher, docs/ci.md and Annex A, ROADMAP19/24.
  Plan owned before edits: replace only book job's renderer-only command with
    cargo xtask docs, keep pinned local renderer/bootstrap, add local cargo/bin
    to PATH, allow90-minute cold build, upload only complete docs/book/book with
    hidden files included and missing output an error. Default success condition
    prevents publishing a failed command's output. Keep existing action versions.
    Verify parsed YAML/unchanged other jobs, Bash syntax and extracted body with
    instrumented tool failures/version/PATH, existing ci_env and reference-helper
    controls. Actual full-project builder is qualified in TOOLING0013; do not
    relabel local body controls as remote Linux/upload evidence. Remote result
    remains pending next push, with full local CI before that push.
    Fix owned make-help feature flag and adjacent docs/ci.md stale13-doctrine
    label (actual registry driver reports26); remove copied numeric total.
    Add concrete DEV-TOOLING.7 migration owners/triggers after PEER P1; keep
    fast standalone make book/direct policy launchers. Synchronize live/book/
    canonical records and commit before PROGRAM routing.
  - [x] **ROOT CAUSE (WHY + WHERE)** — prior workflow book job invokes only
    mdbook build docs/book. Make help omits actual recipe's --all-features;
    docs/ci.md carries13 while the current driver prints26. Exact baseline
    Git2a3b9cdc/source copies and actual make help/dry-run establish the mismatch.
  - [x] **ADDRESSED (verified)** — parsed actual YAML retains pre-Cargo
    ci_env --rust, pinned local renderer/install args; extracted Bash body
    positive0 verifies local renderer PATH and tiny complete fixture output.
    Installer37/version1/docs101 stop or propagate exactly. Narrow upload path,
    hidden-file true/missing-file error/default-success settings verified against
    official upload-artifact@v4 documentation; actual remote upload is not run.
    Make help and real dry-run strict all-feature command agree; all other
    Make bytes and other jobs are exact against2a3b9cdc. No compiler/action pin
    or product source changes.90-minute timeout is a budget, not a Linux timing.
  - [x] **NO REGRESSION** — native python unittest test_ci_env.py8 and
    test_rustdoc_reference.py7 consume0. Existing actual default-library combined
    builder/tool qualification remains TOOLING0013, distinct from local body
    controls. Actual direct make book0; derived pages/check/renderer697/zero
    missing anchors/spelling42/source links0. First derived-index check1 precedes
    normal regeneration, no failed build promoted. No new Rust source.
  - [x] **RE-DERIVE / FALSIFY / DURABILITY** — tracked
    docs/tasks/artifacts/dev-tooling/qualify_documentation_ci.py parses actual
    workflow via installed read-only Ruby YAML, executes the extracted body with
    instrumented tools and records exact source/producer identities/raw/events.
    Positive plus three distinct failing stages exercise order/PATH/status.
    All evidence stays target/dev_tooling/documentation_ci/. No compiler
    installation, Linux execution or artifact service invocation is claimed.
  - [x] **LOCKSTEP** — live ledgers, pointer/tree/index, canonical answers/INDEX,
    docs/ci.md, Make help and book Annex/derived index align. DEV-TOOLING.7.1/.7.2
    hold concrete migration goals, ownership, triggers and parity contracts after
    PEER P1. Existing fast standalone book/pre-Cargo launchers stay direct.
    All14 macro rows/G6G7G8 unchanged. Remote result is owned for the next push;
    full local CI precedes push. No public serving or release claim.
  Verification: focused/control/book/runway gates0; native handoff10599 rc=0.
    Normal hooks follow before clean boundary. Daily cleanup not yet due.
  Commit: REASONBRAID-TOOLING-0014; exact commit through Git.

- ID: `DEV-TOOLING.4`
  Status: `done`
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
  Work unit: REASONBRAID-DOC-0298.
  Startup: clean03e12dfd/285 ahead/all26 hooks0/brief0-untracked/native
    handoff21215 rc=0; UTC01:50:35, cleanup not due until04:03:45UTC.
    Read complete PROGRAM and relevant index/Annex/canonical memory authority.
    Git97fe885ce17ea32565df744b6308993e0577091d (2026-09-11) introduced the
    historical pause/frontier; Gitb58c646f53d5f18e4298a1d28e12dabde215590d
    (2026-09-09) introduced the index's current-tree copy. Exact patches read;
    both were valid past routing, now stale against canonical current pointer.
  Plan owned before edits: route PROGRAM/index to MEMORY.md/owning frontier,
    qualify phase table as historical through LIVE_STATUS.md and preserve every
    phase/gate/backlog/ADR/demo/previous-synchronization byte. Book explains
    canonical resume route without copying a leaf. Normal derived/book/live/
    focused doctrine/native/commit checks; no product/code change.
  promotion: declined (routine routing repair; existing MEMORY_ARCHITECTURE and
    docs/decisions/2026-09-11_mechanized-document-invariants.md defines the rule)
  - [x] **ROOT CAUSE (WHY + WHERE)** — Git97fe885c's exact PROGRAM diff
    introduced the old paused frontier; Gitb58c646f introduced the copied index
    tree. Both persist in current03e12dfd despite MEMORY's different active
    owner and current full-PNT authority. They were valid past instructions,
    preserved in Git/history, not current execution authority.
  - [x] **ADDRESSED (verified)** — PROGRAM/index now route execution to
    MEMORY.md/owning frontier and qualification to LIVE_STATUS.md. Old current
    pause/executable assertions removed; phase table and post-LAN/gate/backlog/
    ADR/demo/previous synchronization sections compare byte-exact against
    committed03e12dfd, except the explicitly replaced qualification paragraph.
    Before/after hashes and comparison scopes retained in source_verified.json;
    replay uses git show03e12dfd and named section boundaries in PROGRAM.
  - [x] **NO REGRESSION** — actual make book/derived pages/renderer697/zero
    missing anchors/spelling42/source links/frontier gate0. No code/schema/
    compiler/action pin changes. All14 permanent qualification rows and every
    prior dated ledger byte are preserved; focused documentation checks and
    normal hooks qualify this routing change.
  - [x] **LOCKSTEP** — PROGRAM/index, Annex/derived index, live ledgers and
    DEV-TOOLING tree/pointer agree. Later .7 migrations stay pending behind
    PEER P1 prune/adjudication. Commit then clean/native handoff before pivot;
    MEMORY's next action names that transition without activating another tree.
  Verification: source/book/runway/pointer gates0; native handoff72490 rc=0.
    Normal hooks follow before clean boundary.
  Commit: REASONBRAID-DOC-0298; exact commit through Git.

- ID: `DEV-TOOLING.5`
  Status: `done`
  Children: DEV-TOOLING.5.1, DEV-TOOLING.5.2, DEV-TOOLING.5.3.
  Priority: P2, small continuity defect; fix immediately after TOOLING0005's
    clean boundary, before the next implementation slice.
  Goal: render decision-record answers in the derived Knowledge Map, honoring
    the promotion route the existing LESSON-PROMOTION gate accepts.
  Reproduction/root cause: the staged rustdoc/xtask decision gains “Why does
    standalone make book render without going through Cargo?”; public generator
    output stays byte-identical and contains the filename but not that question.
    Native lesson gate27926 returns0/decision recorded. The generator's Decision
    records loop emits filenames only; only the docs/knowledge loop reads staged
    answers metadata. Evidence: book_standalone/decision_question_retrieval_gap.json,
    candidate map/source/producer hashes. No claim about every retrieval route.
  Impact: a promoted decision remains reachable by filename, but its declared
    question is absent from the orientation map's searchable text.
  Acceptance: staged decision questions rendered, missing metadata legal, working
    edits/untracked sources excluded; meaningful public controls against existing
    project alternate indexes, preserved real-index bytes, no foreign Git repo
    or submodule changes. Re-derive map, verify copied/source fault controls and
    normal hooks, update the book/live/canonical/task records and commit.
  Verification: through children.
  Commit: through children.

- ID: `DEV-TOOLING.5.1`
  Status: `done`
  Work unit: REASONBRAID-DOC-0296.
  Goal: losslessly rotate LIVE_STATUS at the clean boundary before the next
    source slice or larger entry, preserving all14 permanent rows and history.
  Startup: clean107ee896/274 ahead, all26 hooks0, brief0/untracked and native
    handoff48489 rc=0. Read local rotation/containment canonical contracts and
    public tool help/apply implementation; no source/compiler/schema change.
    Rotate the committed live ledger before adding this leaf’s own entry.
  Acceptance: public rotation plan/apply, exact predecessor/retrieval/byte proof,
    unchanged permanent section, sufficient reserved runway, synchronized
    ownership/live records and a dedicated maintenance commit. No code change.
  Verification: public plan/apply92588 rc=0; forty-first rotation retires12
    records/keeps13, frozen33296B/headroom21704. p902122/target21220 from60
    non-rotation commits. Source Git107ee896e0ee146d4a63e7ca7ceb8b292cf017a7,
    blob a7542d866d7457d63ba823d839e149886fead250; source52706B/SHA256
    30831a85c5360624567202eb0bae01b4e9f5d63264afb4ecfdf64ee105dcc642.
    Independent verify_rotation.py rc=0: show/cat-file equal;31794B retained
    prefix plus20912B Git suffix including old notice reconstruct every source
    byte. Source25 records join retained13/retired12. Permanent14 rows/full
    section byte-exact; four copied source/prefix/truncation/object faults refuse.
    Complete raw/actual receipts/producers/frozen before/after identities retained
    in target/dev_tooling/live_status_rotation/. Own dated entry added only after
    frozen proof; verify final composition/runway separately before commit.
  - [x] **ROOT CAUSE (WHY + WHERE)** — prior runway23526 rc=1 identifies reserved
    headroom pressure; compacting the new digest permits TOOLING0005's clean
    boundary, but the next larger entry needs this owned rotation first.
  - [x] **ADDRESSED (verified)** — python3 -B scripts/rotate_changelog.py
    --ledger live-status --apply DEV-TOOLING.5.1 rc=0 retires12/keeps13;
    frozen headroom21704 exceeds derived target21220, with no cap increase.
  - [x] **NO REGRESSION** — python3 -B
    target/dev_tooling/live_status_rotation/verify_rotation.py rc=0 reconstructs
    all52706 bytes from named Git source;14 permanent rows byte-exact, four
    copied faults refuse. No production source/schema change or Rust rerun.
  - [x] **LOCKSTEP** — book/live/canonical/INDEX/task/frontier/pointer align;
    all14 qualification values/G6G7G8 unchanged. Final docs/native/commit checks
    precede clean boundary; frozen transition and own entry remain distinct.
  promotion: declined (Per-run lossless ledger transition; existing canonical rotation and containment contracts remain authoritative.)
  Final composition rc=0: remove only the416B own entry and recover frozen
    rotation exactly; final33712B/headroom21288 remains above target21220.
    Other ledger histories and all357 direct inputs exact. Actual make book,
    derived pages/renderer695 with zero missing anchors/spelling42/links/runway
    rc=0; native handoff30814 rc=0. No required job remains before commit hooks.
  Commit: REASONBRAID-DOC-0296; exact commit through Git.

- ID: `DEV-TOOLING.5.2`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0006.
  Goal: verify the question-retrieval contract and repair the observed decision
    metadata gap with staged-source public controls and derived map/book sync.
  Acceptance: parent's retrieval controls and normal focused script checks;
    preserve real index and source-scope limits, commit before combined docs.
  Startup: clean c5728fac/275 ahead, all26 hooks0, brief0/untracked/native
    handoff78633 rc=0. Read generator, lesson-promotion contract, decision template,
    metadata examples and local generated-index route. Existing generator's
    seven controls cover knowledge metadata/index scoping; the decision loop
    emits filenames only. Inventory indexed metadata formats before editing.
  Verification plan: public generator controls with temporary alternate indexes
    in this same repository, virtual staged blobs and no other Git repository.
    Preserve main-index bytes; cover indexed versus working content, missing
    metadata, supported answer formats and omitted sources. Capture original
    failing case first, then focused Python/script checks and actual map render.
  Metadata inventory rc=0:437 indexed top-level records =377 decisions/60
    knowledge. Decisions have30 inline fields,230 front-matter lists (839
    single-line items),27 freeform prose answers sections and90 without answers;
    knowledge60 inline. Preserve prose-only filename links; render nonempty
    inline fields and contiguous indented question lists, with continuation
    support. This avoids copying historical essays into the orientation map.
    Full index blob/size/hash/format bank is metadata_inventory.json; source
    remains unchanged, original generator frozen before the failing controls.
    Consume complete input in the metadata reader to avoid early-pipe SIGPIPE.
  Controls: initial source/tests b0e79479 and both raw runs remain retained;
    before final qualification add fixture owner receipts and printf output,
    strengthen literal text control with a backslash and Bash xpg_echo enabled.
    Final test SHA57465569 stays identical across original-copy replay and the
    repaired public command. Original exact generator5646026e returns rc=1/five
    failures/two passes; final dae05d56 returns rc=0/seven passed. Final full1336B
    raw/ed16e73c, baseline41648B/fbaafbca and actual receipts retained under
    final_controls/. Real index preserved; failures retain owner/index/raws,
    successful fixtures removed. Independent final reader/copy faults follow.
    No Rust or schema changes; repeated invocations are separate populations.
  Verification: final independent controls reader rc=0 on identical source57465569,
    original-copy5646026e/repaired dae05d56; native Python7 pass, original5 fail2
    pass, four copied result faults refuse. Existing shell self-check rc=0/seven
    arms remains separate. Actual generator rc=0; independent map reader rc=0
    matches438 staged record rows,378 decisions/261 with metadata/60 knowledge.
    All437 baseline blobs remain exact and knowledge section byte-identical;
    three copied duplicate/missing/wrong-question map faults refuse. Complete
    output151559B/87e55ee3 and staged input blobs/hashes retained. Final book/
    script/native/commit gates follow; no Rust/schema/wire change.
  - [x] **ROOT CAUSE (WHY + WHERE)** — original public controls exit=1/five
    failures, generator's decision loop emits filenames only while promotion
    accepts answers metadata; retained exact staged-question reproduction0.
  - [x] **ADDRESSED (verified)** — python3 -B -m unittest discover -s scripts/tests
    -p test_knowledge_map_answers.py -v rc=0/seven passed; final actual generator
    rc=0 and verify_map.py rc=0 match all438 rows/261 decision metadata fields.
  - [x] **NO REGRESSION** — final original-copy/public pair uses identical tests,
    real-index fingerprints hold; existing generator --self-test rc=0/seven arms,
    Bash syntax rc=0, all437 baseline metadata blobs/knowledge section exact.
    Four copied result and three map faults refuse; no Rust changes.
  - [x] **LOCKSTEP** — new canonical answers/INDEX, generated Map, book/live/task/
    pointer align; all14 status values/G6G7G8 unchanged. Record input scope is
    explicit; separate curated-source gap is owned by .5.3 before more source work.

  Documentation: make book/derived pages/renderer696 with zero missing anchors/
    spelling42/links/Bash syntax/runway rc=0. All prior ledger history,14-row
    permanent section and357 recorded Rust/schema inputs exact. Final staged-map
    pinning and native closure precede commit hooks.
  Final indexed generation98887 rc=0 is byte-exact with the151559B candidate;
    verify_final_map.py rc=0 binds final staged blob identities and all438 rows,
    with three copied map faults refused. Native handoff88272 rc=0; no required
    job remains before normal hooks. Separate curated input remains .5.3.
  Commit: REASONBRAID-TOOLING-0006; exact commit through Git.

- ID: `DEV-TOOLING.5.3`
  Status: `done`
  Work unit: REASONBRAID-TOOLING-0007.
  Priority: P2, small generated-input scope repair immediately after .5.2's
    clean commit, before combined documentation implementation.
  Goal: make the curated subsystem source obey the staged-source ownership
    contract, then state the whole generated map's scope accurately.
  Reproduction/root cause: retained final-control alternate index omits
    knowledge-map/subsystems.md, but its public generator stdout contains a
    distinctive long line from the real working file. curated_input_gap.json
    binds the owned fixture/index/owner/marker evidence. Generator reads that
    section with -f/sed on the working path; record loops use Git's index.
  Impact: an unstaged curated edit can enter a generated commit even though the
    generator header says sources come from the index. Current .5.2 claims are
    explicitly scoped to record entries; no manual map patch or waiver follows.
  Acceptance: public original/repaired controls with alternate indexes in this
    repository; staged curated text wins, omitted source stays absent, comment
    stripping preserved and main index unchanged. Focused script checks/book/
    live/canonical/task sync, normal hooks and per-leaf clean commit.
  Startup: clean054569b9/276 ahead, all26 hooks0, brief0/untracked and native
    handoff55407 rc=0. Generator decision/knowledge metadata repair is committed;
    curated branch still reads -f/sed from the working path. Read the branch,
    public test fixture/metadata contracts and current book/source scope.
  Plan: freeze current generator dae05d56 and seven-test source57465569; add
    three public controls for staged override/comment stripping, staged source
    without a physical file, and omitted index source despite a working file.
    All use this project's alternate index and virtual blobs; the missing-file
    case uses an owned temporary worktree directory with this same Git directory,
    never another repository. Preserve main-index bytes and failed-fixture owner
    receipts. Capture original failures before replacing working-file reads with
    indexed reads; then focused suite/self-check/syntax/actual map/book gates.
  Controls: original public suite rc=1/three curated failures/seven old passes;
    repaired suite rc=0/ten passed on identical a4e1dc38 test source. Prior seven
    methods remain byte-exact against frozen57465569. Original generator
    dae05d56/final a268ea75; full1839B repaired raw/be05d89c and original19815B/
    5292d000 retained. verify_controls.py rc=0 binds ten names/outcomes/source
    identities and refuses four copied result faults. Bash syntax rc=0; existing
    generator self-check rc=0/seven arms, separate from Python outcomes.
  Verification: paired controls and copied faults qualify; actual staged
    curated/record output and final book/script/native/commit gates follow.
  - [x] **ROOT CAUSE (WHY + WHERE)** — original public suite exit=1/three
    curated-source failures; retained alternate index omits the curated path
    while old stdout contains its working text. Old branch uses -f/sed.
  - [x] **ADDRESSED (verified)** — python3 -B -m unittest discover -s scripts/tests
    -p test_knowledge_map_answers.py -v rc=0/ten passed, including staged override,
    missing physical file and omitted indexed source; comment stripping holds.
  - [x] **NO REGRESSION** — identical paired source a4e1dc38/old seven methods
    byte-exact, main index fingerprints hold; existing generator self-check rc=0/
    seven arms and bash -n knowledge-map/scripts/gen_knowledge_map.sh rc=0.
    Four copied outcome faults refuse; no Rust/schema/wire change.
  - [x] **LOCKSTEP** — book/live/canonical/INDEX/generated map/task/pointer align;
    data-source contract now covers curated text and record entries. All14
    qualification values/G6G7G8 unchanged; final actual publication checks follow.


  Documentation: actual make book/derived pages/renderer696 with zero missing
    anchors/spelling42/links/runway rc=0. All ledger history/permanent14-row
    section and357 recorded Rust/schema inputs exact. Actual map/index-source
    pinning and native closure precede the normal commit hooks.
  Actual staged generator39806 rc=0; verify_map.py rc=0 matches438 record rows/
    378 decisions261 metadata/60 knowledge, all437 baseline blobs exact. Curated
    prefix and knowledge section stay byte-exact versus committed output;
    indexed curated SHA25660cb2241 binds its bytes. Four copied map faults
    refuse, including curated-prefix mutation. Complete151613B output/c2acbebc
    and input/producer identities retained. Native handoff30785 rc=0; no required
    job remains before normal commit hooks.
  Commit: REASONBRAID-TOOLING-0007; exact commit through Git.

- ID: `DEV-TOOLING.6`
  Status: `done`
  Work unit: REASONBRAID-DOC-0297.
  Priority: P2 continuity prerequisite before the larger API repair/confirmation.
  Goal: restore the existing derived changelog runway through lossless public
    rotation; keep every retired byte retrievable through exact Git identities.
  Startup: cleandbb94b2d/281 ahead/all26 hooks0/brief0-untracked/native
    handoff75417 rc=0. Current changelog91425B under96000B ceiling leaves4575B;
    public plan rc=0 derives p902286B/60 non-rotation commits, target22860B,
    retire16 and estimate71891B/headroom24109. Ordinary check rc=0; two p90 entries
    would consume4572B, so rotate before the forthcoming code/verification pair.
    Read published rotation help, canonical2026-09-09 procedure and Annex's
    frozen-proof/own-entry ordering. Donor containment guide is read-only and
    unchanged21327B/SHA2568f77fa39c9bcb9cfc43166259a627a6ced64682030088400b727dccc5d674a53.
  Ownership: changelog rotation and exact source/retained/retired reconstruction,
    current entry, live/book/task/canonical records. No policy/threshold/code
    change or artifact deletion. All prior permanent14 macro bytes stay exact.
  Acceptance: freeze Git predecessor/blob and compare show/cat-file; public
    plan/apply, independent reconstruction/retired counts/retrieval and copied
    faults, separate frozen/own-entry proofs, final runway/book/native/commit0.
  promotion: declined (per-run maintenance instance; canonical rotation and containment contracts are unchanged)
  - [x] **RE-DERIVE** — public plan/apply rc=0, eighty-first rotation16
    retired/41 retained from57 source records. Exact Gitdbb94b2d/blob00cb5268
    source91425B; show/cat-file equal. Independent70385B prefix+21040B Git
    suffix including old notice reconstruct every byte. Independent historical
    blob reader derives60 positive non-rotation deltas, upper p902286/median1385,
    target22860. No threshold/source-code/policy change.
  - [x] **FALSIFY** — five copied source/prefix/seal-hash/seal-commit/count
    faults refuse. Plan71891 versus actual frozen71886 differs exactly5B:
    planning keeps the old footer, apply regenerates it. Independent old/new
    footer lengths reproduce that difference; no unexplained byte drift.
  - [x] **DURABILITY** — source Git commit/blob/full before/frozen/entry bytes,
    plan/apply raw/exits, independent60-pair history bank/reader retained at
    target/dev_tooling/changelog_rotation_2026-10-24/. Frozen headroom24114;
    own entry672B follows proof, final72558B/headroom23442≥target22860, with
    exact inverse composition. Final actual book/runway/native checks precede
    commit; current full14-row status section stays byte-exact.
  - [x] **LOCKSTEP** — MEMORY.md, CHANGELOG.md, DEV_NOTES.md, LIVE_STATUS.md,
    tree/index/canonical records and book clarify frozen/entry and estimated/
    actual notice sizes. make book/pages/renderer697/spelling42/source links/
    all-ledger runway rc=0. All14 macro values/G6G7G8 unchanged; inherited API
    repair/complete artifact signoff remain pending. No generated artifact
    cleanup or deletion; daily record/next-due time unchanged.
  Commit: REASONBRAID-DOC-0297; exact commit through Git.

- ID: `DEV-TOOLING.7`
  Status: `done`
  Priority: P2, scheduled gradual migration after the P1 engine repairs.
  Goal: adopt further workflow orchestration one verified command at a time.
  Children: DEV-TOOLING.7.1, DEV-TOOLING.7.2.
  Activation: the named P1 prune and adjudication prerequisites and the
    foundation/routing work are complete. Pick `.7.1` when the PNT queue
    reaches contributor tooling and the required checks can run on the host.
  Limit: Make/Python commands stay authoritative until their migration proves
    equivalent; direct make book and pre-Cargo environment launchers stay direct.

- ID: `DEV-TOOLING.7.1`
  Status: `done` — verified opt-in check delegation.
  Owner: engineering, REASONBRAID-TOOLING-0015 after clean `6cf2c6aac`.
  Goal: add opt-in cargo xtask check delegating the existing make check workflow,
    without changing Make's current recipe or moving its process ownership.
  Acceptance: read current Make/check/test/browser contracts; preserve argv,
    working root, local stores, streams, first failure and signal statuses;
    unknown/extra arguments refuse. Focused strict all-target Clippy/tests/fmt,
    meaningful command controls and book sync. Real full gate at a significant
    milestone/before push, not a new full gate for every small migration.
  Trigger: parent .7 activation, then clean/native handoff before implementation.
  Verification: focused command controls and the actual Cargo alias passed.
  Commit: REASONBRAID-TOOLING-0015.

- ID: `DEV-TOOLING.7.2`
  Status: `done` — migrated check and test with focused parity. Live workspace verification is in `.7.2.1`.
  Owner: engineering, REASONBRAID-TOOLING-0016 after clean `63af63db5`.
  Goal: after .7.1 qualification, move the check sequence into one Rust owner
    and make the compatibility target delegate without recursion or duplicate
    steps. Keep database/browser launchers as public process-ownership contracts.
  Acceptance: freeze the current ordered format/lint/binary-build/test-build/
    browser-execution sequence and flags, observe command/failure parity, preserve
    locality and deadline boundaries; strict lint/tests/fmt and relevant gate.
    No Cargo speedup claim. Keep focused fmt/clippy and standalone book direct.
  Trigger: .7.1 complete, P1 priority clear, relevant contracts re-read; split
    further if one safe slice cannot own both implementation and qualification.
  Verification: focused command and failure parity passed.
  Commit: REASONBRAID-TOOLING-0016.

- ID: `DEV-TOOLING.7.2.1`
  Status: `done` — verified the actual migrated workspace check.
  Owner: engineering, REASONBRAID-TOOLING-0021 after clean `700e67c5a`.
  Acceptance: use the normal `make check` entry point on the clean migration
    commit with available host headroom and conservative concurrency. Consume
    the actual format, strict lint, locked builds and pinned browser result.
    Record any failing stage and preserve prerequisite or release limits.
  Second run on `449418d2d`: formatting, strict lint and both locked builds
    passed. The pinned-browser workspace run completed; Make returned 2
    after the test runner returned 101 for two test targets. Four CLI mailbox
    failures and one node socket-closure failure are owned below. The browser
    round-trip and console browser tests passed. `DATABASE_URL` was unset.
  Third run on `ba9563675`: formatting, lint, locked builds, all 44 CLI
    mailbox tests and the repaired node socket test passed. The pinned run
    completed and reported one node reply-pipe test failure. See `.7.2.1.4`.
  Final run on `700e67c5a`: `make check` exited zero through the ordinary
    entry. Formatting, strict lint, locked binary and test builds and the
    pinned browser run passed. The 132 test target summaries reported 2,338
    passed, zero failed and 223 ignored. `DATABASE_URL` was unset. The broader
    pre-push checkpoint remains separate.

- ID: `DEV-TOOLING.7.2.1.1`
  Status: `done` — repaired strict lint failures in the paired Codex adapter.
  Owner: engineering, REASONBRAID-TOOLING-0017 after clean `b84d0c0a0`.
  Reproduction: the actual migrated `make check` passed formatting and
    stopped at four strict CLI lints before building or entering the pinned
    browser. The affected code predates the workflow migration.
  Acceptance: fix the reported lint causes, preserve authenticated loopback
    admission and terminal observation, and pass focused CLI lint and Codex
    checks. Retry the workspace gate under `DEV-TOOLING.7.2.1` after commit.

- ID: `DEV-TOOLING.7.2.1.2`
  Status: `done` — repaired the four CLI mailbox integration fixtures.
  Owner: engineering, REASONBRAID-TOOLING-0018.
  Reproduction: `make check` on `449418d2d` failed both Codex watcher tests
    when their origin lacked the metadata route, the worktree storage fixture
    counted seven body reads instead of two, and the Kimi terminal fixture
    rejected the launch ID assigned by exact-session recovery after SIGKILL.
  Acceptance: restore the failed controls against current public contracts,
    including metadata-only watching, exact worktree storage and verified
    same-session reopening. Run the four affected integration tests.
  Verification: all four repaired controls and the adjacent ordinary idle or
    saved Codex turn control passed in the same focused run. Commit:
    REASONBRAID-TOOLING-0018.

- ID: `DEV-TOOLING.7.2.1.3`
  Status: `done` — verify node socket closure with a separate EOF bound.
  Owner: engineering, REASONBRAID-TOOLING-0019 after clean `edbebcac9`.
  Reproduction: `source_launch_spawn_error_retains_actual_stdio_until_explicit_cleanup`
    received `WouldBlock` in its post-cleanup EOF assertion in the pinned
    workspace run. Both source process tests passed when run together in
    isolation from the same binary. The original two-thread host-admission
    control group reproduced the failure with 47 passed and two ignored.
    Immediate post-cleanup timing and actual handle retirement need to be
    distinguished before changing the control.
  Acceptance: establish the cause with original-node commands, preserve the
    pre-cleanup hold and the post-cleanup EOF requirement, and verify any
    repair with the smallest meaningful test of concurrent execution.
  Previous-run cleanup: the failed worktree storage fixture left its own
    detached listener supervisor and worker running after the origin exited.
    The ordinary stop command released the exact fixture binding. Both fixture
    processes exited and the shared live watcher stayed present. The fixture
    repair in `.7.2.1.2` now checks ownership release during each passing test.
  Verification: the two-thread host-admission control group passed 48 tests
    with two existing ignored. Commit: REASONBRAID-TOOLING-0019.

  Discussion capture (DBIQNP, 2026-12-13): The director expects an external
    client to discover always-on and one-shot ReasonBraid process instances and
    query available process evidence through the API or MCP. The proposed
    acceptance check compares both interfaces from a separate client for a
    running service and a completed job, with the same authority, source and
    observation time and an explicit account of stale, withheld or missing
    information. This belongs to the existing proposal assessment in
    `SIGNOFF-REPAIR.6.4`. Workspace verification remains the active work.

- ID: `DEV-TOOLING.7.2.1.4`
  Status: `done` — verify guest stdio closure under concurrency.
  Owner: engineering, REASONBRAID-TOOLING-0020 after clean `ba9563675`.
  Reproduction: the workspace run's source-bridge test received `WouldBlock`
    reading its nonblocking reply pipe after the real child exited. The same
    complete Node library passed when rerun separately with two threads.
    The unchanged host-admission group with three threads reproduced that
    EOF failure and a post-cleanup Unix socket timeout in the neighboring
    failed-launch ownership test.
  Acceptance: preserve the exact child wait, reply bytes, release of the
    original writer, and failed-launch ownership assertions. Verify EOF with
    a finite bound using the same concurrent host-admission controls.
  Verification: the two repaired cases and the other host-admission controls
    passed with three test threads (112 passed, two existing ignored).
    Commit: REASONBRAID-TOOLING-0020.

  Discussion capture (DBIQNP, 2026-12-13): Dynamic discovery must include
    always-on components and instances started for newly enrolled peers.
    External API and MCP clients should query each discovered instance's
    current semantic state, events and retained outcome. For processes with
    defined actions, advertise the actions available to the caller in the
    current state through both interfaces. Invoke an action on the exact
    instance, refuse stale targets and return an outcome receipt through the
    same API and MCP contract. Review this under the existing
    `SIGNOFF-REPAIR.6.4` proposal. Workspace verification continues.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| — | — | `done` | The migrated workspace check passed through the normal Make entry. |

## Decisions

- `2026-10-23`: explicit “go for both rustdoc and gradual adoption of xtask”
  supersedes the earlier DBIQNP discussion, recorded in PEER-COLLAB's R0756 leaf.
- `2026-10-23`: use the existing crates/* workspace layout, register `xtask`
  as a development tool, keep pre-Cargo project_env and retain Make compatibility.
- `2026-10-23`: primary references checked: Cargo configuration/cargo-doc
  manuals and matklad/cargo-xtask. This is a project binary plus Cargo alias.

## Open Questions

- None for the qualified reference scope. Combined navigation and CI retain
  concrete owners in DEV-TOOLING.2.3 and DEV-TOOLING.3.

## Blockers

- None.

## Verification Log

- 2026-10-24 DOC0298: exact Git97fe885c/b58c646f origin diffs; current routes use MEMORY/owning frontier and LIVE_STATUS. Phase table/maps/gates/previous synchronization byte-exact; actual book697/0/spelling42/links/frontier0. No code or macro change. Clean boundary precedes PEER P1 return.

- 2026-10-24 TOOLING0014: YAML/Bash/extracted-body0/37/1/101 controls and Make help/dry-run parity; all other jobs/Make bytes exact. Native ci_env8/reference7 pass; actual book697/0/spelling42/links0. Complete artifact upload configured; Linux/upload remains pending next push. Migration .7 owners/triggers scheduled after PEER P1, macro rows unchanged.

- 2026-10-24 TOOLING0013: fresh actual0/2184.309s/410 Git-bound direct inputs; complete1890/1891/1971 asset graph,29859 local refs/zero bad and ten faults. Native ordering root cause proved; complete12503-ID decoded search/31 query tables equal, seven semantic/four resource faults. Separate final narrative1971/unchanged API1891/delta49/five faults. Book697/0/spelling42/links0; all macro values unchanged.

- 2026-10-24 TOOLING0012: final strict0/native11 (2/7/2)/fmt0 on361 inputs, independent eight faults; Python7 and prior-helper root positive1/final0. Final real tiny70-file compiler/renderer0/book1/API101, copied native1442→0 with every unselected byte exact/five faults, mixed1971-file checks readonly0. Book697/0/spelling42/links/runway0. All attempted jobs consumed; fresh complete-project generation remains next.

- 2026-10-24 DOC0297: public plan/apply0/81st rotation16 retired41 kept; source91425B/Gitdbb94b2d/blob00cb5268 and70385+21040 reconstruct0. Independent60 deltas/p902286/median1385/target22860; frozen71886/headroom24114 and five copied faults refuse. Plan71891 difference5 is old/new footer, independently proved. Own entry is separate, final composition/runway checked before commit. No code/policy/status/artifact deletion.

- 2026-10-24 TOOLING0011: original seven controls rc1/three intended failures/four passes to final rc0/seven passes on identical5f90790c test source; legacy8/Bash syntax separate0. Copied real book original0/repaired1 with36 diagnostics/main index exact. Inverse two source files/36 citations and35 targets exact; actual rendered escapes72→0,2593 narrative relative occurrences/zero missing,697 headings/zero anchors. Independent six copied faults refuse,359 direct pins/archive1971 exact. Standalone82-file after snapshot/delta retained; API defects remain next.

- 2026-10-24 TOOLING0010: actual make docs0/2002.371s/all9, copy graph1890/1891/1971 exact; complete navigation NOT qualified. Archived revision-bound reader0 verifies1514 candidates (72 escaping book/288 dispatcher/1152 Rust schemes/2 unclassified scripts), independent raw/source counts and four copied faults. Original source gate0 false-pass reproduced; original reader defects retained/repaired for baseline. All408 source/book inputs Gitc9698dd3 exact; no Rust/schema change.

- 2026-10-23 TOOLING0009: corrected strict lint/native11/fmt rc=0; initial renderer-selection rc101 retained and fixed. Independent reader derives names from Rust source/refuses8 copied faults, all359 direct inputs exact. Real Cargo/rustdoc/mdBook0.5.4 two-library combined artifact rc0/all63 API files; strict broken link101 preserves published book; independent5 copied faults refuse. Full-project confirmation explicitly pending .2.3.2.2.2.

- 2026-10-23 TOOLING0008: actual make book/landing reader rc0,1205B HTML and31B owner exact/same-volume regular; Annex route/both relative targets/API anchor resolve. Three copied command/link/anchor faults refused by their own gates, initial short-circuiting reader retained. No Rust/schema/CLI change.

- 2026-10-23 TOOLING0007: original rc1/three curated failures/seven passes; repaired rc0/ten passes on identical a4e1dc38 tests, old seven methods byte-exact/main index unchanged. Result reader rc0/four copied faults refuse, full1839B raw/be05d89c; Bash syntax/existing shell self-check7 rc0 separately. No Rust change.

- 2026-10-23 TOOLING0006: final paired source57465569/original rc1 (5 fail2 pass)/repaired rc0 (7 pass); generator self-checks7 separate/Bash syntax0. Independent result faults4 refused; actual map438 rows/378 decisions261 metadata/knowledge60, baseline437 blobs and knowledge bytes exact, three copied map faults refused. Curated working-source gap independently owned .5.3.

- 2026-10-23 DOC0296: public plan/apply rc=0/forty-first rotation12 retired13 kept; source52706B/Git107ee896/31794B prefix+20912B Git suffix reconstruct0, show/cat-file equal/permanent14-row bytes exact/four copied faults refused. Frozen33296B/headroom21704; own entry follows proof, final runway separately checked. No code change.

- 2026-10-23 TOOLING0005: native workflow driver50189/independent reader0; old make queue10s/probe reaped-15, new make0 during same Cargo holder, direct artifact80 exact, renderer37/streams preserved/Make2, intentional holder101 after release/group absent. One recipe only, Rust/schema357 exact, copied workflow/recipe faults refuse. Compiler-holder and renderer controls are not extra project Rust tests.

- 2026-10-23 TOOLING0004: final-name actual alias/driver55649 fully0 after1547.660s,9 titled pages/relative index, raw1406B/8c5ea1d2/index1400B/a622ee15. Source357/schema47/frozen15 exact; copied artifact faults refuse/walk-rg1890/no checkout root/stale/cache/lock checks pass. Native8 and compiler controls remain separate; no code change.

- 2026-10-23 TOOLING0003: strict xtask lint0/native8/fmt0; actual supported API0/all9 pages/index links, stale probe absent/cache preserved/source357 exact. Tiny real-compiler positive0/broken101, copied parser/input/index faults refuse; artifact walk/rg1890/no checkout prefix/injected refusal. Book695/0 anchors/spelling42/links0, native handoff0. Compiler controls and repeated invocations are separate populations.

- 2026-10-23 TOOLING0002: strict rustdoc9/Clippy5/fmt0, core85+1 and native server293+4/zero fail-filter, actual schema checks0, doctests3+1/all9 groups0; source14 doc-only/12 substitutions/schema47/frozen15/all359 pins exact. Initial restricted101 and native0 recovery retained; parser/source copied controls qualify, native handoff0/book gates0. No product gate change or push.

- 2026-10-23 DOC0295: native68065/public0 after4176.742s; all9 entry pages/21 exact-location warnings (core8/CLI1/server12), source308/schema47/frozen15 exact, raw11688B/a8c28992. Copied parser4/source faults refuse; direct compiler broken1/valid0/scratch removed, not project doctests. No source edits. Native handoff0, eightieth CH rotation34/46 reconstructs95152B losslessly; all14 values unchanged. Book/doc gates and hooks qualify the original baseline; .2.1.2 fixes warnings/examples next.

- 2026-10-23 DEV-TOOLING.1: final strict0/tests2/fmt0, actual alias help0/book0, source10 exact, public failure/signal/root/store controls and fixture cleanup qualify. Book renderer694/0 missing anchors/spelling42/links/README/release census0. Sample0 is a bounded launch observation, not a whole-delay cause. All14 status values unchanged.

## Commit Log

- DEV-TOOLING.4: REASONBRAID-DOC-0298, canonical programme execution/qualification routing; exact commit through Git.

- DEV-TOOLING.3: REASONBRAID-TOOLING-0014, complete documentation CI artifact and gradual migration owners; exact commit through Git.

- DEV-TOOLING.2.3.2.2.2.4: REASONBRAID-TOOLING-0013, fresh complete artifact/search qualification and publication-parent closure; exact commit through Git.

- DEV-TOOLING.2.3.2.2.2.3: REASONBRAID-TOOLING-0012, guarded rendered-target preparation/checks; exact commit through Git.

- DEV-TOOLING.2.3.2.1: REASONBRAID-TOOLING-0008, standalone API landing and ownership asset; exact commit through Git.

- DEV-TOOLING.5.3: REASONBRAID-TOOLING-0007, curated input selects indexed bytes with public source-scope controls; exact commit through Git.

- DEV-TOOLING.5.2: REASONBRAID-TOOLING-0006, staged decision-question rendering and public controls; exact commit through Git.

- DEV-TOOLING.5.1: REASONBRAID-DOC-0296, lossless LIVE_STATUS rotation before retrieval implementation; exact commit through Git.

- DEV-TOOLING.2.3.1: REASONBRAID-TOOLING-0005, standalone direct renderer restored and controlled Cargo queue regression qualified; exact commit through Git.

- DEV-TOOLING.2.2.2: REASONBRAID-TOOLING-0004, final-name complete reference verification and parent closure; exact commit through Git.

- DEV-TOOLING.2.2.1: REASONBRAID-TOOLING-0003, qualified API generator committed with final-name artifact verification pending in .2.2.2; exact commit through Git.

- DEV-TOOLING.2.1.2: REASONBRAID-TOOLING-0002, library documentation and qualified examples; exact commit through Git.

- DEV-TOOLING.2.1.1: REASONBRAID-DOC-0295, qualified original reference baseline and inventory/controls; exact commit through Git.

- DEV-TOOLING.1: REASONBRAID-TOOLING-0001, minimal task tool and first book delegation; exact commit through Git.

## Changelog

- `2026-10-23`: own the authorized adoption after clean R0756 closure.

## Change record — DEV-TOOLING.7.1

- Change record: 2026-12-13 | REASONBRAID-TOOLING-0015 | Delegate opt-in xtask checks to Make
- Behavior: `cargo xtask check` finds the checkout root, invokes `make check`, and preserves output and status. Make owns the verification sequence.
- Limits: Focused xtask tests and a stand-in Make command through the actual Cargo alias. The full workspace gate and browser run remain under the ordinary qualification workflow.
- Documentation: current
- [x] **ROOT CAUSE / SCOPE** — The initial Cargo task runner supported API reference, book and combined docs only. The scheduled opt-in contributor entry had no check dispatch.
- [x] **ADDRESSED / FOCUSED CHECK** — `cargo fmt -p reasonbraid-xtask -- --check`, `cargo clippy --locked -p reasonbraid-xtask --all-targets --all-features -- -D warnings`, and `cargo test --locked -p reasonbraid-xtask --test commands` passed under `scripts/project_env.py`. The command control observed one `make check` from a nested caller, checkout-root dispatch, stdout and stderr, success, failure status 37, and termination status 143. The control refused an extra argument before Make started.
- [x] **NO REGRESSION** — The normal `cargo xtask check` alias invoked a disposable Make stand-in with exactly `check`, the checkout root, and the repository-local Cargo store, then returned its status 37. The existing book command controls passed and the Makefile matched the prior commit.
- [x] **LOCKSTEP** — Update the building annex and CI command reference. Advance to `DEV-TOOLING.7.2` before changing the verification sequence.
- Commit: REASONBRAID-TOOLING-0015 (leaf DEV-TOOLING.7.1).

## Change record — DEV-TOOLING.7.2

- Change record: 2026-12-13 | REASONBRAID-TOOLING-0016 | Run the workspace check sequence through xtask
- Behavior: The Make `check` and `test` targets run the shared xtask sequence. Builds use the local environment launcher and precede the pinned browser runner. Direct xtask invocation returns the first failing stage's status.
- Limits: Controlled command and failure parity on macOS, with the original compiler and browser actions replaced by a recorder. Actual workspace execution is in `DEV-TOOLING.7.2.1`.
- Documentation: current
- [x] **ROOT CAUSE / SCOPE** — Capture both Make targets before migration. One initial PATH-based spy reached the pinned compiler because `project_env.py` prepends its toolchain. Stop that exact process family and record the intended commands through the real environment launcher with disposable stand-ins.
- [x] **ADDRESSED / FOCUSED CHECK** — `cargo fmt -p reasonbraid-xtask -- --check`, `cargo clippy --locked -p reasonbraid-xtask --all-targets --all-features -- -D warnings`, and the two focused xtask command tests passed. The command control checks the exact order, pinned browser's 5,400-second limit, checkout root, streams, refusal of extra arguments and first failure propagation, including signal status.
- [x] **NO REGRESSION** — Compared the real Make and Cargo xtask entry points against the before-change record. `check` issued the same five operations and `test` issued the same last three, with the same repository-local Cargo and temporary paths. A simulated lint failure stopped both after lint. Make returned its ordinary target failure status 2 in both versions, and the direct xtask command returned the failing stage's status 37.
- [x] **LOCKSTEP** — Update the building annex and CI command reference. Schedule the actual workspace run separately after the implementation commit.
- Commit: REASONBRAID-TOOLING-0016 (leaf DEV-TOOLING.7.2).

## Change record — DEV-TOOLING.7.2.1.1

- Change record: 2026-12-13 | REASONBRAID-TOOLING-0017 | Restore strict lint for the paired Codex adapter
- Behavior: The paired Codex adapter passes strict CLI lint. Its authenticated HTTP rejection and terminal attachment and departure checks continue on the same path.
- Limits: Focused CLI and linked stock Codex checks. The actual workspace gate stopped at lint on TOOLING0016 and is due for a clean rerun under `DEV-TOOLING.7.2.1`.
- Documentation: current
- [x] **ROOT CAUSE / SCOPE** — The real `make check` passed formatting on `b84d0c0a0` and returned 2 after Clippy reported an explicit unit expression, two observer method names and the fixed WebSocket rejection type. The four locations predate the workflow migration. The binary and pinned browser stages were not reached.
- [x] **ADDRESSED / FOCUSED CHECK** — Remove the redundant unit, name the methods for observing frames, and expect only the callback's required large HTTP rejection result. `cargo clippy --locked -p reasonbraid-cli --all-targets --all-features -- -D warnings` passed through the local environment. [Tungstenite server callback](https://docs.rs/tungstenite/latest/tungstenite/handshake/server/trait.Callback.html)
- [x] **NO REGRESSION** — `cargo test --locked -p reasonbraid-cli --test mailbox_commands host_connect_installs_a_codex_grant_and_preserves_a_pause` passed. The linked stock control via `python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --linked` restored queued mail and kept the verified exit outside catalog reminder eligibility.
- [x] **LOCKSTEP** — Update the mdBook's verification outcome and retain the separate workspace gate owner.
- Commit: REASONBRAID-TOOLING-0017 (leaf DEV-TOOLING.7.2.1.1).

## Change record — DEV-TOOLING.7.2.1.2

- Change record: 2026-12-13 | REASONBRAID-TOOLING-0018 | Restore mailbox workspace controls
- Behavior: Use current metadata and Codex receipt shapes, retain a live worktree fixture stream, and exercise the Kimi terminal's exact-session reopen under its new launch identity. The changes are to test fixtures.
- Limits: Four repaired controls and one adjacent Codex check passed with the built CLI and synthetic peers. The workspace run remains open, including the node socket closure follow-up.
- Documentation: current
- [x] **ROOT CAUSE / SCOPE** — Both watcher fixtures lacked the metadata endpoint and their summary turns omitted the required turn ID. In the worktree fixture, the metadata route's absence triggered the older-server fallback and the ready-only stream closed immediately, generating repeated body reads. The Kimi stub required the old launch UUID after an observed SIGKILL and refused the launcher-generated replacement.
- [x] **ADDRESSED / FOCUSED CHECK** — `cargo test --locked -p reasonbraid-cli --test mailbox_commands -- codex_mailbox_w kimi_host_terminal_records_its_abrupt_child_exit mailbox_cli_uses_the_callers_ignored_worktree_storage` under `scripts/project_env.py` passed five tests. The first attempt exposed the missing Codex turn IDs after the metadata route was restored; both watcher controls passed with current receipt shapes.
- [x] **NO REGRESSION** — The Codex controls require safe admission and exact receipt correlation via metadata. The caller fixture confirms one identity check, a metadata-only listener check and exactly two command body reads, then awaits release of fixture listener ownership. The Kimi control verifies the original launch ID and SIGKILL, binds the observed replacement UUID to the same session's child record and requires actual child departure when the launcher exits first.
- [x] **LOCKSTEP** — Update the building annex and resume pointer. Retain the separate node investigation in `DEV-TOOLING.7.2.1.3` and the complete rerun in `DEV-TOOLING.7.2.1`.
- Commit: REASONBRAID-TOOLING-0018 (leaf DEV-TOOLING.7.2.1.2).

## Change record — DEV-TOOLING.7.2.1.3

- Change record: 2026-12-13 | REASONBRAID-TOOLING-0019 | Give the node cleanup control a separate EOF deadline
- Behavior: The source-launch fixture still verifies the actual failed command holds both original socket peers before cleanup. It sets a one-second bound for the distinct post-cleanup EOF check before dropping that command.
- Limits: Fixture-only change, measured under the two-thread macOS control group. The complete workspace verification remains open.
- Documentation: current
- [x] **ROOT CAUSE / SCOPE** — The unchanged control failed in the workspace run and the exact 50-test host-admission control group, though both process tests passed in isolation. Four measured repeat runs exceeded the fixture's reused 30 ms read timeout and both peers reached EOF in 38–61 ms after drop. The first attempted fix set the timeout after dropping the command and received `EINVAL`. A local anonymous socket-pair check confirmed the socket option succeeds while the other endpoint is held and fails after peer closure on this host.
- [x] **ADDRESSED / FOCUSED CHECK** — `cargo fmt -p reasonbraid-node -- --check` and `cargo test --locked -p reasonbraid-node --lib node::host_admission::control::` under `scripts/project_env.py` passed with two test threads. The group passed 48 tests with two existing ignored and no failures.
- [x] **NO REGRESSION** — Still require `NotFound` and no child, both actual sockets held while the original command remains owned, and EOF on both only after the explicit cleanup. The companion native stdio and descriptor isolation control passed. The previous failed worktree test's exact listener also released ownership via its ordinary stop command.
- [x] **SCOPED SOURCE REVIEW** — The initial commit hook named the fixture as the only changed guest-action premise. Reviewed the exact staged Rust change against the prior review and confirmed the two review instruments and all other Node sources matched. Advance only the guest-action marker in `.doctrine/source_reviews.toml`. The two mailbox reviews and their scope stay at their existing marker. This records the static fixture review.
- [x] **LOCKSTEP** — Update the building annex and resume pointer. Retain the complete workspace rerun in `DEV-TOOLING.7.2.1`.
- Commit: REASONBRAID-TOOLING-0019 (leaf DEV-TOOLING.7.2.1.3).

## Change record — DEV-TOOLING.7.2.1.4

- Change record: 2026-12-13 | REASONBRAID-TOOLING-0020 | Bound guest stdio closure checks
- Behavior: The fixed child fixture awaits EOF on the original nonblocking reply pipe for up to one second after consuming the child and its exact reply. The failed guest launch fixture configures a distinct one-second EOF check before dropping its original builder.
- Limits: Fixture-only changes checked in the focused host-admission group with three threads. The complete workspace run still needs a clean rerun.
- Documentation: current
- [x] **ROOT CAUSE / SCOPE** — The pinned workspace run caught the source reply-pipe test expecting immediate EOF. The unchanged three-thread host-admission group reproduced that and a 20 ms post-cleanup expiry in the failed guest launch test. The measured run observed actual reply-pipe EOF after 51 ms and actual failed-launch control-socket EOF after 59 ms.
- [x] **ADDRESSED / FOCUSED CHECK** — `cargo fmt -p reasonbraid-node -- --check` and `cargo test --locked -p reasonbraid-node --lib node::host_admission::` with `RUST_TEST_THREADS=3` under `scripts/project_env.py` passed. The focused run finished with 112 passed and two existing ignored after removing temporary timing diagnostics.
- [x] **NO REGRESSION** — Still consume the exact child status and reply, and require actual pipe EOF. The failed-launch control still requires `NotFound`, no child, both owned resources holding before cleanup, socket EOF after builder drop and `BrokenPipe` after the retained reader closes.
- [x] **SCOPED SOURCE REVIEW** — Compare the two test-only diffs against the TOOLING0019 review, with the other node sources and review instruments equal. Advance the guest-action marker only. Existing mailbox markers remain in force.
- [x] **LOCKSTEP** — Update the building annex and resume pointer. Retain the complete workspace rerun in `DEV-TOOLING.7.2.1`.
- Commit: REASONBRAID-TOOLING-0020 (leaf DEV-TOOLING.7.2.1.4).

## Change record — DEV-TOOLING.7.2.1

- Change record: 2026-12-13 | REASONBRAID-TOOLING-0021 | Verify the migrated workspace check
- Behavior: The normal `make check` target ran the full migrated sequence on clean `700e67c5a`. Formatting, strict lint and both locked builds passed before the pinned browser and workspace tests.
- Limits: This local macOS workspace run used two test threads, one Cargo build worker and an unset `DATABASE_URL`. The pre-push checkpoint, PostgreSQL run and remote CI remain separate.
- Documentation: current
- [x] **ROOT CAUSE / SCOPE** — The migration initially established command, environment and failure parity with stand-ins. Its live qualification exposed the paired Codex lint and the mailbox and node control failures. The owning child records preserve each reproduction and fix.
- [x] **ADDRESSED / FOCUSED CHECK** — `env -u DATABASE_URL CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=2 make check` exited zero on `700e67c5a`. All 132 test summaries were consumed, reporting 2,338 passes, zero failures and 223 ignored. The normal runner completed with the pinned browser.
- [x] **NO REGRESSION** — All 44 CLI mailbox tests and all 373 enabled node library tests, including the guest stdio closure controls, passed in the full workspace run. Both the 20 browser round-trip tests and seven console browser tests passed. The worktree remained clean and no fixture listener remained from this run.
- [x] **LOCKSTEP** — Record the workspace outcome in the building annex, close the tooling frontier and leave the resume pointer at the next peer task. No release or source publication occurred.
- Commit: REASONBRAID-TOOLING-0021 (leaf DEV-TOOLING.7.2.1).
