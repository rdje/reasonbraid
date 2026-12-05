# GENERATED-ARTIFACTS: Source-only version control

## Metadata

- Tree ID: `GENERATED-ARTIFACTS`
- Status: `active`
- Roadmap lane: ROADMAP §19 verification and §24 contributor workflow
- Created: `2026-11-18`
- Owner: repo-local engineering; director instruction 2026-11-18

## Goal

Keep authored sources, recipes, required source inputs and canonical documentation
in Git. Generate outputs only in ignored repository-derived storage on this
repository's volume. The director's rule supersedes older snapshot/proof rules.

## Task Tree

- ID: `GENERATED-ARTIFACTS.1`
  Status: `done`.
  Goal: adopt the canonical policy, remove tracked derived documentation views,
    repair their producers and commit checks, and enforce declared artifact
    destinations against the complete index including forced additions.
  Acceptance: regenerate local views from staged sources; missing or forced-added
    outputs cannot enter Git; authored documentation remains reviewable; focused
    producer and gate controls pass through normal hooks.
  Diagnosis: clean ced826da/main, 174 commits ahead of upstream, 2,710 tracked
    paths. Pre-commit explicitly regenerates and stages KNOWLEDGE_MAP.md;
    build_change_views.check_staged requires a staged derived recent-changes
    page. build_book_pages derives contents/index. These contradict the new rule.

- ID: `GENERATED-ARTIFACTS.2`
  Status: `done`
  Goal: migrate generated JSON Schema goldens/catalogues and all compile-time,
    runtime, documentation and independent-client consumers to source-driven
    generation; retain required historical wire inputs and verify cold rebuild.
  Priority: P1 before product work or publication.
  Diagnosis: threads.rs write_command_schemas, node_channel.rs
    write_node_channel_schemas and core envelope/work writers regenerate tracked
    schemas; include_str consumers prevent simply deleting their local copies.

- ID: `GENERATED-ARTIFACTS.2.1`
  Status: `done`
  Goal: migrate the two current core envelope schema outputs to ignored local
    generation and remove compile-time golden dependencies. Preserve wire types,
    useful authority/fixture/schema checks and byte-identical current exports.
    Reconcile ROADMAP §19.1 in a source-only departure record before edits.
  Acceptance: cold core envelope tests and explicit export pass without tracked
    current output files; exported schemas match the retained pre-change bytes.
  Priority: next after the clean cleanup commit; no historical/frozen migration.

- ID: `GENERATED-ARTIFACTS.2.2`
  Status: `done`
  Goal: migrate server command-body/catalogue and read-schema outputs/consumers,
    preserving operation coverage, client paths and explicit export recipes.
    Replace generated-file equality with authored vocabulary/requiredness and
    route checks; share the runtime-root export helper between the two server
    writers. Preserve baseline bytes locally and compare explicit cold exports.
  Acceptance: focused command/read schema and description controls plus cold
    generation pass, with generated destinations ignored and untracked.

- ID: `GENERATED-ARTIFACTS.2.3`
  Status: `done`
  Goal: migrate current channel-message/work-payload generation and consumers
    while retaining meaningful wire/description/compatibility controls.
    Preserve the full server writer and lightweight core work writer; move the
    latter's schema-boundary assertions into an ordinary source-driven test.
    Retain server checks against frozen historical contracts until .2.4 migrates
    their source recipes; cold current exports must not depend on one another.
  Acceptance: focused current-channel controls and exact export comparison pass;
    historical contracts remain owned by2.4 with no implied replay qualification.

- ID: `GENERATED-ARTIFACTS.2.4`
  Status: `done`
  Goal: recover source-driven recipes for frozen historical envelope/channel
    schemas, preserve unique required inputs and verify exact replay before
    removing tracking. Disclose any unavailable historical replay honestly.
  Acceptance: each removed historical output has an authored source/recipe and
    an actual replay result or a specific unresolved blocker; no fabricated data.

- ID: `GENERATED-ARTIFACTS.2.4.1`
  Status: `done`
  Goal: recover the authored pre-extension command-envelope source, provide a
    source-driven 0.4 schema recipe and strict legacy-input controls, then untrack
    its generated publication only after exact cold replay succeeds.
  Diagnosis: 8770788a freezes the 0.4 output when adding 0.5 extensions; the
    preceding envelope source remains available. Current schema minus only the
    extensions property/definition equals the frozen JSON value, a read-only
    diagnostic rather than historical replay proof. Preserve the original authored
    envelope/context declarations, independent of the current envelope's fields.
  Acceptance: no generated historical JSON needed to compile/run its focused
    controls; native export exactly reproduces retained 0.4 bytes; paths ignored
    and untracked; authored inputs/recipes and documented limits remain durable.
  Priority: first bounded historical slice after the clean .2.3 commit.

- ID: `GENERATED-ARTIFACTS.2.4.2`
  Status: `done`
  Goal: recover and preserve authored channel 7 message/payload contract sources,
    migrate their consumers and verify exact replay before removing outputs.
    Extend the test-only server writer for checked relative subdirectories,
    preserving existing simple destinations and adding focused invalid-path
    controls. Share the pure preserved-source profile with node_channel and
    node_enrollment integration consumers; cold-compile those targets without
    historical JSON. Live PG/window execution remains deferred to6. Keep original
    publication bytes locally for exact comparison.
  Acceptance: cold focused compatibility/publication controls and exact replay
    pass without tracked channel 7 JSON; any missing source has an explicit owner.

- ID: `GENERATED-ARTIFACTS.2.4.3`
  Status: `done`
  Goal: recover channel 6 sources, migrate historical comparisons and verify exact
    replay before untracking its sixteen generated outputs.
    Compare primary6/7 declarations before choosing shared archived sources.
    Their twenty message/nested declarations differ only in the enrollment
    version-field description; preserve that original authored text and the
    original6 work-item description while reusing the archived field models
    and the existing legacy core report contract. Correct existing chapter
    wording about version/strictness against the already owned response
    exceptions without changing schemas or protocol behavior.
  Acceptance: authored historical sources and focused cold/replay checks pass;
    preserve the strict vocabulary and actual historical description differences.

- ID: `GENERATED-ARTIFACTS.2.4.4`
  Status: `done`
  Goal: recover channel 5 sources, migrate its historical comparisons and verify
    exact replay before untracking the fourteen remaining historical outputs.
    Preserve the original pre-extension enrollment declaration from 8770788a;
    reuse archived unchanged message fields with an explicit source recipe
    removing only the later extensions/served-range additions. Channel5 never
    published work payload schemas; do not invent historical outputs.
  Acceptance: source-driven cold controls and exact replay pass; explicitly own
    any unavailable historical source/replay without recreating old proof output.

- ID: `GENERATED-ARTIFACTS.2.5`
  Status: `done`
  Goal: integrate schema export recipes, cold-checkout builds, client docs and
    CI artifact distribution so external implementers can obtain contracts.
    Add one serial, locked Make export recipe for all current/historical
    contracts; run it in the Rust workflow and upload only schema destinations.
    Verify this recipe with all previously generated files absent. Keep actual
    Linux/upload qualification deferred to the coordinated publication under6.
  Acceptance: focused build/export/publication controls pass without tracked
    generated schemas. Final broad verification remains separately owned by6.

- ID: `GENERATED-ARTIFACTS.2.6`
  Status: `done`
  Goal: align enrollment/rotation response-schema strictness with the actual
    node readers and ADR-036, after the exact-byte source-only migration.
  Diagnosis: server NodeEnrollResponse and RotateResponse derive Serialize and
    JsonSchema without deny_unknown_fields; their current and frozen7 JSON
    schemas omit additionalProperties and therefore allow extra properties.
    The node RotateResponse reader in src/channel.rs denies unknown fields,
    whereas enroll/enroll_with_facts return serde_json::Value and accept extra
    properties. The book's blanket strict-message guidance does not expose either
    the rotation schema/reader mismatch or the permissive enrollment response.
  Reproduction: generate enroll-response/rotate-response schemas, inspect the
    missing additionalProperties restriction, and submit a planted field to each actual
    node response path. No receiving boundary has been weakened by source-only storage.
  Priority: P2 after .2.5 and the source-fingerprint repair .3, before final
    verification .6; own the compatibility
    adjudication, implementation and accurate book description, preserving
    historical contracts and the explicit version policy.
  Scope: enforce ADR-036's already-required strict core for current channel8
    without changing any core field, serialized server body, version or served
    window. Preserve frozen5/6/7 publications exactly. Keep enrollment APIs
    returning their original generic JSON value after typed raw-body validation;
    retain extension semantics and existing redirect/server/transport errors.
    Review the sole allowed current-vs-frozen7 schema difference for these two
    responses explicitly; do not normalize away any other schema difference.
    Channel/node source changes require scoped authored guest static review.
  Reproduced: new actual HTTP controls compile with one worker; sandboxed
    listeners refuse before behavior. The authorized loopback run returns101
    with2 pass/2 fail: existing rotation rejects the planted core field, valid
    enrollment JSON preserves its shape, while enrollment accepts forged_authority
    and collapses duplicate node_id. Validate original raw response bytes before
    generic JSON parsing so a duplicate cannot disappear. Logs stay ignored at
    target/channel-response-strictness-y5hg5erz/. Four existing warnings remain6.1.
  Acceptance: focused schema/reader controls demonstrate the intended contract
    and refuse a planted field; current schema guidance is accurate, and any
    compatibility change follows ADR-036 rather than silently changing history.

- ID: `GENERATED-ARTIFACTS.1.1`
  Status: `done`
  Goal: preserve the portable spine's optional book dependency, carry the source-only
    policy/checker in scaffold updates, register index enforcement in the universal
    gate, and select artifact controls on future hook-helper-only edits.
  Diagnosis: after clean 2b264a60, NEUTRAL does not carry build_book_pages.py,
    while the neutral driver now unconditionally invokes it; the minimal gate
    fixture demonstrated the missing-producer failure during1. Also
    check_script_controls.asked filters staged paths to scripts/, so a future
    .githooks/check_generated_artifacts.py-only edit would ask no guard controls.
  Acceptance: a bookless generic spine still runs its gates; a present broken
    producer fails closed; scaffold carries every new registered dependency;
    helper-only edits select the real-Git artifact controls; normal hooks pass.

- ID: `GENERATED-ARTIFACTS.3`
  Status: `done`
  Goal: classify tracked proof archives, captures, result JSON, patches and source
    fingerprint snapshots by producer and consumers; remove output tracking,
    preserve authored generators and unique inputs, and repair retrieval recipes.
    The guest-action premise snapshot includes crates/reasonbraid-node/src/channel.rs; its gate
    currently demands a regenerated manifest after that reader changes. Repair
    this producer/enforcer before .2.6, rather than committing a new snapshot.
  Priority: P1 immediately after schema migration; before product work/publication.
  Limits: docs/tasks/artifacts contains authored scripts and canonical narrative
    records too. Directory names or extensions alone do not authorize deletion.

- ID: `GENERATED-ARTIFACTS.3.1`
  Status: `done`
  Goal: replace the three generated source-fingerprint records with authored
    scoped review metadata and comparisons derived from versioned sources.
    Preserve source/namespace/import/identity checks and static-only limits;
    retain original snapshots locally, regenerate diagnostic reports only in
    ignored storage, and verify changed/added/removed sources still fail without
    an explicit task-owned review. Missing historical source must fail closed.
  Acceptance: real-Git focused controls cover staged/new and committed reviews,
    unchanged-source success, source/namespace drift and unavailable provenance;
    old outputs are unnecessary to run the gates and never staged again.
  Priority: first3 leaf, prerequisite of the covered node-reader repair2.6.

- ID: `GENERATED-ARTIFACTS.3.1.1`
  Status: `done`
  Goal: migrate the static guest-action premise gate to authored review-unit
    metadata and source comparisons derived from the Git revision introducing
    that metadata. Preserve its complete source/import/profile checks and
    explicit staged-review requirement; keep the shared helper outside the
    workers' Python search namespace. Remove the guest snapshot input/tracking
    only after focused source-drift/provenance controls pass.
  Acceptance: cold gate needs no guest JSON; real-Git controls reject unreviewed
    staged/unstaged changes, missing/shallow provenance and review reuse, while
    a new task-owned review admits only its exact indexed sources.

- ID: `GENERATED-ARTIFACTS.3.1.2`
  Status: `done`
  Goal: migrate both mailbox static gates to authored review metadata and Git
    source comparisons without changing their runtime source-custody contracts.
    Preserve separate preparation/consumer closures and namespace review.
  Acceptance: existing import/namespace controls plus real source-review controls
    pass; needed metadata is committed before the build-consumer migration.
  Diagnosis: neither static checker is in either runtime import closure. Both
    maps have317 namespace entries and107/50 source files, so this static-only
    migration can preserve their exact runtime inputs and existing JSON bytes.

- ID: `GENERATED-ARTIFACTS.3.1.3`
  Status: `done`
  Goal: replace both node compile-time JSON includes with ignored build-time
    generation from the explicitly reviewed mailbox sources, preserving every
    original physical file/hash/namespace/fixed-constructor guard. Verify cold
    compilation and focused actual custody/falsifier controls, then untrack both
    remaining generated snapshots. Do not automatically bless unreviewed inputs.
  Diagnosis: sources/files.rs embeds both JSON maps as fixed runtime contracts;
    simply deleting them or replacing only their static checks would break cold
    builds or weaken source custody. build.rs currently declares migrations only.
  Acceptance: generated snapshots unnecessary in Git, reproducible build recipe
    passes with both files absent, and changed/unreviewed source still refuses.

- ID: `GENERATED-ARTIFACTS.3.2`
  Status: `done`
  Goal: classify remaining tracked proof/capture/report artifacts by actual
    producers and consumers, preserve authored tools and unique source inputs,
    untrack only confirmed outputs and repair their workflows/retrieval claims.
  Acceptance: documented regeneration recipes or explicit unavailable historical
    replay for removed outputs; authored work/source data preserved; no bulk proof
    outputs committed. Decompose by producer where necessary.

- ID: `GENERATED-ARTIFACTS.3.2.1`
  Status: `done`
  Goal: replace the frozen profiles-worker fingerprint bank with a source-driven
    recipe. Recover its459 authored inputs from the named historical implementation
    and regenerate its47 schema inputs using the already verified current/frozen
    source profiles; retain the authored executed worker driver unchanged.
  Diagnosis: all506 records match05caca30. The complete input set is all historical
    crates/migrations entries plus ten explicit build/runner inputs.47 records
    describe generated schemas, not authored sources; all47 match today's generated
    core/command/read/channel5/channel6 outputs exactly. Merely hashing historical
    Git output blobs would become broken retrieval after filtering, not regeneration.
  Acceptance: with the tracked bank absent, cold schema export plus the recipe
    reproduces its complete bytes; focused controls refuse missing/extra outputs
    and source drift. Document actual limits and preserve the driver. Native
    historical PG execution is not implied by inventory reconstruction.

- ID: `GENERATED-ARTIFACTS.3.2.2`
  Status: `done`
  Goal: migrate the two administrative/admission census reports, preserving
    authored judgements, reconstructing measured fields from sources and repairing
    every canonical retrieval instruction before untracking their JSON outputs.
  Acceptance: focused producer/consumer controls and exact reconstruction where
    available; any missing historical replay is explicit and owned.

- ID: `GENERATED-ARTIFACTS.3.2.2.1`
  Status: `done`
  Goal: replace the historical administrative writer JSON report with a source
    recipe for its complete operation/writer/route populations. Keep its authored
    qualification and guard judgements in their canonical decision record.
  Diagnosis: no runtime/code reader names this report; canonical documentation
    links it. A read-only prototype derives exactly the same17 kinds,15 source/
    writer pairs and16 route keys from the frozen authored source, without the
    generated report. Existing API parser supplies potential call reach only.
  Acceptance: old report absent; actual source-derived populations equal their
    preserved original projections, with meaningful fixture refusals; canonical
    judgement/limits and all live retrieval references remain accurate. No exact
    re-export of the old mixed editorial JSON format or native replay is implied.

- ID: `GENERATED-ARTIFACTS.3.2.2.2`
  Status: `done`
  Goal: regenerate the admission predicate comparison from original/corrected
    authored instruments and the named source; preserve editorial limits and
    repair current retrieval without relying on stored report blobs or patches.
  Acceptance: actual original/corrected source populations and differences
    reproduce, focused controls pass and report/patch provenance limits are honest.

- ID: `GENERATED-ARTIFACTS.3.2.3`
  Status: `done`
  Goal: migrate the23 tracked historical diff/recovery patches by producer family,
    preserving unique authored test sources and source-driven replay recipes.
    Decompose by actual producer before editing; do not rename or encode patches.
  Acceptance: no generated patch input remains tracked; each reconstruction or
    historical replay gap is explicit, authored work survives and consumers work.

- ID: `GENERATED-ARTIFACTS.3.2.3.1`
  Status: `done`
  Goal: regenerate the admission baseline patch from the original authored test
    source plus the original twelve selected helper/test methods preserved in
    repaired authored source. Keep patch/diff/source-image outputs ignored.
    Verify exact5045-byte regeneration, standalone apply/reverse mechanics and
    the original Python baseline/control outcomes; preserve full native logs.
  Diagnosis: all original added class source bytes exist unchanged at R0740.
    A read-only source prototype reconstructs the complete published patch
    exactly, including native Git headers and the documented two blank-context
    space normalizations; no patch bytes serve as source recipe input.
  Acceptance: cold export works with stored patch absent, exact source/diff
    identities and meaningful refusal controls pass, native original21/OK and
    added32/20-failures/1-error outcomes are consumed, and retrieval docs are current.

- ID: `GENERATED-ARTIFACTS.3.2.3.2`
  Status: `done`
  Goal: migrate the nine recruitment baseline patches by their authored source
    recipes, splitting each producer before edits and preserving unique inputs.
  Acceptance: source-driven cold generation/mechanics pass per removed patch;
    legacy consumer/retrieval repairs and native replay limits are explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.1`
  Status: `done`
  Goal: thread identity: Recover the authored R0730 core and reverse exactly five checked-spelling uses; reproduce the complete published diff and both core identities, verify standalone mechanics and repair retrieval docs.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.2`
  Status: `done`
  Goal: close guard: Recover the close-guard authored experiment sources and regenerate its profiles diff; preserve guard-before-call lock witness semantics.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.3`
  Status: `done`
  Goal: direction revocation: Recover the remote-join revocation authored controls and regenerate its profiles diff; preserve both public-writer order questions.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.4`
  Status: `done`
  Goal: open admission: Recover the open invitation-source revocation authored fixture and profiles registration; regenerate its multi-file patch and repair consumers.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.5`
  Status: `done`
  Goal: directory clock: Recover the finite directory-consent clock authored fixture and registration; regenerate its patch with the same selected source image.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.6`
  Status: `done`
  Goal: selected direction: Recover the selected foreign-offer direction authored fixture and registration; regenerate its exact experiment patch.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.7`
  Status: `done`
  Goal: open role retirement: Recover the trusted-grant role-retirement open experiment source and registration; regenerate its patch without private dependency assumptions.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.8`
  Status: `done`
  Goal: actor cap: Recover the cross-tenant global actor-cap authored controls and registration; regenerate the exact baseline patch.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.2.9`
  Status: `done`
  Goal: close role retirement: Recover the cross-tenant close-principal retirement authored controls and registration; regenerate the exact baseline patch.
  Acceptance: cold source-driven generation and focused mechanics pass with the
    old patch absent; authored inputs survive, live consumers/docs are repaired
    and native product/PostgreSQL replay limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.3`
  Status: `done`
  Goal: migrate the ten administrative baseline patches by their authored source
    and promotion recipes, splitting producer/consumer closures before edits.
  Acceptance: generated patches are untracked, authored sources survive, active
    consumers no longer fetch patch blobs and focused reconstruction passes.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.1`
  Status: `done`
  Goal: foreign administrator role retirement: Recover the four original R0737 retirement-suite controls from authored repaired source, untrack their diff and repair canonical retrieval. Also fix the stale general README paragraph still instructing retrieval of all retired recruitment patches.
  Diagnosis: producer README still says to retrieve every historical recruitment
    patch before switching bases, although all nine outputs are now untracked.
    A fresh-clone reader following that paragraph gets a missing-file workflow.
    Priority P1/current first administrative slice; replace it with recipe-owned
    source/mechanics instructions and the explicit native replay boundary.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.2`
  Status: `done`
  Goal: post-commit settlement: Recover the R0741 appended settlement experiment from authored sources and preserve its distinct old lifetime question without relabeling a generated patch.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.3`
  Status: `done`
  Goal: revocation and breaker: Recover the combined R0744 revoke/breaker original controls and their true source/module closure; regenerate the exact administrative-effects diff.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.4`
  Status: `done`
  Goal: seven-kind node premise: Recover the R0747 broad seven-kind administrative source premise and repair every current consumer of its patch, including adjudication_baseline and both prune_baseline_setup variants; split further by actual consumer dependencies before edits if needed.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.4.1`
  Status: `done`
  Goal: Reconstruct the original seven-kind R0747 test program from shared authored R0748 helpers and unique original combined-program inputs. Keep the archive until its consumers migrate.
  Acceptance: exact 1056-line source and raw/published diff recovery with archive absent; six standalone source/extent states; focused population/source guards; source-only limits and next consumers documented.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.4.2`
  Status: `done`
  Goal: Replace both prune setup variants' reads of the broad-node archive with the source recipe. Exercise their actual original-source/projection preparation without historical proof payloads or production mutation.
  Acceptance: both consumers use regenerated original source; their restored verifier consumes the truthful six-state source receipt; pure projection preserves the adjacent adjudication lexer contract; focused cold projection/source identities pass; historical full-run prerequisites remain explicit and separately owned.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.4.3`
  Status: `done`
  Goal: Replace adjudication_baseline's broad-node archive retrieval with source regeneration and exercise the adjudication-only projection from a fresh current-source destination.
  Acceptance: no old archive read; sealer validates/pins the six-state original-source receipt and source closure; actual source/projection identities and four-case population pass; no historical PostgreSQL claim or tracked-output creation.
  Defect: P2 owned here — canonical adjudication_baseline.py with no arguments consumes1 and raises IndexError at sys.argv[1], obscuring valid usage. Reproduced before implementation; fix parser/refusal and cover it with the source-only entry point.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.4.4`
  Status: `done`
  Goal: Remove tracking of the broad-node generated patch after all three current readers migrate, and close the producer/consumer ownership closure.
  Acceptance: archive physically absent during actual recipe and consumer preparation; focused checks pass; current instructions/ignore rules and resume pointer advance together.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.5`
  Status: `done`
  Goal: node revocation: Recover the narrower R0749 node-revocation original experiment and preserve its distinction from the broad node premise and the later repaired ordinary fixture.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.6`
  Status: `done`
  Goal: quarantine: Recover the R0750 quarantine experiment and replace its active stored-patch retrieval workflow; preserve original synthetic-work/provider limits.
  Defect: P1 resolved here — first cold recipe/mechanics exit0 but exact comparison refuses1: Git adds a25B new-file index header omitted by the historical publisher. Source payload is exact; failure retained at target/quarantine-migration-a4mxcjr_/native.json. Guarded historical formatting and final exact/default-driver checks pass, detailed below.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.7`
  Status: `done`
  Goal: plain replay: Recover DOC0288 plain replay original inputs and repair plain_replay_source_identity; qualify source identities without broadening historical runtime.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.8`
  Status: `done`
  Goal: possible duplicate replay: Recover DOC0293 duplicate replay original inputs and repair duplicate_replay_source_identity with current source recipes.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9`
  Status: `done`
  Goal: prune: Recover DOC0299 prune source/registration and the setup, identity, repair and adjacent preparation/freeze consumers: prune_baseline_setup/from_git, prune_source_identity, prune_repair_prepare, prune_adjacent_prepare/freezer and its manifest verifier. Split actual closure before edits if necessary.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9.1`
  Status: `done`
  Goal: Recover the original DOC0299 authored prune prefix and its historical difflib header shape from R0757. Retain the archive until readers and writers migrate.
  Acceptance: archive-absent exact source/raw/published reconstruction and six complete source/extent states; focused source/format controls; current usage and limits recorded.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9.2`
  Status: `done`
  Goal: Replace prune_source_identity's historical generated-blob dependency with regenerated controls while preserving its narrow original/repaired source contract and eight faults; migrate its JSON/six-state signoff consumer in the same leaf.
  Acceptance: explicit named-Git-pair mode passes with archive absent, current-checkout scope remains narrow, failure receipts remain unqualified, no new native-runtime claim.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9.3`
  Status: `done`
  Goal: Route both prune setup variants' generated patch and expected-result output to ignored target storage; exercise the actual archive writer through source-only preparation and preserve its exact source/projection contract.
  Acceptance: both current entry points reproduce the exact archive/module without source-path outputs, output paths are relative/fresh, historical full-run prerequisites and deferred oracle-input classification remain explicit.
  Defect: P1 resolved here — both legacy initializers wrote their generated patch and result map beneath docs/tasks/artifacts; the shared actual writer now guards fresh target-only destinations.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9.4`
  Status: `done`
  Goal: Replace prune_repair_prepare's specific prune-archive blob retrieval with source reconstruction and provide focused current preparation without unavailable old native evidence.
  Acceptance: actual archive/source preparation passes with old patch absent; fresh full-bank/native prerequisites remain explicit and separately owned; no fabricated historical result or source-path output.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9.5`
  Status: `done`
  Goal: Migrate the adjacent preparation/freezer prune-archive custody entries and generated manifest destination/verification to source reconstruction and ignored storage while retaining the qualified population boundary; split into source preparation then freeze/verifier leaves.
  Acceptance: focused archive-entry/source preparation and negative custody controls pass without old patch; full eleven-suite replay and other historical-input restoration remain honestly deferred.
  Defect: P1 resolved by .9.5.2 — adjacent freeze wrote its generated expected-result manifest under the tracked source directory; the writer now requires fresh target destinations and its verifier follows bank custody.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9.5.1`
  Status: `done`
  Goal: Replace prune_adjacent_prepare's generic-loop retrieval of the specific prune blob with regenerated archive custody and expose its actual current source-only preparation.
  Acceptance: archive-absent actual source preparation and custody controls pass; full source519/history20/prior220/native prerequisites remain explicit and strict.
  Defect: P1 resolved here — the original five-consumer list missed this generic-loop prune read. Direct interface inspection while preparing .9.5 shows the loop retrieves and pins all20 Git patch blobs, including prune. Other nineteen historical-source restoration remains .3.2.5/.4.1.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9.5.2`
  Status: `done`
  Goal: Migrate prune_adjacent_freeze's regenerated archive custody and manifest writer plus prune_adjacent_verify's source-directory manifest assumption; provide scoped current preparation without inventing old native outcomes.
  Acceptance: real ignored manifest writer/source custody and damaged-receipt controls pass, verifier follows current bank manifest path, existing population/native closure requirements stay strict and old banks remain immutable.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.9.6`
  Status: `done`
  Goal: Untrack/ignore the prune patch after setup, identity, repair and adjacent preparation/freeze consumers and the manifest verifier migrate, and close its producer/consumer ownership closure.
  Acceptance: permanent archive absence through actual maintained source-only entry points; current docs/ignore rules and parent/frontier agree; no unavailable historical replay claim.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10`
  Status: `done`
  Goal: adjudication: Recover DOC0305 source/registration and migrate baseline/sealer, repair preparation/PG, replay controls and adjacent/reference archive custody; preserve authored experiment/oracle inputs and honest native limits. Split actual closure before edits if necessary.
  Acceptance: exact source-driven cold regeneration/mechanics with stored diff
    absent; unique authored inputs preserved, active consumers no longer read
    generated patch blobs, affected controls pass and native replay limits remain
    explicit in current book/canonical instructions.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10.1`
  Status: `done`
  Goal: Recover the unchanged629-line R0759 adjudication prefix against DOC0304 and reproduce the original seven-character Git index headers. Retain the archive until consumers migrate.
  Acceptance: archive-absent exact raw/published bytes and complete six-state source mechanics; focused boundary/header controls and current usage/limits.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10.2`
  Status: `done`
  Goal: Route adjudication_baseline's actual patch writer and all baseline/sealer archive readers through fresh ignored custody; exercise writing through source-only projection without old native banks.
  Acceptance: actual CLI reproduces original patch/module with archive absent; archive path/pin guards and existing source/mechanics checks remain strict; full replay prerequisites remain honest.
  Defect: P1 resolved here — baseline prepare wrote the generated patch beneath docs; the actual shared writer now uses fresh target custody and native stages/sealer verify the bank archive path.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10.3`
  Status: `done`
  Goal: Regenerate repair preparation's original archive/payload and migrate the repair PG worker to checked bank archive custody; add current archive-only preparation while retaining all native prerequisite guards and collector equivalence.
  Acceptance: actual source-only preparation/worker preflight and negative custody controls pass without old patch; no PG launch or unavailable old-bank replay claim; CLI usage refuses cleanly.
  Defect: P2 resolved — native no-argument dispatch reproduced IndexError/exit1; argparse now returns usage/exit2 for missing, unknown or conflicting modes.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10.3.1`
  Status: `done`
  Goal: Replace repair preparation's specific archive/source-path dependency with source reconstruction and stable ignored archive custody; expose current source-only capture while retaining original native prerequisites.
  Acceptance: actual archive-absent source CLI/materialization and damaged-custody controls pass; the other21 archives,520 named inputs and qualified original-bank/raw prerequisites stay explicit and strict.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10.3.2`
  Status: `done`
  Goal: Migrate repair PG archive reads to checked bank custody, preserve the copied collector contract through an explicit narrow archive-guard bridge, and handle worker usage/source-only preflight without launching PG.
  Acceptance: reproduce current bad-usage failure, validate actual named collector-source pair and faults, archive-only actual CLI passes with old archive absent, no full seal/PG claim and all native prerequisites retained.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10.4`
  Status: `done`
  Goal: Replace adjudication_replay_controls' fixed stored archive with regenerated original source and expose scoped current copied replay controls while preserving its post-native prerequisite boundary.
  Acceptance: actual current source/control mode preserves positive plus wrong-order/missing-module/malformed-hunk refusals and original source identities; no fresh native PG claim.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10.5`
  Status: `done`
  Goal: Migrate adjudication_adjacent_prepare and adjudication_reference_prepare specific adjudication-archive verification in their generic Git/source loops to regenerated target custody and expose scoped source preparation.
  Acceptance: source-only actual entry and checked bank metadata controls pass without old archive; other21 historical archives/native/reference prerequisites remain explicit and strict.

- ID: `GENERATED-ARTIFACTS.3.2.3.3.10.6`
  Status: `done`
  Goal: Remove/ignore the adjudication archive after its specific producer/readers migrate and close the administrative archive family.
  Acceptance: permanently absent artifact through maintained scoped entry points, authored controls preserved and current book/canonical/index/resume alignment; other historical restoration remains explicitly owned.

- ID: `GENERATED-ARTIFACTS.3.2.3.4`
  Status: `done`
  Goal: regenerate the historical prune-window baseline from authored source,
    preserving its overflow/unsupported controls and fixing its consumers.
  Acceptance: cold exact source/diff reconstruction and focused mechanics pass;
    original native replay scope and any unavailable input remain honest.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.1`
  Status: `done`
  Goal: Recover the original seven-case prune-window module and registration from authored R0758 source; reproduce executed/published patch forms with exact guarded framing and six complete source states.
  Acceptance: actual archive-absent source CLI and focused source/framing faults pass; original seven requests/recovery/assertions survive and no Rust/PG replay is claimed.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.2`
  Status: `done`
  Goal: Migrate checkpoint seal/restore archive custody to regenerated target paths and expose current source/mechanics preparation while preserving full native bank prerequisites.
  Defect: P2 resolved — actual missing-command invocation reproduced IndexError/exit1; argparse now returns usage/exit2 for missing, unknown or conflicting commands.
  Acceptance: actual scoped entry, checked archive metadata and negative usage/custody controls pass with old patch absent; historical input/raw/native prerequisites remain strict.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.3`
  Status: `done`
  Goal: Migrate repaired-source capture and its source-identity/replay reader from stored prune-window archive bytes to authored reconstruction; split preparation/checker children before edits if needed.
  Acceptance: current source/archive replay and copied-source faults pass without old patch; exact matched original fixture and native preparation limits remain explicit.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.3.1`
  Status: `done`
  Goal: Migrate repair freeze's specific archive dependency and matched-original module capture to qualified source reconstruction/target custody; add current source-only capture and clean command usage.
  Defect: P2 resolved — actual no-argument invocation reproduced IndexError/exit1; argparse now returns usage/exit2 for missing, unknown or conflicting modes. Generated expected-map writers/readers remain P1 .3.2.4.
  Acceptance: actual archive-absent capture returns exact published archive/original module, all12 source states and checked custody; synthetic other20 transport controls prove no selected blob reads; full519/native prerequisites stay strict and old banks unchanged.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.3.2`
  Status: `done`
  Goal: Migrate repair source identity/replay from the stored patch and unprepared matched module to source-derived custody, adding a named historical source-pair mode while preserving existing source predicates/eight faults.
  Acceptance: actual current named-source mode and copied replay controls pass with old patch absent; default full current-source/native prerequisites remain honest and no new Rust/PG claim follows.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.4`
  Status: `done`
  Goal: Migrate publication/observer/final archive custody without overwriting source-tree or retained native artifacts; preserve the two-marker executed/published inverse and frozen observer source contract.
  Acceptance: current publication/source controls pass, old native/qualified banks remain immutable and unavailable full historical joins stay honestly scoped.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.4.1`
  Status: `done`
  Goal: Move the actual publication normalizer to fresh checked target output, preserve executed bytes/native banks and replace its obsolete staged-generated-file preflight with exact source/representation checks; expose current archive-only publication controls.
  Acceptance: actual archive-absent CLI reproduces both forms; exact two-marker inverse/four faults/six complete copied states pass without staging outputs; legacy native/input guards remain explicit and unchanged bank files are preserved.

  Decision: The old preflight requires a staged generated patch. A no-index/check probe returns3 for raw and1 for published; --no-exit-code does not change those results on Apple Git2.54.0. Official git-diff documents no-index implying exit-code and check being incompatible with exit-code (https://git-scm.com/docs/git-diff). Do not adopt that incompatible protocol. Remove the obsolete index preflight, retain exact executed/published identities and all inverse/copy mechanics; initial probe receipts stay ignored under target/prune-window-publication-migration-_2uei6m1/.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.4.2`
  Status: `done`
  Goal: Recover exact frozen observer transformation/source contracts from authored own Git sources, expose current source-only observer checks and preserve legacy raw/qualified-bank prerequisites without mutating later source.
  Acceptance: frozen V1/V2 identities and copied inverse faults pass; current source-only mode reads no old archive/native bank, writes only ignored target and establishes no native outcome.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.4.3`
  Status: `done`
  Goal: Migrate final reader archive reads and observer-source authentication to checked target/frozen custody and expose scoped current source/publication preflight, retaining all legacy native/source/raw/final prerequisites.
  Acceptance: actual scoped entry and damaged custody contracts pass without old patch; no current-text substitution for frozen historical contracts, no fabricated native evidence and no full replay claim.
  Implementation: Authenticate target archive/publication copies and frozen DOC0302 observer images; source-only mode composes real publication/source checks without native-bank inputs. Preserve all legacy current-source/native completion/closure guards and refuse existing final evidence before reads or execution.

- ID: `GENERATED-ARTIFACTS.3.2.3.4.5`
  Status: `done`
  Goal: Remove/ignore the prune-window archive after its maintained producer/consumer closure, preserving unique inputs and current replay documentation.
  Acceptance: all maintained scoped entries pass with permanent absence; canonical/book/index/resume and native limits agree.

- ID: `GENERATED-ARTIFACTS.3.2.3.5`
  Status: `done`
  Goal: recover source-driven fcntl reference producer inputs, untrack its patch
    and repair its public replay instructions without inspecting dependencies.
  Acceptance: authored sources/recipe reproduce the removed output or disclose
    a precise owned replay gap; focused controls and current docs pass.

- ID: `GENERATED-ARTIFACTS.3.2.3.5.1`
  Status: `done`
  Goal: Preserve the three unique authored DOC0288 fcntl programs as readable frozen inputs and regenerate the complete historical diff through public Git source mechanics without executing the diagnostic.
  Acceptance: original program bodies/ASTs and7830 published bytes reproduce with old patch absent, six complete source states pass and damaged input/output controls refuse. Preserve the unqualified lifecycle/P2 owner and update canonical/book usage.
  Provenance: own Git log for the archive has one commit, DOC0288 at2dd25f45b325aa2758aa86465fa5b19ed737ef7a; own all-history path log contains no standalone fcntl_reference*.py. Recover authored payload before dropping generated framing. No debugger/child probe is authorized by this source-only migration.

- ID: `GENERATED-ARTIFACTS.3.2.3.5.2`
  Status: `done`
  Goal: Remove/ignore the fcntl generated patch after source preservation and current recipe qualification; correct durable retrieval pointers while retaining original failed-lifecycle scope.
  Acceptance: actual recipe reproduces exact bytes with permanent archive absence, no unique source is lost and canonical/book/task/resume agree. Native completion remains owned by PEER-COLLAB.4.3.2.2.2.3.16.1.

- ID: `GENERATED-ARTIFACTS.3.2.3.5.1.1`
  Status: `done`
  Priority: P2, immediate before archive removal .5.2.
  Goal: Include the output-path helper's loaded source-review dependency in the fcntl recipe's complete unchanged producer bank.
  Defect: P2 resolved — own canonical import inventory reproduces exactly one loaded repository module absent from the initial SOURCE_FILES: .githooks/check_source_reviews.py, imported at pg_preparation_profiles_inputs.py module initialization. The initial seven-file receipt cannot detect a concurrent change to that loaded dependency. Add it, test loaded-source coverage and the dependency-specific mutation refusal, and rerun the actual archive-absent source CLI before removal. No original diagnostic execution or native claim.
  Acceptance: eight-file provenance covers every loaded own module plus frozen inputs/launcher, focused controls detect the omitted dependency, actual source reconstruction remains byte-exact and docs reflect the corrected bank.

- ID: `GENERATED-ARTIFACTS.3.2.3.6`
  Status: `done`
  Goal: recover the retry-clock estimation regression's authored test source and
    recipe, untrack its generated patch and fix its historical replay workflow.
  Acceptance: exact cold generation/mechanics or an explicit source/replay gap,
    retained authored controls and meaningful focused verification.

- ID: `GENERATED-ARTIFACTS.3.2.3.6.1`
  Status: `done`
  Goal: Recover R1238's exact146-line independent retry-clock program from authored R1240, restore only guarded historical formatting and reconstruct the complete patch against the restored R1238 source.
  Acceptance: actual archive-absent recipe reproduces7136 bytes, original helper/two tests remain exact, source-format conservation and six complete Git states pass with no Rust compilation/native retry result. Current book/canonical command and deferred native limits agree.
  Provenance: archive has one own commit, R1238 at7d8e28c2e4266045c8abfa04de2f696b38bad9a4; original worker blob isf7c6ced48d5ad528447bfb9910062ea82896c466. Promoted R1240 isba771342f85882c8149d91d2ad8a50a45eecbd63. Original inserted program6478B SHA25671c25e77e5e4545a105ad2b5d64e29a103f0d7fdb6ca18be73ae339b478944c2 and promoted7206B normalize to identical Rust formatting when bounded before the separate legacy-ingress control. An initial overly broad extraction included that adjacent third test; inspect the complete diff and narrow the boundary, with no product/native failure inferred.

- ID: `GENERATED-ARTIFACTS.3.2.3.6.2`
  Status: `done`
  Goal: Remove/ignore the final generated retry-clock patch after source recipe/current usage qualification and close the patch migration family.
  Acceptance: actual exact reconstruction passes with permanent absence, no tracked patch remains and canonical/book/task/resume agree; historical RED, focused repair and deferred full qualification remain distinct.

- ID: `GENERATED-ARTIFACTS.3.2.4`
  Status: `done`
  Goal: classify historical expected-result JSON by its actual author/producer,
    retain hand-authored oracles and migrate derived result outputs/consumers.
  Defect: P1 resolved by .2 — the historical adjudication fixture wrote its
    derived94-name map beneath docs and the PG seal read that fixed source path.
    Current writer/readers use checked source-derived target custody; archive
    source preservation remains recorded under .3.2.3.3.10.
  Defect: P1 resolved by .3 — the historical window expectation writer/seal used
    two fixed docs catalogs, deriving PG cases and297 prior library outcomes
    plus the new range-edge unit. Current writer/readers use authenticated
    source/retained-input custody, preserving all oracle declarations. Missing
    historical-native retrieval remains .4.1 and is never invented.
  Acceptance: producer-backed classification prevents deleting unique oracle data;
    removed outputs have source recipes and focused falsifier controls.

- ID: `GENERATED-ARTIFACTS.3.2.4.1`
  Status: `done`
  Goal: Classify all ten historical expected-result JSON inputs from actual producer code, introducing history, canonical intent and current consumers; preserve authored judgement and schedule each derived output migration before deleting any data.
  Acceptance: complete per-file provenance/disposition and downstream owners, actual source/native-input availability checks with honest limits, current book/canonical guidance and no unsupported authored/generated label. No JSON removal or legacy writer execution in this classification leaf.
  Defect: P2 resolved — first normal commit refuses the new decision's missing authored INDEX entry (MEMORY-ARCH/ROUTE-CONTROL). Add its routing row. Reading that index also exposes an inherited R1240 summary still saying code pending despite canonical implemented/focused status and authored R1240 sources; correct the row without upgrading full qualification.

- ID: `GENERATED-ARTIFACTS.3.2.4.2`
  Status: `done`
  Priority: P1 before publication, after classification .4.1.
  Goal: Move adjudication's derived94-name registry writer and all current readers/provenance to fresh checked target output while retaining original authored expected-case declarations and native/full-source prerequisites.
  Acceptance: actual source/registry reconstruction, changed-input/custody controls and directly affected scoped consumers pass without the tracked derived registry; retain old banks and honest historical native limits. Split actual closure before edits if needed.

- ID: `GENERATED-ARTIFACTS.3.2.4.2.1`
  Status: `done`
  Goal: Migrate the actual adjudication fixture writer and synthetic/framing controls to the source-derived94-name target registry with paired checked custody. Preserve the original fixture/native prerequisites and all retained-state predicates. Expose bounded registry generation and retained-state control commands without mutating current Rust or old proof banks.
  Acceptance: current writer's bounded entry regenerates exact bytes, consumer reads the checked pair, copied source/registry/custody faults refuse and an actual retained-state run passes with the old catalog absent. No new Rust/PG result. PG migration and removal remain .2.2/.2.3.
  Defect: P2 resolved — first normal hook rejects the acceptance record's missing CAUSE family. Retry with literal CAUSE also refuses because the repository's declared family accepts ROOT CAUSE/REPRODUCE rather than CAUSE itself. Read the actual label seam/parser, use ROOT CAUSE and check acceptance directly before normal retry; project controls pass in both rejected runs.

- ID: `GENERATED-ARTIFACTS.3.2.4.2.2`
  Status: `done`
  Goal: Migrate adjudication PG sealing, runtime custody and provenance to the checked registry pair. Review the exact copied DOC0305 collector contract and allow only its specifically declared custody seam; preserve every other collector byte and native prerequisite.
  Acceptance: source-only collector preflight and copied custody/collector faults pass with no old registry input, failed or stale registry refuses before native launch, old banks remain immutable and no full historical/native replay is claimed.
  Defect: P2 resolved — first launch-refusal control globally mocks subprocess.Popen and intercepts required real Git source reads, producing an unrelated refusal. Preserve the failure, allow actual source commands and guard only the exact PG launch; all registry faults then exercise the real source/custody path.

- ID: `GENERATED-ARTIFACTS.3.2.4.2.3`
  Status: `done`
  Goal: Remove and ignore the derived adjudication JSON only after all maintained writer/reader/provenance paths use checked target output.
  Acceptance: actual affected scoped commands pass with permanent catalog absence, directly affected controls pass, no tracked derived registry or required old-blob input remains, current book and honest historical limits are recorded.

- ID: `GENERATED-ARTIFACTS.3.2.4.3`
  Status: `done`
  Priority: P1 before publication, after classification .4.1.
  Goal: Move prune-window's derived PG136/library298 registry writers/readers to checked target custody, preserving oracle declarations and authenticating required prior population inputs.
  Acceptance: actual regeneration where required original inputs are available, truthful retained-input/native scope, copied input/registry faults and writer/reader closure before output untracking. Split safe leaves after dependency inspection; never invent a missing prior native population.

- ID: `GENERATED-ARTIFACTS.3.2.4.3.1`
  Status: `done`
  Goal: Implement the reviewed PG136/library298 producer and migrate the actual expectation writer to fresh checked target custody. Derive PG membership from named own Rust sources/flat source recipes and preserve historical ordering; authenticate the exact retained297-name library raw before appending the declared range-edge unit. Never read old JSON catalogs from disk/Git as producer inputs. Correct encountered stale archive-lifecycle prose in the affected current book/canonical sections.
  Acceptance: actual writer's bounded mode reproduces both complete historical outputs with old catalogs absent, complete authored/native-input/producer identities and paired readback; changed/missing/linked native input, source/case/profile/output/receipt faults and existing custody refuse. Preserve four prior ignored outcomes without inventing an ignore rule. No new compilation, native listing, Rust/PG outcome or full historical seal.
  Defect: P2 resolved before commit — initial producer prototype fingerprints16 sources but actual writer import closure also reaches its archive source. Include that source and its declared checkpoint dependency (18 total), then verify the loaded module graph and late archive-source mutation. The initial prototype is not final-source evidence.
  Defect: P2 resolved — affected book still says adjudication's original archive stays temporarily, and prune-window book/canonical clauses describe completed archive/publication/observer migration as pending. Existing .3.2.3.3.10/.3.2.3.4.5 removal records and absent tracked archive paths establish the current disposition. Correct only those encountered clauses, preserving unavailable full historical/native replay.

- ID: `GENERATED-ARTIFACTS.3.2.4.3.2`
  Status: `done`
  Goal: Migrate prune-window seal, PG launch guards, qualifier and provenance to checked PG/library/original-window expectations. Preserve all source, state/calendar/codec, completion, native and retry/inverse prerequisites. The shared Rust launch guard moves with its coupled copied-controller bridge in .3.3, preserving its currently exact source contract between commits.
  Acceptance: actual bounded consumers and copied source/input/custody faults pass without source-tree catalog reads; stale registry refuses before native launch or raw/observer qualification, old banks remain immutable, source-only/retained scope is explicit and historical replay remains separately owned.

- ID: `GENERATED-ARTIFACTS.3.2.4.3.2.1`
  Status: `done`
  Goal: Implement checked combined PG/library/original-window custody and migrate the actual seal/qualifier/provenance. Run the actual writer plus original-window source producer into fresh target custody, verify full paired source/input metadata and exact suite binding, and expose bounded consumer preflight without native execution.
  Acceptance: actual seal/qualifier expectation preflights and focused source/input/receipt/suite/partial-failure controls pass with old catalogs absent; current Rust and old proof banks stay unchanged. Preserve all original source/native/calendar/state/codec/completion predicates. Shared Rust controller source remains exact until its coupled .3.3 leaf; PG launch/retry guards follow .3.2.2.

- ID: `GENERATED-ARTIFACTS.3.2.4.3.2.2`
  Status: `done`
  Goal: Migrate the PG collector and retry verification to checked expectation custody, guarding before launch and preserving the complete original native collector body and historical retry/inverse prerequisites. Expose a bounded current collector preflight without loading old native banks or launching PG.
  Acceptance: actual collector preflight and source/registry/launch-refusal controls pass with old catalogs absent; strict old source/tool/native custody is not relaxed, new expectation metadata cannot drift during retry, old banks stay immutable and no new native result is claimed.
  Defect: P2 resolved before commit — initial new source checker directly reads FunctionDef.type_params, but README requires Python3.11+ and the official Python AST reference dates that field to3.12. Use an absent-field-safe check and test3.11 grammar/older node fields; do not claim a3.11 runtime execution. Also refuse duplicate function definitions rather than losing them in a name dictionary.

- ID: `GENERATED-ARTIFACTS.3.2.4.3.3`
  Status: `done`
  Goal: Migrate adjudication_repair_rust.py's shared library-registry consumer, control/seal/runtime/provenance and exact copied-controller bridge together with the shared prune-window Rust launch guard. Preserve the three complete DOC0305/R0758 gate function texts, all fifteen command/environment/completion/raw/semantic faults and full native prerequisites. Any outer entry-point bridge must be declared and source-checked in both consumers in the same coherent leaf.
  Acceptance: actual bounded source/retained-input path and changed-registry/copied-controller faults pass with no old library catalog input; only a specifically reviewed bridge around unchanged copied functions is allowed, no whole-function/source exception or synthetic native success. Update the shared contract/method docs together.

- ID: `GENERATED-ARTIFACTS.3.2.4.3.3.1`
  Status: `done`
  Goal: Establish a strict shared Rust source/library custody foundation from named DOC0305 controller source and the checked library producer, without changing either maintained controller or its entry point. Authenticate the complete current prior controller and exact three copied adjudication functions, fresh target library data/paired receipt and all producer/native-input identities.
  Acceptance: actual standalone preparation reproduces the exact298-name library output with old catalogs absent; copied-source/metadata/input/custody/partial-failure controls refuse; both existing controllers remain byte-identical and their original copied-functions check still passes. Source/retained-input scope only, no Rust/native run or default bank mutation. Atomic integration remains .3.3.2.

- ID: `GENERATED-ARTIFACTS.3.2.4.3.3.2`
  Status: `done`
  Goal: Integrate checked library custody and runtime guards into both shared Rust consumers in one coherent leaf. Keep all three original gate functions exact, replace only the specifically declared prior-controller outer entry seam, update adjudication's strict whole-source/copy check in the same change, and migrate its controls/seal/qualification/provenance together.
  Acceptance: actual source/retained-control modes and copied-source/receipt/launch-refusal controls pass without the library catalog, all fifteen original Rust falsifiers and full native prerequisites remain, old banks stay immutable and no full historical/native qualification is invented. No commit may change the shared controller entry without its matching adjudication contract and bank consumers.
  Defect: P1 resolved before commit — source checker accepted a decorated copied main because ast.get_source_segment omits decorators, and ignored an appended async main override because it filtered only FunctionDef. Reproduced with the actual contract, then rejected decorated/async/class declarations and rebinding/import forms alongside duplicate and exact-text checks. Focused copied-source controls pass; no native job was launched.

- ID: `GENERATED-ARTIFACTS.3.2.4.3.4`
  Status: `done`
  Goal: Remove/ignore the two derived prune-window repair catalogs after the actual writer and both prune-window/adjudication consumer families use checked target custody.
  Acceptance: actual affected bounded commands regenerate exact PG136/library298 with permanent absence, all authored rules/source/native-input identities survive, no maintained source-path or old-JSON-blob producer input remains, directly affected focused controls are green and historical limits remain honest. The separate original-window catalog removal stays .4.4.3.
  Defect: P2 resolved — retained-control readback hashed dictionary insertion order while stdout sorted keys. Actual equal-dictionary reproduction isolates the false refusal. Canonical sorted-key save/readback, parsed-stdout/reordered-dictionary controls and five fresh permanent-absence commands pass; initial failure and corrected final evidence remain ignored under target/prune-window-registry-removal-mxbww3ox/.

- ID: `GENERATED-ARTIFACTS.3.2.4.4`
  Status: `done`
  Goal: Replace the seven flat catalogs' derived membership and the eleven-suite adjacent plan with authored rules/source or authenticated-prior-input recipes; migrate all remaining consumers before untracking outputs.
  Acceptance: every remaining classification row is either justified authored input or owned/verified output migration with explicit unavailable historical replay; no generated JSON relabelled or renamed to evade the policy.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.1`
  Status: `done`
  Priority: P1 prerequisite for .4.2/.4.3, next after classification .4.1.
  Goal: Implement reviewed authored outcome declarations and source-driven population reconstruction for all seven flat maps, preserving seven original failure judgments and exact historical ordering without reading old JSON blobs.
  Acceptance: actual current source recipe reproduces all seven maps from named own Git/fixture recipes, including prior-then-new ordering for three baselines; full source/producer identities, negative parsing/case/revision/custody controls and immutable fresh target receipts pass. No compile/native qualification. Preserve original scope/recipe inputs; review lexer/registration contracts before promoting the feasibility probe.
  Implementation note: Feasibility uses the existing prune_baseline_projection.mask, enumerates real test attributes and registered external modules recursively in named Git sources, and overlays the original duplicate/prune/window fixture recipes for baseline cases. It refuses inline modules/cycles/ambiguous registrations rather than guessing. Repair profiles use R0753/R0756/R0757/R0759; baselines use DOC0292/DOC0298/DOC0301 plus original fixture transforms. Preserve seven explicit FAILED cases and global-sorted repair versus prior-then-new baseline serialization.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2`
  Status: `done`
  Goal: Reconstruct the adjacent eleven-suite plan from nine authenticated prior logs and two named own Git test populations, then migrate its writer/readers/provenance and remove the generated catalog.
  Acceptance: all eleven original populations/260 names and serialized metadata regenerate with complete input pins/framed parsing and changed/absent input refusals; current scoped freeze/adjacent consumers use checked target metadata, old native banks remain immutable and no fresh native listing/PG qualification is inferred.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.1`
  Status: `done`
  Goal: Add the checked adjacent-plan producer from nine fully pinned retained raw logs and named DOC0301 inbox/work source populations, retaining exact eleven-suite/260-name serialization and metadata without reading the stored catalog. Keep all current consumers unchanged for their integration leaf.
  Acceptance: actual producer reproduces all23635 historical bytes with the catalog absent; framed parsing preserves intervening diagnostics and rejects ambiguity, each input/source/profile/receipt/data/partial-failure fault refuses, complete producer/input identities bind fresh target custody and native_qualification stays false. Do not invent missing native inputs or outcomes.
  Defect: P2 control correction resolved — initial positive assumes two complete source files, but enumeration correctly records both roots plus tests/support/mod.rs and cleanup.rs. Assert the exact four-file set; all six corrected controls pass. Producer/cold generation already retain all four and exact output. Initial failed control stays at target/script-controls-failures/failure-oeecwov8; no producer guard is relaxed.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.2`
  Status: `done`
  Goal: Migrate adjacent source-only/full freeze, native entry, manifest qualifier and relevant provenance/control consumers to checked source-plan custody. Preserve original population/listing/native/source/raw/completion/focused/closure prerequisites and old banks. Split further only if concrete dependency scope requires it.
  Acceptance: actual bounded consumers and copied custody/pre-launch faults pass without the catalog; source-only preparation no longer copies ORIGINAL_PLAN, native qualification still needs all actual original evidence and no old native bank is rewritten. Retain the classification correction completed in .2.1 and keep historical/native limits explicit.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.2.1`
  Status: `done`
  Goal: Migrate source-only/full adjacent freeze and manifest qualification to the checked plan recipe, binding its complete producer/input/data/paired custody and independent exact suite equality while preserving archive/listing/population/closure/focused prerequisites. Keep native collector/control bodies unchanged for .2.2.2.
  Acceptance: actual source-only writer/qualifier preflights and source/input/manifest/suite/partial-failure controls pass without the catalog; full freeze retains strict native prerequisites and original observer selection, old banks remain immutable and no full historical/native qualification is implied.
  Defect: P1 resolved — new foundation helper matches full freeze's prune_adjacent_*.py glob, producing nine files where its assertion requires eight. Actual inventory reproduces the refusal without native work. Replace prefix discovery with the exact original eight observer names, compare them with named DOC0301 and bind helper/recipe closure separately; focused controls and actual source-only consumers pass.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.2.2`
  Status: `done`
  Goal: Make adjacent collector/control imports safe and guard their native/retained entry points with checked plan custody. Preserve the complete original collector statements, parser/focused predicates and eight protocol faults, and expose bounded source/retained modes without old native-bank mutation.
  Acceptance: actual bounded consumers and copied bridge/receipt/pre-launch/refusal controls pass catalog-absent, original native metadata/listing/source/raw/completion/closure requirements remain, no observer/PG starts during source-only checks and no synthetic current native success is invented.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.2.2.1`
  Status: `done`
  Goal: Make the adjacent collector import safe, mechanically conserve all original native statements/helpers and allow only the declared post-bank-load guard/terminal return entry bridge with strict helper/import declarations. Bind checked collector/source-plan custody in freeze and native qualification before any run setup/readback.
  Acceptance: actual bounded collector preparation and copied body/declaration/import/source/receipt/pre-launch controls pass without the catalog; original eight observers/native prerequisites remain, collector source receipt/complete producers bind current bank and no PG/observer or old bank mutation occurs during scoped checks.
  Defect: P2 control correction resolved — initial six-control bank has one failure because global subprocess.Popen mocking intercepts required real Git reads (target/script-controls-failures/failure-19q1rab6). Permit actual Git while recording/refusing non-Git launches; all final collector controls pass71.040s and updated freeze controls92.471s. No PG/observer started. Complete new main is fixed to one-call delegation; only the checked helper owns dispatch.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.2.2.2`
  Status: `done`
  Goal: Make retained parser controls import safe, preserve all eight original protocol falsifiers and focused/native predicates, and add checked source-plan retained controls with explicit synthetic scope. Default full controls retain original focused prerequisite; scoped mode needs no old native bank and never invents a fresh native result.
  Acceptance: actual retained mode and copied source/map/receipt/input/partial-failure controls pass catalog-absent, required prior raw is authenticated before parsing, all eight original semantic/framing faults refuse and complete producer custody binds fresh reports without overwriting old controls.
  Defect: P1 integration resolved — final qualifier still expected the previous report reader field. Final join now requires full native-bank/control custody and exact bound-report equality; final six controls cover controlled acceptance and retained/unbound report refusal before closure/output. Initial cold harness compared qualifier data to receipt stdout; corrected to its paired receipt and fresh final replay passes, retaining initial four actual zero exits and exact catalog restoration in finally.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.2.3`
  Status: `done`
  Goal: Migrate downstream window-confirmation/adjudication-adjacent nine-suite selectors, provenance and affected custody consumers from direct catalog/dedicated old-JSON Git reads to the checked plan recipe. Review adjudication copied-controller scope inverses and window observer correction source inverses before changes; preserve original nine-suite220 selection/raw/source/native/reference prerequisites. The latter currently inverts current prepare/verify texts to saved V1 and must explicitly account for source-plan migration without weakening the historical correction.
  Acceptance: actual bounded selectors and copied receipt/map/provenance faults pass catalog-absent; full preparation uses the checked first-nine projection without generated JSON blobs and old native banks remain immutable. Close this dependency before .2.3 removes the adjacent catalog.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.2.3.1`
  Status: `done`
  Goal: Add an import-safe shared first-nine/220-name projection from the checked eleven-suite source/input plan, with fresh target receipt, complete producer/input/pair custody and a bank-map/provenance verifier. Keep current consumers unchanged for the coupled integration leaf.
  Acceptance: actual bounded source selector passes with the adjacent catalog absent; exact original suite order/map, canonical self/source/pair/input and producer faults, partial/late failure and fresh-path protections pass without old native-bank reads or native work. Synthetic metadata fixtures establish no new outcome.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.2.3.2`
  Status: `done`
  Goal: Migrate both downstream preparers/bounded commands and their native/qualification provenance guards to the shared selection receipt. Preserve complete original collector bodies, adjudication scope inverses, window historical observer-correction contract, unchanged parser predicates, source/raw/native/reference requirements and independent Rust custody in repair_evidence. Split further before edits if concrete dependency scope requires it.
  Acceptance: both actual bounded selectors and copied receipt/map/source/provenance/pre-launch faults pass catalog-absent; no direct disk/dedicated old-JSON Git selector remains, original old banks/reports remain immutable and historical source/build/native replay limits stay explicit before catalog removal.
  Design: Extend selection custody to version2 with both complete original collector module ASTs plus only the declared custody import/post-BANK guard, and bind their current source files. Keep literal suite declarations, every full preparer source/raw/native/reference prerequisite and exact reader predicate texts. Preserve the historical observer correction script/report unchanged; its frozen-source replay is distinct from current source-bridge validation and remains subject to .4.1 retrieval. No old proof is renewed by changed current scripts.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2.3`
  Status: `done`
  Goal: Untrack/ignore the derived adjacent catalog after checked producer/consumer closure, retaining authored declarations and required raw/source inputs.
  Acceptance: exact regeneration and affected bounded commands/controls pass with permanent absence; staged deletion is fully reviewed, current book/canonical policy agree and historical replay remains separately owned.
  Defect: P2 resolved — targeted current-feature prose scan finds earlier book/guide/canonical-method paragraphs still say downstream selectors remain before removal after .2.2.3.2 completed them; the guide also retains the earlier nineteen-source preparation count. These stale paragraphs misstate current implementation. Corrected them to completed selector custody/current20 sources while documenting catalog removal, preserving historical source/native claims.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3`
  Status: `done`
  Goal: Migrate all remaining six flat-map consumers and provenance from stored catalogs to source-derived checked target registries, untracking each only after its actual closure; split producer families before edits.
  Acceptance: affected maintained scoped entries and copied input/registry/custody controls pass, no stored JSON/Git blob input remains, authored outcome rules stay explicit and historical native prerequisites/limits remain strict. Adjudication's seventh map is owned by .4.2.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.1`
  Status: `done`
  Goal: Migrate the plain-replay documented population/readback flow to checked plain-repaired source custody, preserve the exact historical73-name/all-pass rule and unchanged reader, and remove/ignore the derived plain catalog after actual closure. Align the relevant method/book examples and historical limits.
  Acceptance: actual source producer and documented retained-reader flow pass with permanent catalog absence and exact5499-byte/73-name reproduction; fresh paired/source/self/data custody binds the flow, staged deletion is fully reviewed and no old bank or native result is renewed. No source-only command starts native work.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.2`
  Status: `done`
  Goal: Migrate possible-duplicate original/repaired catalog consumers, documented reader flows and downstream prune prior-population/provenance paths to checked source custody; remove each generated77/80-name map only after its actual closure. Preserve two original desired failures, historical order and all native/source/reader requirements. Split dependency slices before edits.
  Acceptance: bounded current consumers reproduce exact maps with old catalogs absent, original/repaired scope stays distinct, all receipt/map/provenance refusals remain and old banks stay immutable before each removal.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.2.1`
  Status: `done`
  Goal: Replace the documented original duplicate-replay77-name reader input with checked duplicate-original source custody, preserving the two authored race failures and original prior-then-new order; remove/ignore its generated catalog after actual retained-reader verification.
  Acceptance: actual documented producer/reader commands pass with permanent catalog absence and exact5844-byte reproduction; unchanged reader authenticates both positive and both unsafe-original states before desired refusals. Paired data/self corruption refuses; original raw/banks stay immutable. No native execution or current full-bank qualification.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.2.2`
  Status: `done`
  Goal: Migrate duplicate-repaired80 predecessor custody through both prune setup entries, the shared output writer and baseline qualifier. Bind fresh source receipts and all source/data/self provenance without weakening historical native/source prerequisites. Extend the affected focused controls and source-only documentation.
  Acceptance: both actual bounded setup entries reproduce original prune84 outputs from checked duplicate80 source custody with the catalog absent; copied population/source/receipt/provenance faults refuse and native entries retain strict guards. Old banks remain immutable; no source-only result becomes native proof.
  Scope: Include the prune native collector's pre-environment receipt guard and directly affected focused controls. Full historical source/build restoration stays .4.1; no old native result is renewed.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.2.3`
  Status: `done`
  Goal: Migrate the documented repaired duplicate80 reader example and remove/ignore its catalog after all downstream prune consumers close; preserve the unchanged reader and all-pass source rule.
  Acceptance: actual catalog-absent producer/retained-reader and downstream bounded commands pass, exact6126-byte output and all four desired readbacks qualify, paired/source faults refuse and old native custody stays unchanged. Fully review the deletion before commit.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.3`
  Status: `done`
  Goal: Migrate prune original/repaired consumers and downstream adjudication prior-map/provenance paths to checked source custody, preserving84/87 names, two baseline failure judgments, exact original ordering and full native/readback/source contracts; remove each generated map after closure. Split dependency slices before edits.
  Acceptance: actual bounded writers/qualifiers/retained controls and copied custody faults pass catalog-absent; no old JSON blob is a producer input, no old bank rewrites/new native claims and staged removals preserve recipes/required sources.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.3.1`
  Status: `done`
  Goal: Bind original84/repaired87 source expectation custody through prune repair preparation, native collector and qualifier; add a bounded expectations-only entry without old native banks. Preserve the complete original collector AST except its declared import/immediate guard, all raw/Shared/sibling/completion/source/native prerequisites and distinct original failure judgments.
  Acceptance: actual bounded entry and focused source/pair/bank/collector controls pass with both catalogs absent; exact6383/6632-byte maps reproduce, every pair/self/producer fault refuses, native entries refuse old banks before output, no old bank rewrite or native launch. Full historical input/build restoration remains .4.1.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.3.2`
  Status: `done`
  Goal: Migrate original prune retained/synthetic reader controls and affected examples/tests to checked original84 source custody and fresh ignored output; preserve all twelve state/six protocol faults and original positive/unsafe-state predicates, then remove/ignore the catalog after actual closure.
  Acceptance: actual fresh retained controls and documented readers reproduce original84/two failures with permanent absence, source/data/self controls refuse, old reports/banks stay immutable and complete deletion is reviewed. Synthetic controls never become native results.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.3.2.1`
  Status: `done`
  Goal: Give original prune retained/synthetic controls a fresh exclusive source-custody entry; preserve Parser/reply/wait for adjudication, the complete original control body except declared population/output/return substitutions, all12 state/six protocol faults and positive/unsafe predicates. Bind the retained input chain, source map, outputs and canonical report without rewriting old custody.
  Acceptance: actual catalog-absent entry and focused copied source/input/pair/report controls pass, original4 states and all18 refusals qualify, all old reports/readers/banks stay unchanged. No compiler/PG/native result or full restored-verifier renewal. The old full verifier/report join and historical input/build restoration remain .4.1.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.3.2.2`
  Status: `done`
  Goal: Migrate the affected prune source-preparation test and original-map usage documentation, then remove/ignore original84 after permanent-absence retained/repair/setup closure.
  Acceptance: exact6383 bytes/two authored failures/order reproduce, updated focused checks and actual bounded consumers pass permanently absent, complete deletion equals independent witnesses and authored recipes/readers stay intact.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.3.3`
  Status: `done`
  Goal: Migrate repaired prune87 predecessor custody through adjudication's shared output writer, bounded/native preparation, seal and qualification consumers before its catalog removal. Preserve exact original ordering, adjudication failure judgments and every native/source prerequisite; split further only if a concrete safe boundary requires it.
  Acceptance: actual bounded adjudication preparation and copied predecessor/bank/source/pair faults pass with the catalog absent; original outputs reproduce, native entries retain guards and old banks remain immutable with no new native claim.
  Scope: Preserve the original pre-install/restored source record separately from the complete91-name native bank. Require predecessor source/pair pins in both phases, exact authored expected_suites in native launch/seal/qualification/final joins and a source-bank guard before closure writes. Current prepare/restore/final original-record verification must remain valid; no missing-suite fallback may authorize native launch.
  Defect: P1 resolved — prior adjudication_baseline.verify({'inputs': {}, 'historical_producers': {}, 'producers': {}}) returns normally without checking any file. Root cause: three unguarded loops accept empty collections. Canonical reproduction made no native call. Both phases now require authenticated predecessor custody and nonempty typed pin collections; nine per-field type/empty controls and the original reproduction refuse. Complete historical population reconstruction remains .4.1.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.3.4`
  Status: `done`
  Goal: Finish repaired prune87 documentation/reader migration and remove/ignore its catalog after all repaired/native and downstream adjudication consumers close.
  Acceptance: actual permanent-absence producer/readback/downstream checks pass with exact6632-byte reproduction, all seven lifetime/Shared readbacks retain their predicates, complete deletion is reviewed and no native/history replay is inferred.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.4`
  Status: `done`
  Goal: Migrate the original window19-name reader/checkpoint/observer/final provenance to checked window-original source custody, preserving all three authored failures and source/native/closure contracts, then remove the catalog. Split dependency slices before edits.
  Acceptance: actual bounded current consumers and copied source/map/provenance controls pass without the old map, strict original semantics remain and no current historical/native qualification is fabricated.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.4.1`
  Status: `done`
  Goal: Add fresh original-window retained reader controls with checked window-original19 source custody, preserving all seven state/recovery/diagnostic predicates and all15 copied faults. Keep historical V1/V2 observer source/inverse facts distinct; bind full retained raw/outer/result/tool identities and immutable old banks. The direct map read is in the reader's main(), not an original() function.
  Acceptance: actual catalog-absent retained entry and focused source/input/map/pair/output/report controls pass, exact1114 bytes/three original failure judgments and all7 states/15 refusals reproduce, old reports/readers/native custody stay unchanged. No compiler/PG/new native/full final join claim.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.4.2`
  Status: `done`
  Goal: Migrate original-window checkpoint seal/restore, native collector and reader main to checked target expectation custody and complete producer pins. Preserve original collector body and reader/fault predicates with explicit source bridges; guard before setup/raw/output and keep source modes separate from native qualification.
  Acceptance: actual bounded source/expectation entries and copied source/pair/bank faults pass catalog-absent; native old banks refuse missing custody before writes, original expected19/three failures remain exact and no historical replay is inferred.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.4.3`
  Status: `done`
  Goal: Migrate observer qualifier and final map/provenance reads to checked source custody, retaining exact historical V1/V2/inverse/archive/publication/runtime/closure prerequisites and truthful bounded modes. Preserve the historical in-place observer mutation as a separately gated historical operation; no cold-source mode may renew it.
  Acceptance: actual maintained bounded consumers and focused map/source/inverse/receipt faults pass without the map; old banks/reports/source images stay immutable, all native guards remain and full historical restoration stays .4.1.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3.4.4`
  Status: `done`
  Goal: Remove/ignore original window19 after its reader/checkpoint/collector/observer/final consumers close; update the public original command and source/retained examples and close flat-catalog remediation.
  Acceptance: actual permanent-absence bounded consumers reproduce exact1114 bytes/three judgments and preserve every state/diagnostic/source/native/closure predicate; complete deletion equals independent witnesses and all authored inputs/recipes remain. No fresh native/history qualification.

- ID: `GENERATED-ARTIFACTS.3.2.4.5`
  Status: `done`
  Priority: P1 immediate source-contract repair before adjacent collector integration or native qualification.
  Goal: Repair the encountered prune-window PG collector declaration/import guard while preserving its exact current helpers/native body, valid custody schema and native prerequisites. Reject decorators hidden by source-segment extraction and imports capable of rebinding frozen helper names.
  Acceptance: actual unchanged collector passes; copied decorated helper and undeclared/rebinding import cases refuse, focused collector controls pass without native work and source/receipt counts remain24/33. No compiler/PG or new historical qualification.
  Defect: P1 resolved — collector_contract accepted @altered on copied pin and appended import os as pin. ast.get_source_segment omits decorators, and module-top validation excluded every import. Both false accepts were reproduced with real named/current source strings without editing/executing the collector. Reject helper decorators and require the exact original imports plus reviewed argparse/sys/custody declarations; six focused controls pass.

- ID: `GENERATED-ARTIFACTS.3.2.4.6`
  Status: `done`
  Priority: P1 immediate before downstream selector migration or native qualification.
  Goal: Close the reproduced prune-window PG collector main-body exception by moving reviewed dispatch to the checked custody helper and requiring an exact whole-main delegation. Preserve all18 original native statements, helper declarations/import restrictions, scoped/native CLI behavior,24/33 custody and all native prerequisites.
  Acceptance: current source passes; copied no-op/bypass/decorated/rebound/extra main forms refuse, focused collector controls and actual bounded entry pass without native work; default dispatch still selects the guarded native body and original banks stay immutable.
  Defect: P1 resolved — canonical read-only collector_contract call on real named/current source strings accepts def main(arguments=None): return 0, while reporting18 preserved native statements. Native body is frozen but main body is unchecked, so actual entry can bypass every guard. Probe exits0 without changing source or executing collector/native work. Fixed whole-main delegation now refuses the copied no-op; six focused controls and actual bounded CLI pass with24/33 and all18 original statements. Return to .3.2.4.4.2.2.3 after clean commit.

- ID: `GENERATED-ARTIFACTS.3.2.5`
  Status: `done`
  Goal: finish the remaining tracked-artifact census across all file formats,
    including doctrine TSV baselines, captures, generated code and narrative records.
    Preserve authored configuration, sources and canonical documentation; migrate
    confirmed outputs with separately bounded producer leaves as necessary.
  Acceptance: source-only tip with owned regeneration recipes and honest historical
    limits; complete-index forced-add controls and focused affected checks pass.

- ID: `GENERATED-ARTIFACTS.3.2.5.1`
  Status: `done`
  Goal: Classify all remaining tracked formats through a bounded index census,
    reading actual producers/consumers for suspected outputs. Preserve authored
    source/configuration, unique hand-authored fixtures and canonical narrative;
    skip submodule implementations. Split confirmed producer repairs before edits.
  Acceptance: concise authored dispositions and scheduled immediate repair owners
    account for confirmed outputs; complete local census stays ignored under target,
    and no generated data, historical audit or native qualification is inferred.

- ID: `GENERATED-ARTIFACTS.3.2.5.2`
  Status: `done`
  Priority: P1 immediately after census .1, before publication.
  Goal: Replace scripts/tests/fixtures/checkpoint_commands_before.json with
    checked derivation from its named authored checkpoint source; preserve all
    eight original command IDs, argument/unset contracts and discovery scope,
    then remove/ignore the generated snapshot after focused controls pass.
  Defect: tests/test_run_checkpoint.py reads a1419-byte snapshot containing a
    source commit/hash and eight serialized command records. Actual source is
    b7709ada7db55dbe2cfc2b7aa017c1772c056716; snapshot introduced by R0760.
    It is a derived command index, not unique authored test intent.
  Acceptance: meaningful original/current command comparisons and bad historical
    source/grammar/population controls pass without JSON; no native CI is launched.
  Dependency: the retained checkpoint_repair_2026_10_25/verify_repair.py also
    reads the snapshot. Migrate it through the same shared checked source provider,
    preserving its whole original workflow except the declared source-input seam.
  Dependency: the new shared scripts helper changes both flat mailbox import
    namespaces. Review exact indexed namespace/source/instrument differences and
    record the scoped authored review before retrying the normal commit; retain
    every existing drift/runtime guard and claim no new runtime qualification.
  Defect: P1 prototype caught before commit — bare DOC0311 lookup returns two
    real subjects (b2fe0540 and b7709ada), so the uniqueness guard correctly
    refuses. Use the full unit-plus-leaf source selector, never first-match or
    hash-based silent selection. Retain missing/ambiguous-source refusals and
    schedule the broader historical identity collision under .4.1.

- ID: `GENERATED-ARTIFACTS.3.2.5.3`
  Status: `done`
  Priority: P1 after .2, before publication; split exact source/consumer seams first.
  Goal: Regenerate registry read-reach and shared-write baseline rows from their
    specifically adjudicated authored source epochs, migrate both drift gates
    and historical consumers, preserve every authored adjudication/comment and
    refusal semantics, then remove/ignore both derived TSV outputs.
  Defect: census_registry_read_reach.baseline_rows and
    census_shared_registry_writes.baseline_rows mechanically serialize the same
    fields read by load_baseline from .doctrine/*registry*baseline.tsv. Current
    files contain31 table/reader rows and44 route/admission/table/arm rows;
    no body column supplies an independent human verdict. The gate must not
    regenerate its baseline from current input and silently approve drift.
  Acceptance: fixed adjudicated-source derivation and focused exact-set,
    input/provenance/grammar/drift/fail-closed controls pass with both TSVs absent;
    historical source limits are honest and authored verdict ledgers stay intact.

- ID: `GENERATED-ARTIFACTS.3.2.5.3.1`
  Status: `done`
  Priority: P1 fixed-source foundation before gate migration .2.
  Goal: Add explicit historical Rust/SQL input readers to the existing census
    algorithms; reconstruct the read baseline from full R1130 leaf .4.4.4.2.2.2.1
    and write baseline from full R1119 leaf .4.4.3.7.4.1. Resolve unique complete
    subjects, bind complete selected source membership/bytes and reviewed current
    detector sources, and execute no historical Python or stored TSV payload.
    Keep default current-corpus behavior and both old baseline consumers intact.
  Defect: P2 prototype caught before commit — excluding every src/tests child
    makes the existing API namespace loader refuse declared mailbox_admin/tests.
    The original writer module-reach also scans all src children. Include those
    authored Rust sources in fixed input custody; retain the read census
    product/test filtering at its original algorithm seam. No test output is input.
  Acceptance: actual fixed-epoch reconstruction equals all31/44 independent old
    rows, source/membership/instrument/ambiguity faults refuse, existing focused
    census controls pass and new static namespace review preserves runtime guards.

- ID: `GENERATED-ARTIFACTS.3.2.5.3.2`
  Status: `done`
  Priority: P1 immediately after foundation .1, before publication.
  Goal: Migrate default read/write drift gates and any historical readers to the
    fixed-source provider, preserve every authored baseline comment/judgment in
    canonical prose, then untrack/ignore both generated TSVs. Preserve exact-set
    drift refusals, explicit controlled comparison seams and unknown-route guards.
    Correct the encountered Annex C current43/22 figures to the adjudicated
    R1119 total44/precise23; keep dated43/22 observations labelled historical.
  Defect: P1 reproduced — actual default shared-write check over82 real routes
    returns0 and claims matching baseline when only load_baseline is made
    unavailable (None). baseline_drift treats absence as no drift, an intended
    controlled comparison seam that leaks into the default CLI. In .2 preserve
    explicit comparison controls while making default missing source refuse.
  Defect: P2 — read census introductory prose denies runtime-fragment SQL and
    claims its controls establish that absence, while its existing adjudications
    explicitly record tenant_export format-built reads and predicate fragments.
    Correct the encountered scope claim; keep the lexical detector unchanged.
  Dependency: first normal commit refuses README-STABILITY for the new
    canonical note without a governed route, and FRONTIER-STATUS for duplicate
    pending2.6 rows. Add the finite note route and matching authored control
    adjudication, derive its exact byte ceiling from reviewed204-line text, and
    remove the superseded frontier row before retrying normal hooks.
  Acceptance: both actual default gates pass permanently absent; added, removed,
    same-count changed rows and unavailable/damaged source refuse. Complete
    deletions match independent local witnesses; no candidate becomes its own
    baseline and no runtime or full historical replay is claimed.

- ID: `GENERATED-ARTIFACTS.3.2.6`
  Status: `done`
  Goal: include owned Python recipes outside scripts/ in mechanical code ownership
    and affected Python-control selection, without changing existing invariant
    checks or widening per-slice verification into full CI.
  Diagnosis: check_script_controls.asked on an actual recipe-only path returns[];
    the same basename under scripts/ selects test_admission_baseline_recipe.py.
    TASK-ACCEPTANCE --code-paths also returns native match1 for that recipe path:
    code_paths lists Rust/shell suffixes and standard roots, but no Python suffix.
    Current source recipes have explicit task ownership and fresh focused checks;
    this is a prospective enforcement gap, not a finding of untested current code.
  Priority: P1 immediately after3.2.3.1, before further producer edits.
  Reproduction: canonical project_env imports check_script_controls, reads the
    actual test module and calls asked with only the real recipe path, then its
    covered scripts/ counterpart. Feed the real --code-paths regex and that path
    to native grep -Eq; observed[]/one module/native1. Preserve these controls.
  Acceptance: recipe-only staged edits ask their exact affected controls and are
    recognized as code; test discovery remains producer-derived, unrelated paths
    ask nothing, full-name matching and existing semantics remain, and normal
    hooks plus focused coverage/refusal controls pass. Record no retroactive
    historical audit/qualification claim.

- ID: `GENERATED-ARTIFACTS.4`
  Status: `active` — prepare the authorized fast-forward
  Goal: retain the existing commit chain, qualify the exact source tip, and
    publish through the ordinary fast-forward with the approved legacy scope.
    Enforce the source-only rule on outgoing commits outside the audited prefix.
  Priority: full local verification and actual remote CI under `.6` and `.4.2`.

- ID: `GENERATED-ARTIFACTS.4.1.4.1`
  Status: `done`
  Priority: P1 exact identities before preservation planning.
  Goal: verify both real DOC0311 unit/leaf identities through maintained source
    resolvers, retain bare-unit ambiguity refusal and exact checkpoint source.
    Replace the new adjudication retrieval control's old BASE commit assertion
    with its complete authored subject, so filtering cannot break that control.
    Inventory maintained fixed-commit dependencies for later preservation
    decisions without changing frozen native epoch guards.
  Defect: P1 resolved here — active adjudication_projection.project fetched
    its frozen lexer with git show c77b0cd2:path. The same complete9728B source
    now resolves by exact DOC0304 subject with full identity checked; helper
    selection and native BASE equality guards remain unchanged. Controlled
    legacy-read refusal and10 stable current preparation controls establish
    the scoped repair; post-filter validation remains unclaimed.
  Acceptance: actual two-epoch source controls and original checkpoint/source
    controls pass; requested identities remain distinct, current retrieval is
    independent of old hash spellings and no native guard is weakened.

- ID: `GENERATED-ARTIFACTS.4.1.4.2`
  Status: `done`
  Priority: P1 older registry lineage before filtering.
  Goal: establish actual authored source/detector availability for the retained
    older30/17,29/16,27/14,18/6 and17/0 measurements, including their full logical
    subjects. Distinguish available source from exact detector/runtime replay.
    Retain authored judgments; never read old TSV/JSON rows as producer input.
  Acceptance: concise verified source-availability outcomes and exact replay
    limits are recorded with a concrete restoration/verification owner.
  Outcome: all5 source epochs available through exact full subjects;17/0 is
    R0284/SIGNOFF-REPAIR.7.1.2.2.3, where the residue definition widens to3
    authored decision records. Historical four-file detector inputs and all
    selected Rust/SQL sources are readable; old row/count execution is not
    replayed. Preserve these inputs under4.1.4.4/4; exact historical measurement
    replay remains unavailable/unclaimed until separately planned verification6.

- ID: `GENERATED-ARTIFACTS.4.1.4.3`
  Status: `done`
  Priority: P1 complete ledger custody before filtering.
  Goal: inspect all historical ledger notice formats and required authored
    predecessor blobs; establish chain/whole-history availability and limits
    beyond the current immediate predecessor reader. Preserve complete authored
    ledger versions, permanent status and unique records, without generated
    maps/archives in Git or a false post-filter claim.
  Acceptance: every encountered required source is accounted for, unavailable
    or ambiguous retrieval is owned, and post-filter checks are explicit.

- ID: `GENERATED-ARTIFACTS.4.1.4.3.1`
  Status: `done`
  Priority: P1 actual complete source custody and discovered lineage root cause.
  Goal: complete all-version/body/reference availability audit, verify legacy
    manual changelog and special first live-status seal, and root-cause the
    ordinal discontinuity discovered at compact-footer introduction. Preserve
    all old authored versions and distinguish modern/legacy reader scope.
  Acceptance: all source objects/references are accounted for with actual full
    byte identities, historical format limits are explicit and ordinal repair
    has a verified source lineage and immediate next owner.

- ID: `GENERATED-ARTIFACTS.4.1.4.3.2`
  Status: `done`
  Priority: P1 metadata accuracy before history candidate/further rotation.
  Defect: actual DOC0073/576deced5a8a347f66094397c111744bcc4280da replaces
    the manual footer saying32 rotations with a compact thirtieth notice and
    claims its exact e1e8e435 predecessor carries the twenty-ninth notice; that
    predecessor actually carries32. Current92 inherits this discontinuity.
    No predecessor body/digest is lost: all805 modern CH links match exact
    source facts. Verify all32 manual transitions before deriving the correct
    current ordinal; do not guess a replacement number or rewrite old evidence.
    Verified outcome: all32 manual predecessor states/ordered labels32..1,
    available full facts and exact earlier command lists match;63 compact
    transitions30..92 follow, so current actual total is95. The current
    label is corrected to95 with its predecessor's historical91 label (actual94)
    explained, preserving original immutable notices and all body facts.
  Goal: correct current ordinal metadata from verified complete lineage and
    document the original discontinuity. Preserve all dated/source bytes and
    old immutable notices; maintain future continuation and checked retrieval.
  Acceptance: independently counted transitions support the new current label,
    actual predecessor bytes remain exact, focused ordinal/retention/reader
    controls and committed-source preview pass; no live retirement or history
    rewrite. Close parent3 only after source audit and metadata repair commit.

- ID: `GENERATED-ARTIFACTS.4.1.4.4`
  Status: `done` — audit the pending push and preserve Git history
  Owner: REASONBRAID-POLICY-0113 after clean `9d54c955`.
  Activation: the director explicitly requested push preparation on December 4.
    The completed unread-mail selection commit is clean. The next product leaf
    `PEER-COLLAB.4.6.2.6.8.4.2` remains pending. Source-only index enforcement and
    the publication hold remain binding.
  Priority: P1 reviewable plan before history mutation/publication.
  Goal: establish the published boundary, identify generated objects in the
    unpublished range and preserve authored history. The director declined Git
    history rewriting. Prepare ordinary fast-forward verification under `.6`.
  Acceptance: verify the exact range and explain its source-only disposition.
    Record the preparation and authorization boundary in the book and runbook.

- ID: `GENERATED-ARTIFACTS.4.2`
  Status: `active` — one ordinary push authorized with existing generated history
  Owner: engineering, ordinary fast-forward preparation.
  Authority: on December 4 the director preserved history, greenlighted this
    push after hearing the exact blockers, and required later pushes to need
    no exception. The scope is the 515 audited path/blob pairs from published
    base `521c9c30` through `9d54c955`, with no new generated history after it.
  Acceptance: keep the exact local history, qualify the revision under `.6`,
    and perform the ordinary fast-forward and post-push monitoring. A
    confirmed publication consumes the exception.

- ID: `GENERATED-ARTIFACTS.4.3`
  Status: `done` — check generated artifacts across outgoing history
  Owner: REASONBRAID-POLICY-0114 after clean `9e360e46`.
  Goal: apply the existing artifact classification to each outgoing commit's
    new path/blob pairs, including paths removed before the current tip.
  Acceptance: refuse unapproved generated entries, accept the exact authorized
    prefix only against its audited origin base, and keep later commits
    in the same push and later pushes on the normal source-only path.

- ID: `GENERATED-ARTIFACTS.5`
  Status: `active`
  Goal: perform the due daily safe artifact cleanup, overwrite the cleanup record,
    and check README/claim/containment donor revisions as read-only inputs.
  Priority: this session after the active source-only workflow repair.

- ID: `GENERATED-ARTIFACTS.4.1`
  Status: `active`
  Goal: preserve or explicitly replace canonical history retrieval before any
    filtered-history candidate or publication. Rotation notices name predecessor
    commit/blob identities; rewriting ancestors invalidates commit addresses,
    while authored blobs need explicit preservation.
  Diagnosis: rotate_changelog.render_footer emits `git show <commit>:<ledger>`;
    current CHANGELOG names predecessor e4d89b309372931989fc63f6a73fec449b4f8159.
    Local origin/main already contains all four derived documentation views.
    Tip deletion alone therefore does not resolve published artifact lineage,
    and an uncoordinated filter could strand authored ledger history.
  Acceptance: a concrete reviewed history plan demonstrates source/document
    retrieval after filtering, preserves authored work and unique source data,
    and identifies any unavailable historical replay. No published rewrite
    without explicit coordination and authority; generated maps stay out of Git.
  Priority: P1 dependency of4, before candidate acceptance or publication.
  Historical identity dependency: actual own Git history reuses DOC0311 in b2fe0540 (leaf PEER-COLLAB.4.3.2.2.2.3.4) and b7709ada (leaf .37.2). The checkpoint source recipe now selects the complete unit-plus-leaf subject and still refuses ambiguity. Preserve both authored histories and audit historical retrieval selectors for this namespace collision before filtering; never pick the first bare-unit match or collapse distinct sources.
  Registry lineage dependency: docs/registry_baseline_adjudications.md retains the old authored30/17,29/16,27/14,18/6 and17/0 judgments. The new provider supports only current fixed R1130/read and R1119/write epochs. Before filtering, recover any required older measurement through its authored source and detector version or disclose unavailable replay; never retain/reintroduce old TSV output blobs as source.
  Historical replay dependency: adjudication's maintained native initializer requires HEAD c77b0cd2, while its authored original-fixture recipe selects later R0759. The named-unit resolver searches HEAD ancestry: targeted Git reads confirm R0759 is available from current HEAD and absent from that BASE ancestry. Provide an explicit preserved authored-source retrieval/restoration path before fresh historical native replay; never relax the BASE guard or restore a generated catalog blob as source. Current bounded source preparation succeeds, but does not qualify that missing full historical replay.

- ID: `GENERATED-ARTIFACTS.5.1`
  Status: `done`
  Priority: due daily maintenance at the clean POLICY0104 boundary.
  Goal: perform the November19 guarded artifact review through the published
    unchanged local driver/public censuses. Inspect all six Rust bin/log roots
    and top-level listings; protect cited evidence, active inputs and ambiguous
    data. Remove only100%-safe disposable outputs through their public guards.
    Overwrite the latest cleanup record and resume4.1.2 after a clean commit.
  Acceptance: consume all actual native receipts/full reports, inspect any
    proposed disposal and record concise outcomes/regeneration paths. No cargo
    clean, manual cluster deletion, off-volume output or other-repository write.

- ID: `GENERATED-ARTIFACTS.5.2`
  Status: `done`
  Owner: repo-local engineering; REASONBRAID-CLEANUP-0019 before changes/run.
  Activation: cleanb1aec816/R1474, normal27 checks0/316s/SELF145/PROJECT105,
    full log consumed/brief0/untracked. Node implementation remains format-only;
    PEER3.1 Rust test blocked by requested quiet window after5.77GiB refusal.
  Priority: required daily review under director8, last2026-11-19T20:45:45Z is
    now more than24h old. This concrete requirement permits the clean-boundary
    secondary task; history/donor-administration work remains deferred.
  Goal: run the unchanged November8 published recipe/November6 driver and public
    PG/browser/console guards; review all six Rust output roots and top-level
    bin/log names. Retire only100%-safe candidates through public guard paths,
    preserve cited/active/ambiguous inputs and record only concise outcomes.
    Overwrite latest cleanup clock, update book review/MEM and return PEER3.1.
  Acceptance: actual four command receipts/full outputs, independent exact
    byte/hash readback, all KEEP/candidate decisions and safe disposition.
    No cargo clean/manual cluster deletion/other-repo write or generated Git
    evidence; outputs remain ignored/root-derived/same-volume. Only read-only
    native OS process inspection/toolchain inputs cross the project volume.

- ID: `GENERATED-ARTIFACTS.5.3`
  Status: `done`
  Owner: REASONBRAID-CLEANUP-0020 before changes/run, after clean5546a25d/
    R1499 normal27 gates0/261s/full log/native0/brief0/untracked/empty porcelain.
  Priority: required daily review under director8; last2026-11-20T21:00:43Z
    is now more than24h old. Director24 keeps unrelated maintenance/history/
    donor administration deferred; return to PEER report child2 afterward.
  Goal: run unchanged published November8 recipe/November6 driver and public
    PG/browser/console guards, all six Rust bin/log roots and top-level names.
    Remove only100%-safe candidates through public guards, protect cited/active/
    ambiguous material, overwrite latest cleanup clock and keep outputs ignored.
  Acceptance: consume four actual native receipts/full outputs, independent
    byte/hash/path/KEEP readback and concise decisions/regeneration command.
    No cargo clean/manual cluster deletion/other-repo write or generated Git
    proof; only necessary read-only native process/toolchain input is external.


- ID: `GENERATED-ARTIFACTS.5.4`
  Status: `done`
  Owner: REASONBRAID-CLEANUP-0021 after clean83ceddf0/R1542, normal27
    gates0/135s/wrapper188.433s/full log/native0/actual Git/brief0/untracked/empty.
  Result: unchanged driver/all4 native commands0; independent full byte/hash/
    extent/KEEP/source readback0. Retained391 PG/40 browser-console fixtures,
    all6 Rust roots; no100%-safe candidate, removed0 paths/0 bytes.
  Priority: director8 required daily review; last2026-11-21T21:40:22Z is
    over24h old. Product window9.15 completed/committed first under director24.
  Goal: unchanged public November8 recipe/November6 driver, public PG/browser/
    console guards and six Rust/top-level bin/log listings. Remove only100%-safe
    candidates through public guards; retain cited/active/ambiguous evidence.
  Acceptance: actual four command receipts/full reports, independent exact
    byte/hash/extent/KEEP readback; latest-only cleanup clock, concise task/book
    review and normal COMMIT/brief0/clean. No cargo clean/manual cluster removal/
    other-repository write/generated Git proof. Return PEER9.16 after clean.


- ID: `GENERATED-ARTIFACTS.5.5`
  Status: `done`
  Owner: REASONBRAID-CLEANUP-0022 after clean dac43f74/R1581 normal27
    gates0/322s/wrapper382.746641s/full log/native0/brief0/untracked/exact empty.
  Priority: director2026-11-24 explicitly requests safe cleanup after reporting
    repository310.6GB/target307.6GB/6840 logs. Finish current verified product
    slice first; it is committed. Independent allocated-byte census follows.
  Goal: measure actual largest target populations, identify producer/consumer/
    citation/active-owner/repository boundaries, and retire every100%-safe
    regeneratable project output through reviewed no-follow/native guards.
    Preserve authored/unique/cited/active/ambiguous inputs, pinned runtime/assets,
    other repositories and required historical evidence. No cargo clean/manual
    PG deletion or reused historical operation namespace. Fresh same-volume
    ignored reports only; reuse published PG/browser/selective compiler guards
    or extend a current owned recipe only for a concrete uncovered safe cache.
  Acceptance: actual before/after allocated totals (hardlinks counted once),
    reviewed finite candidates/current native quiescence, full validation before
    unlink and exact residue/protected-input readback. Consume actual receipts,
    disclose logical/allocated/APFS limits and any retained blockers, update
    latest-only cleanup record/book/task/index/pointer and normal COMMIT/brief0/
    exact clean. Resume pending PEER-COLLAB.4.3.4.2.4.2.2.2 afterward.

- ID: `GENERATED-ARTIFACTS.5.5.1`
  Status: `done`
  Owner: REASONBRAID-CLEANUP-0022 before compiler operation changes/deletion.
  Goal: qualify and perform selective compiler-cache retirement across legacy
    deps/incremental and launcher-declared Cargo debug/release intermediates,
    preserving exact citations, hardlinks, unknown entries and named evidence.
  Acceptance: current native quiescence, frozen source/citation/manifest binding,
    no-follow same-volume/owner/repository guards, controls, full validation,
    per-unlink identity, exact residue/protection and before/after allocation.
    Update compiler-only cleanup record/book and commit before child2.

- ID: `GENERATED-ARTIFACTS.5.5.2`
  Status: `done`
  Owner: REASONBRAID-CLEANUP-0023 after clean5af8e05b/CLEANUP0022.
  Goal: inspect remaining large generated fixture populations for provably
    reproducible immutable payload copies while preserving original receipts,
    diagnostics, unique data, pinned inputs, active owners and other checkouts.
    Qualify uncited terminal ci-browser archive/runtime reduction under the
    existing keep-receipts rule with full pinned ZIP/runtime byte comparison,
    native inactivity and no-follow exact identities; retain ambiguous material.
  Acceptance: concrete producer/consumer/byte-source/liveness evidence and
    guarded finite retirement/residue or precise retained blockers. Final target
    allocation/cleanup record/book/normal clean commit before product resume.

- ID: `GENERATED-ARTIFACTS.5.6`
  Status: `done`
  Owner: REASONBRAID-CLEANUP-0024 after clean30f327ac/R1610 normal commit,
    brief0/untracked/exact empty; required PEER context validation remains pending.
  Priority: director8 daily cleanup due after2026-11-24T01:55:01Z, plus explicit
    safe target cleanup request. Public-service retry http-2 refused before spawn;
    latest RAM6.45GiB below8GiB. No concurrent own build/PG/runtime job.
  Goal: unchanged public daily review/PG/browser guards and six Rust/top-level
    bin/log listings, fresh ignored target/cleanup_2026-11-25 custody. Retire only
    qualified safe candidates; preserve cited/active/ambiguous evidence and warm
    compiler outputs needed by the immediate context service test. Do not repeat
    completed compiler/browser operations or reopen deferred history maintenance.
  Acceptance: consume all four native results/full reports and independently
    check receipt bytes/hashes/listing extents/KEEP reasons; qualified retirement
    and exact residue only if a public guard admits candidates. Latest-only clock,
    book/task/index/MEMORY, normal COMMIT/full result/brief0/exact empty, then
    recheck RAM for PEER-COLLAB.4.3.4.2.4.4.3.1.2 using fresh http-3.

- ID: `GENERATED-ARTIFACTS.5.7`
  Status: `done`
  Owner: REASONBRAID-CLEANUP-0025 after normal clean `2580da88`.
  Goal: run the due daily PostgreSQL, browser and Rust artifact review through
    the existing guards. Protect original evidence and active compiler outputs.
  Acceptance: read all four command receipts and full reports. Retire only
    candidates proven disposable by the applicable public guard. Update the
    cleanup clock and book, commit, and resume the system CLI service check.

- ID: `GENERATED-ARTIFACTS.5.8`
  Status: `active`
  Owner: engineering after clean `977b5d26`, the 500-commit policy.
  Goal: recover space from demonstrably regenerable ReasonBraid artifacts
    after the director reports a large `target/`. Preserve live service
    data and executables, warm CI intermediates, exact citations and
    retained native, browser, PostgreSQL and mutation-worktree evidence.
  Evidence: the completed `du -k -d 1 target` census reads 321310292 KiB,
    including 80756960 KiB in legacy debug and 47439292 KiB in the
    launcher-declared Cargo build root. The two populations need
    independent ownership and liveness checks.
  Acceptance: exact candidate and protected evidence, current native
    process and open-file checks, retirement only through a guarded
    operation, exact residue and same-method before/after size measurement.

- ID: `GENERATED-ARTIFACTS.5.8.1`
  Status: `done` — CLEANUP0026 fresh legacy scope and controls
  Owner: REASONBRAID-CLEANUP-0026 after clean `977b5d26`.
  Goal: prepare a fresh legacy compiler cleanup operation around the
    existing selective predicates and controls. Target the legacy
    debug deps and incremental roots while keeping current CI
    intermediates available. Use a fresh same-volume receipt namespace.
  Acceptance: verify the bounded population and test the fresh operation
    on disposable fixtures. Record the exact reviewed procedure before
    real removal.

- ID: `GENERATED-ARTIFACTS.5.8.2`
  Status: `done` — CLEANUP0027 qualified review kept all compiler files
  Owner: REASONBRAID-CLEANUP-0027 after clean `e4146b00`.
  Goal: retire only qualified candidates and measure the space recovered.
    Wait for the active shared-host work window and the native handle
    and resource checks before material disk work. Retain active and
    cited data. Update the cleanup clock after actual qualified review.

- ID: `GENERATED-ARTIFACTS.5.8.3`
  Status: `pending`
  Owner: engineering, shared legacy compiler link provenance.
  Trigger: a later approved artifact window or a concrete storage blocker.
  Observation: the December 3 review finds no eligible legacy compiler file.
    Almost every regular file has multiple filesystem links. The first
    representative per root does not match the same name under the current
    intermediate root. Identifying the remaining links needs its own census.
  Acceptance: determine which producers and maintained paths own the existing
    links. Estimate allocated savings before proposing any further guarded
    retirement. Preserve active caches, cited data and repository boundaries.

- ID: `GENERATED-ARTIFACTS.5.9`
  Status: `done` — CLEANUP0028 reduced eight PostgreSQL payloads
  Owner: REASONBRAID-CLEANUP-0028 after clean `2a59427e`.
  Goal: use the existing payload reducer for the eight stopped fixtures
    discovered on December 3. Preserve their diagnostics and runner receipts.
  Acceptance: prove the selected root stays inside `target/pg-tests`. Read
    the fresh guard result, reduce only reproducible PGDATA payload as
    authorized and verify exact surviving evidence and residue. Update the
    cleanup clock and book with the scope and actual result.

- ID: `GENERATED-ARTIFACTS.5.10`
  Status: `done` — remove the completed mailbox test's synthetic state
  Owner: REASONBRAID-CLEANUP-0029 after clean `ba09c718`.
  Goal: census the local Rust artifact roots and retire the finished
    R1755 loopback reproduction's synthetic state when its exact ownership
    is verified. Preserve authored reproduction and cited evidence.
  Acceptance: check both compiler layouts and the fixture residue, remove
    only verified disposable files and save the current cleanup date.
    Resume `PEER-COLLAB.4.6.2.6.8.3` after the normal clean commit.

- ID: `GENERATED-ARTIFACTS.5.11`
  Status: `done` — complete the December 5 safe artifact review.
  Owner: REASONBRAID-CLEANUP-0030, after clean `bff9178e`.
  Scope: recheck the project root and both Rust artifact layouts for
    disposable logs and binaries. Confirm residue from this verification
    slice. Retain active build products and material needed for replay.
  Acceptance: record the census and verified removals, if any, in the
    latest-only cleanup record and building annex. Resume `.6.17.5.57`
    after the cleanup commit.

- ID: `GENERATED-ARTIFACTS.4.1.1`
  Status: `done`
  Priority: P1 ledger retrieval foundation before notice/history migration.
  Goal: Retrieve the three canonical ledgers' authored predecessor snapshots by
    their existing content-addressed blob IDs, verifying complete byte/line/
    record/SHA identity without depending on the old predecessor commit address.
    Add a bounded read-only public entry and focused malformed/missing/changed
    source controls; support the current notices without rewriting old records.
    Keep generated receipts/indexes out of Git and read no historical Python.
  Acceptance: all three actual predecessor readbacks match full Git source bytes;
    malformed/ambiguous notice, wrong ledger/object/type/size/digest and unavailable
    source refuse. No Git writes/history rewrite, runtime qualification or bulk
    persisted mapping is inferred; new flat namespace is explicitly reviewed.
  Source finding: current footers already carry both predecessor commit and
    authored blob identity. Path-only artifact filtering changes the commit
    graph but can preserve every authored ledger blob byte-for-byte. Use the
    existing blob addresses rather than introducing a generated commit map.
    Actual read-only Git probe matches all three complete bodies/SHA256 to their
    legacy commit reads (94849/74685/54145 bytes); local diagnostic output stays
    ignored at target/authored-ledger-history-bejoe99n/.

- ID: `GENERATED-ARTIFACTS.4.1.2`
  Status: `done`
  Priority: P1 immediately after the reader, before any history candidate.
  Goal: Migrate current ledger notices, producer and documented retrieval to
    stable authored blob custody; preserve every record/permanent status byte
    and legacy notices. Inspect the saved PEER footer-projection defect before
    changing rendered footer sizes; keep preview/apply accounting coherent.
    Repair the finite original ordinal formatter before rotation100 while
    preserving all old labels and refusing malformed chains.
  Defect: P1 resolved by4.1.2.1 — the original canonical project_env call
    ordinal_word(100) raised KeyError100 at changelog rotation92. The finite
   20..90 tens lookup caused this upcoming failure. Child1 preserves old labels,
    adds numeric100th+ continuation and strict refusal controls;19 focused
    controls pass before notice migration or further rotations.
  Acceptance: actual current notice readbacks and focused producer/retention/
    accounting/ordinal controls pass; no cap increase, record loss, generated
    map, original-history mutation or uncoordinated published rewrite.

- ID: `GENERATED-ARTIFACTS.4.1.2.1`
  Status: `done`
  Priority: P1 ordinal failure before any further rotation.
  Goal: repair actual ordinal100 KeyError, preserving every1..99 spelling and
    continuing with canonical numeric ordinal labels from100 onward. Reject
    invalid types/nonpositive values and malformed numeric chain labels before
    any write; preserve first/bootstrap/continuation behavior and old notices.
  Acceptance: real public private-file99→100→101 continuation plus large-value,
    spelling/round-trip/refusal controls pass; existing permanent status and
    losslessness controls stay green. No live ledger rotation/history rewrite.
  Defects: P1 resolved here; reproduced in the new canonical bank before the fix:
    ordinal100 and larger values KeyError; dangling twenty- silently parses20;
    malformed numeric notices can make --bootstrap return0 and restart the
    chain because the old letters-only regex misses them. Also refuse duplicate
    or damaged existing footer labels instead of treating them as chainless.
    All reproductions use isolated target files; repair in this leaf before
    further rotation/migration. Native1/11 failures/27 errors retained at
    target/script-controls-failures/failure-vobns0ft/.

- ID: `GENERATED-ARTIFACTS.4.1.2.2`
  Status: `done`
  Priority: P1 exact accounting before rendered notice changes.
  Goal: use the same rendered candidate for public preview/apply/cut selection;
    reproduce the retained R1452 exact6B discrepancy and preserve whole records,
    permanent status, derived headroom and all unchanged thresholds. Coordinate
    closure of the saved PEER projection leaf with one canonical repair record.
  Implementation owner: PEER-COLLAB.4.4.6.4.3.4.3.4.5.4.3.1, safety child1 /
    R1453 then exact projection child2 / R1454;
    dependency complete with focused checks/retained witness and all3 actual
    read-only previews. This node records the canonical PEER repair, not a
    second implementation record.
  Acceptance: rendered growth/shrink/boundary and retained witness controls show
    exact byte/headroom agreement and honest refusal when no safe target exists.

- ID: `GENERATED-ARTIFACTS.4.1.2.3`
  Status: `done`
  Priority: P1 notice migration after ordinal/accounting repairs.
  Goal: switch current canonical notices and future producer output to existing
    authored blob retrieval with full content facts; preserve every dated and
    permanent status byte and legacy source chain. Align book/public examples.
  Acceptance: all three current predecessor bodies remain exact and new notices
    read through the checked reader; no map/generated archive/history rewrite.
  Defect: P1 current notice ownership correction scheduled here before history
    filtering — actual R1452 ced826da source footer uses the old silent unrelated
    SIGNOFF-REPAIR.11.4.1.6 fallback. R1453 removes that producer fallback; retain
    the immutable original as historical evidence and correct current notices'
    author/owner metadata only from actual task/source lineage while migrating
    their retrieval. Original source/body/record identities must stay exact.

- ID: `GENERATED-ARTIFACTS.4.1.2.3.1`
  Status: `done`
  Priority: P1 immutable complete source identity before notice migration.
  Goal: bind producer metadata to one immutable authored Git source, check
    native failures/type/size, preserve complete UTF8/newline bytes and share
    the existing bounded read-only Git primitive with the ledger reader.
    Reproduce mixed HEAD reads before repair; preserve current source behavior
    and all source/permanent/target/ordinal protections. No old Python execution,
    generated maps, history/ref writes or live rotation.
  Acceptance: actual three complete current source readbacks match independent
    Git objects, meaningful source/race/encoding/bound/refusal controls pass and
    native preview/reader behavior remains valid. Keep finite source-read bounds
    and the source-only/publication limits explicit.
  Defect: P1 resolved here — the original producer separately
    reads HEAD, HEAD:ledger blob and HEAD:ledger text. Controlled HEAD advances
    return blob6384cfe4015fde906a0025c869acbfe774826cb8 with SHA256 of different
    bytes, so the checked reader would refuse that notice. Native0 probe driver
    target/ledger-source-identity-yyz2y29w/before.json records the actual three
    symbolic calls/mismatch; no real ref/object writes occurred. Pin one
    immutable commit and validate the actual blob before declaring its facts.

- ID: `GENERATED-ARTIFACTS.4.1.2.3.2`
  Status: `done`
  Priority: P1 current/future stable notices after source-identity foundation.
  Goal: switch retrieval to the existing authored blob identity and correct the
    current notices' owner fields from actual full task/unit/source lineage.
    Inspect all three last rotations; preserve every dated/permanent section,
    ordinal, source-body identity and legacy notice support. Update reader and
    producer controls/examples so no native check needs the legacy commit ID.
  Acceptance: real before/after complete predecessor bytes remain equal, new
    notices read through the checked entry, focused controls and exact previews
    pass without any live retirement, generated map or historical rewrite.
  Owner adjudication for the current notices: each full bold ordinal has one
    introducing commit and that commit's complete footer equals today's footer.
    Correct CHANGELOG to PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.3.1 from R0874 /
    cdc46aa5eee360a9baa2b8e3a5216f5ee610671a; DEV_NOTES to
    PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.2.2.1 from R0884 /
    3cc0463624f35948f3dd3eefa820de69aacb8c66; LIVE_STATUS to
    PEER-COLLAB.4.4.6.4.3.4.3.4.5.4.3 from R1452 /
    ced826da3804149cf5a929ddb6c682886d6611b6. All displayed the unrelated
    SIGNOFF-REPAIR.11.4.1.6 fallback before POLICY0107; corrected current metadata
    retains the original predecessor identities. Preserve original immutable source blobs;
    these are reviewed current owner corrections, not a generated history map.

- ID: `GENERATED-ARTIFACTS.4.1.3`
  Status: `done`
  Priority: P1 historical source availability before filtering.
  Goal: Inspect actual full-subject resolvers and the adjudication BASE/R0759
    dependency. Preserve required authored fixture/declaration inputs independently
    of legacy ancestor commit addresses and demonstrate source restoration with
    the original BASE guard intact. Identify unavailable full historical replay
    without promoting source-only preparation or stored generated JSON as proof.
  Acceptance: meaningful real source/retrieval controls distinguish the requested
    epoch, absence and ambiguity; authored inputs remain available and no frozen
    native or existing evidence guard is weakened.
  Scoped implementation: explicit immutable source-history tip for authored
    recipe retrieval, with exact full unit/leaf subjects for DOC0304 and R0759.
    Reproduce HEAD-at-BASE absence and demonstrate standalone restored source
    bytes through later authored history; retain native BASE guard and all old
    banks unchanged. No full historical native restoration claim.
  Defect: P1 retrieval path resolved here — R0759 fixture is not reachable from
    required original BASE c77b0cd2. Explicit immutable later-history retrieval
    now reconstructs exact source/patch without changing BASE/native guards;
    full historical source/build/bank restoration remains unavailable and must
    be carried explicitly in4.1.4/6, not inferred from this source-only result.

- ID: `GENERATED-ARTIFACTS.4.1.4`
  Status: `active`
  Priority: P1 closure and concrete history plan before4.
  Goal: Audit maintained historical identity selectors for the real DOC0311
    collision; preserve both distinct leaves. Establish older registry measurement
    source/detector availability or state exact replay limits. Document source/
    ledger preservation and all required post-filter checks, inspect publication
    boundaries and coordinate any already-published rewrite explicitly.
  Acceptance: concrete reviewable plan and focused retrieval outcomes preserve
    authored work and unique data; generated maps/proof payloads stay ignored.
    No claim that tip deletion purges history, and no published rewrite or push
    before required authority and full verification.

- ID: `GENERATED-ARTIFACTS.6`
  Status: `pending`
  Owner: engineering, exact-revision pre-push and remote qualification.
  Goal: after the read-only publication boundary audit, run the full clean
    regeneration/checkpoint/gates plus make schemas on the
    same revision before any authorized publication, then consume actual remote
    CI/schema artifact download. Request a quiet host if needed.
  Acceptance: actual complete logs/native receipts and clean source-only index;
    distinguish unavailable historical replay and every unqualified feature.
  Priority: requested push preparation. Complete local verification on the
    original clean history. The publication decision under `.4.2` is separate.

- ID: `GENERATED-ARTIFACTS.6.1`
  Status: `pending`
  Goal: resolve the four existing node-library dead-code warnings before the
    deferred strict-lint checkpoint, by completing their owned callers or removing
    obsolete code with focused verification; do not suppress the warnings.
  Diagnosis: server schema baseline Cargo test compiles the node dependency and
    warns for MailboxSourceProcess::control_published,
    MailboxInputDirectories::source_metadata, MailboxSourceReadyData::response_bytes
    and MailboxInputFiles::source_metadata. PEER-COLLAB's November12 record already
    acknowledges four in-progress library warnings; source migration changes none
    of these methods. Check the existing feature plans before choosing removal.
  Priority: P2 prerequisite of .6's strict lint, after source-only implementation.
  Acceptance: the four warnings are absent for the same native build and strict
    lint passes at .6; preserve any still-required feature behavior and task ownership.

- ID: `GENERATED-ARTIFACTS.6.2`
  Status: `pending`
  Goal: repair STORAGE-LOCALITY's Python multiline-call false positive while
    preserving real missing-dir refusals and its Rust/shell/exception checks.
  Diagnosis: check_storage_locality.sh tests only the line containing the
    tempfile call. A TemporaryDirectory call with dir=local_directory(ROOT,...)
    on the next line is correctly local but is reported as ambient. The first
    POLICY0011 commit is blocked after the complete instrument bank passes.
  Reproduction: a valid multiline call with an explicit repository-local dir;
    target/source-review-migration_2026-11-19/commit.log retains the actual failure.
  Priority: P3 before final6; the equivalent supported call form unblocks3.1.1.
    The general scanner repair needs its own focused parser/control review;
    no locality exception or threshold relaxation is authorized.
  Acceptance: valid multiline dir= calls pass, truly absent dir= calls refuse,
    and existing Rust/shell classifications and stale-exception checks remain.

- ID: `GENERATED-ARTIFACTS.6.3`
  Status: `done` — strict node library lint passes for source cleanup readiness.
  Owner: REASONBRAID-REPAIR-1759 after clean `eb91c5cd`.
  Reproduction: the complete checkpoint on `eb91c5cd` passes the workspace
    build and stops in `02-check`. Clippy rejects the boolean match over
    `GuestSystemSourceCallCustody` in `cleanup_ready`.
  Priority: P1 pre-push blocker. Preserve the existing cleanup predicate.
  Acceptance: the same custody variants match, focused strict lint passes,
    and the clean checkpoint restarts after the repair commit.

- ID: `GENERATED-ARTIFACTS.6.4`
  Status: `done` — strict workspace lint passes after the test repairs.
  Owner: REASONBRAID-REPAIR-1760 after clean `9f3ab05b`.
  Reproduction: the checkpoint reaches the CLI mailbox integration test in
    `02-check`. Clippy rejects an unnecessary cloned role in a slice assertion.
    The next strict pass reaches the CLI library tests and rejects an extra
    borrow of the test repository root in `strip_prefix`.
    The server's `node_channel` test compilation then reports redundant
    borrows in the accounting assertion and the Task startup log path.
    The server library test target also rejects the placement of unit tests
    before the published schema helpers.
    The node library test target reports module ordering, guards with explicit
    `drop` before `await`, redundant references, and a publisher test fixture
    whose already-waited child is moved out afterward.
  Priority: P1 pre-push blocker.
  Acceptance: preserve the assertions and pass the exact all-target strict
    lint command before restarting the clean checkpoint.

- ID: `GENERATED-ARTIFACTS.6.5`
  Status: `done` — four node journal cases pass on migration 20.
  Owner: REASONBRAID-REPAIR-1761 after clean `b2f8f237`.
  Reproduction: the workspace build, format and lint pass. The full Rust test
    stage executes 132 targets with 2,245 passed, 15 failed and 223 ignored.
    Four journal integration assertions expect version 19 on fresh journals
    even though migration 20 has already applied. The remaining eleven cases
    belong to `.6.6`–`.6.9`.
  Priority: P1 pre-push blocker.
  Acceptance: prove the four existing cases reach and pass their behavioral
    assertions with a freshly migrated version 20 journal.

- ID: `GENERATED-ARTIFACTS.6.6`
  Status: `done` — current node-channel example and window checks pass.
  Owner: REASONBRAID-REPAIR-1762 after clean `7252f74f`.
  Reproduction: three server library cases fail against the served 8–9 window.
    Enrollment controls expect 7–8, and the book-example decoder does not
    recognize the channel-9 context capture request.
  Priority: P1 pre-push blocker.
  Acceptance: each current example goes through its actual message decoder.
    Exercise current 8 and 9 enrollment along with refusal outside the window.

- ID: `GENERATED-ARTIFACTS.6.7`
  Status: `done` — historical schema bytes and current wording are verified.
  Owner: REASONBRAID-REPAIR-1763 after clean `6b8e74ae`.
  Reproduction: two server library preservation checks reject differing
    `WorkKind` and `target_event_id` descriptions between historical and
    current schema exports. The producer at the preserved channel-8 source
    `7afc8140` already sends a challenge event ID, and the same dispatch code
    does so today. `c8efd724` corrected the current descriptions only.
  Priority: P1 pre-push blocker.
  Acceptance: identify the actual historical and current behavior, preserve
    the frozen schemas and test the legitimate compatibility boundary exactly.

- ID: `GENERATED-ARTIFACTS.6.8`
  Status: `done` — documented tenant transfer grants cover broadcast receipts.
  Owner: REASONBRAID-REPAIR-1764 after clean `079ce533`.
  Reproduction: both grant inventories omit `mailbox_broadcast_receipts`,
    which the source transfer manifest carries. The documented restricted role
    setup is incomplete for export and import.
  Priority: P1 pre-push blocker.
  Acceptance: prove the documented grants match the exact carried tables and
    verify transfer through the owned PostgreSQL runner.

- ID: `GENERATED-ARTIFACTS.6.9`
  Status: `done` — ordinary skips and four live context captures are verified.
  Owner: REASONBRAID-REPAIR-1765 after clean `5cc8ae73`.
  Reproduction: four `node_channel` integration tests panic when the regular
    Rust gate deliberately clears `DATABASE_URL`. Each fails at fixture setup.
  Priority: P1 pre-push blocker.
  Acceptance: honor the regular test's database-absent convention and verify
    all four cases run through the live owned PostgreSQL suite.

- ID: `GENERATED-ARTIFACTS.6.10`
  Status: `done` — focused controls pass against both reviewed collector sources.
  Owner: REASONBRAID-REPAIR-1766 after clean `38256606`.
  Reproduction: the complete checkpoint passes build and Rust, then its Python
    stage reports three errors and one failure among 2,155 tests. All four
    failures reach the same stale comparison in `collector_contract`. R0093
    preserved native `run`, `pin` and `save` while adding baseline predecessor
    and bank checks. The current collector still equals that reviewed source.
  Priority: P1 pre-push blocker.
  Acceptance: prove the baseline guards against exact R0093 authored source and
    continue to prove the repair collector against DOC0305. Reject mutations on
    both sides and run the actual source-only preflight with the archive absent.

- ID: `GENERATED-ARTIFACTS.6.11`
  Status: `done` — all 29 live node-work cases pass.
  Owner: REASONBRAID-REPAIR-1767 after clean `f68530ce`.
  Reproduction: the clean checkpoint passes Rust and all 2,155 Python tests,
    then the owned PostgreSQL `node_work` target fails two of 29 tests. The
    corrected work result and known-failure cases still send channel 7.
  Priority: P1 pre-push blocker.
  Acceptance: prove the work report and failure receipts through the current
    previous channel, and keep the retired version refusal and all original
    accounting assertions. Record the current window in the book.

- ID: `GENERATED-ARTIFACTS.6.12`
  Status: `done` — the private custody and broadcast transfer controls pass.
  Owner: REASONBRAID-REPAIR-1768 after clean `73942c78`.
  Reproduction: the complete checkpoint passes Rust and Python and reaches
    the composed mailbox transaction control in `04-pg-demo`. The control
    counts twelve tables by the `mailbox_` prefix but the portable bundle
    now also contains `mailbox_broadcast_receipts`.
  Priority: P1 pre-push blocker.
  Acceptance: prove twelve populated private custody tables and an empty
    broadcast receipt table in this fixture. Preserve exact round-trip and
    local ownership assertions. Verify populated broadcast receipt transfer
    through its existing independent case.

- ID: `GENERATED-ARTIFACTS.6.13`
  Status: `done` — Rustix and URL notices clear, and both focused tests pass.
  Owner: REASONBRAID-REPAIR-1769 after clean `83ff0e01`.
  Reproduction: the advisory preview reports RUSTSEC-2026-0486 and
    RUSTSEC-2026-0592 for the locked Rustix and URL packages. The official
    registry supplies patched versions compatible with current requirements.
  Priority: P1 pre-push blocker.
  Acceptance: update the narrow lock selection, verify those advisories clear
    and check the filesystem inspection and input URL entry points.

- ID: `GENERATED-ARTIFACTS.6.14`
  Status: `done` — MCP 3.11.0 clears all three notices and passes stdio controls.
  Owner: REASONBRAID-REPAIR-1770 after clean `93bf6713`.
  Reproduction: the preview refuses RMCP 3.2.0 for RUSTSEC-2026-0457,
    RUSTSEC-2026-0461 and RUSTSEC-2026-0462. RMCP 3.12.1 introduces Jiff 1
    alongside the existing Jiff 0.2. The duplicate gate refuses that candidate.
    Select a patched release compatible with the complete dependency graph.
  Priority: P1 before publication.
  Acceptance: update the SDK and its macro dependency with the supported
    features, preserve the served protocol and six tools through initialized
    STDIO, and update the dependency ledger and book.

- ID: `GENERATED-ARTIFACTS.6.15`
  Status: `done` — source-only Faster Hex uses Heapless 0.9.4 and clears all nine notices.
    Upstream retirement `.6.15.1` is deferred until a compatible release.
  Owner: REASONBRAID-REPAIR-1771 after clean `fa84511e`.
  Reproduction: nine RustSec notices RUSTSEC-2026-0574 through
    RUSTSEC-2026-0582 attach to Heapless 0.8 via faster-hex 0.10.1 and Gitoxide.
    Gitoxide 0.91 removes Heapless 0.8 but introduces four denied duplicate
    package versions and an incompatible classified-transport interface.
    The existing Gitoxide consumers both select the standard-library Faster
    Hex API. The affected Heapless dependency belongs to its allocator-free
    implementation. Keep the existing transport profile and own one
    source-only Faster Hex compatibility patch with the fixed Heapless version.
  Priority: P1 before publication.
  Acceptance: remove affected Heapless from the resolved Gitoxide path.
    Verify local Git evidence and classified network transport contracts.
    The normal commit hook also exposes a licence-audit assumption that all
    tracked manifests carry the top-level grant. Verify excluded local
    Cargo patches against their own tracked licence texts and preserve the
    uniform grant for the first-party manifests. Keep dependency provenance
    in the existing book and task record.

- ID: `GENERATED-ARTIFACTS.6.15.1`
  Status: `deferred` — retire the local Faster Hex compatibility patch.
  Owner: engineering, deferred to a compatible upstream package graph.
  Trigger: a published Gitoxide and transport pair admits the fixed Faster
    Hex path and the workspace's base64 and parking_lot families, or the
    published Faster Hex 0.10 line adopts the fixed Heapless dependency.
  Priority: P2 dependency maintenance after the pre-push repairs.
  Acceptance: remove the workspace patch and vendored source only after the
    unmodified dependency gates and focused evidence controls pass again.

- ID: `GENERATED-ARTIFACTS.6.16`
  Status: `done` — fixed bundled SQLite passes the journal and PostgreSQL controls.
    The broader SQLx upgrade `.6.16.1` is deferred to its own review.
  Owner: REASONBRAID-REPAIR-1772 after clean `a514bdc1`.
  Reproduction: RUSTSEC-2026-0459 rejects libsqlite3-sys 0.30.1. The current
    SQLx 0.8 constraint excludes the fixed range. The official SQLx 0.9.1
    publication admits libsqlite3-sys 0.39 and 0.40, but changes the dynamic
    SQL API across the product's PostgreSQL and journal callers. This
    publication repair retains the 0.8 driver API with a source-only SQLite
    patch. This leaf also owns explicit duration typing for the published
    migration measurement that the storage-locality hook misclassifies, the
    mandatory final newline in the Apache notice, and disambiguation of the
    private SQLite worker source filename from the node worker's filename.
  Priority: P1 before publication.
  Acceptance: retain one SQLx graph, use a patched bundled SQLite, and verify
    existing node journals and PostgreSQL entry points, migrations and
    transactions. Schedule the upstream 0.9 migration with a separate audited
    dynamic query review.

- ID: `GENERATED-ARTIFACTS.6.16.1`
  Status: `deferred` — upgrade the SQLx family and retire the SQLite driver patch.
  Owner: engineering, deferred to a dedicated query migration.
  Trigger: an upstream patch admits the fixed SQLite release on the 0.8
    driver line, or a separately scheduled SQLx 0.9 migration reviews dynamic
    queries and PostgreSQL connection options.
  Priority: P2 dependency maintenance after publication.
  Acceptance: preserve the typed bindings and identifier selection, verify
    both database drivers, and remove the source patch when the patched
    bundled SQLite and normal dependency gate continue to pass.

- ID: `GENERATED-ARTIFACTS.6.17`
  Status: `active` — remove the unmaintained Chrono dependency in its child slices.
  Owner: engineering, after the compatible dependency repairs.
  Reproduction: RUSTSEC-2026-0543 affects all published Chrono versions. The
    resolved graph includes direct date handling, SQLx date features and
    several third-party consumers. The known direct source sweep finds
    Chrono types or imports in 344 Rust files.
  Priority: P1 before publication.
  Acceptance: schedule the maintained timestamp migration in bounded slices,
    including separately owned third-party hard requirements. Preserve
    persisted timestamp reads, serialized contracts, ordering, precision and
    schema exports. The normal dependency gate must accept the full graph.

- ID: `GENERATED-ARTIFACTS.6.17.1`
  Status: `done` — remove the PDF extractor's unused date integrations.
  Owner: REASONBRAID-REPAIR-1773 after clean `61b49667`.
  Reproduction: `cargo tree --locked -i chrono` shows a direct edge from
    `lopdf`. Its defaults enable Chrono and Jiff date types, while the R2
    worker calls its document loader, text extractor and PDF object APIs.
  Acceptance: select `lopdf`'s existing Rayon and Time features explicitly,
    remove only its Chrono and Jiff dependency edges, and preserve the PDF
    text and named refusal controls under the published R2 contract.

- ID: `GENERATED-ARTIFACTS.6.17.2`
  Status: `done` — remove the structured Atom parser's Chrono path.
  Owner: engineering, after `.6.17.1`.
  Acceptance: use a maintained parser path that preserves the R2 feed output,
    sanitization, limits and named refusals through the actual extractor.

- ID: `GENERATED-ARTIFACTS.6.17.2.1`
  Status: `done` — pin existing Atom compatibility at the worker boundary.
  Owner: REASONBRAID-REPAIR-1774 after clean `4deeb185`.
  Reproduction: the stdio tests cover plain text and a malformed feed. The
    installed path also returns ordered rich-content chunks, decodes legacy
    XML encodings, accepts common legacy dates, and refuses unreadable dates
    and unsupported Atom text types.
  Acceptance: add focused controls through the actual worker binary for the
    observed inputs and outputs, retaining the existing success and refusal
    controls. Own changes to the integration test harness and book guidance.

- ID: `GENERATED-ARTIFACTS.6.17.2.2`
  Status: `done` — replace the Atom parser's Chrono path in the R2 worker.
  Owner: REASONBRAID-REPAIR-1775 after clean `c7a30567`.
  Scope: reuse the existing Quick XML reader and Time date types. Preserve
    the worker's Atom text projection, XML encoding and type/date refusals.
    Own a source comparison against the retained baseline worker and its
    existing compatibility controls. Remove the three duplicate skips made
    stale by removal of the Atom parser's builder dependencies.
  Acceptance: remove both Atom dependency edges to Chrono and preserve the
    recorded text, XHTML, character encoding, date and refusal behavior. Keep
    Quick XML's shared encoding feature enabled for the existing RSS route.

- ID: `GENERATED-ARTIFACTS.6.17.3`
  Status: `done` — remove the MCP SDK's Chrono requirement.
    Removing the Git date patch is deferred under `.6.17.3.1.1`.
  Owner: engineering, after the extractor dependency slices.
  Acceptance: verify the normal six-tool stdio profile and existing
    initialization and result contracts with a single accepted dependency graph.

- ID: `GENERATED-ARTIFACTS.6.17.3.1`
  Status: `done` — converge the existing Git date dependency on Jiff 1.
    Removing this compatibility patch is deferred under `.6.17.3.1.1`.
  Owner: REASONBRAID-REPAIR-1777 after clean `9bffae38`.
  Reproduction: after the PDF feature change, `cargo tree -i jiff` identifies
    `gix-date 0.16.0` as the sole direct consumer of Jiff 0.2. The latest
    official MCP SDK has optional Chrono and requires Jiff 1. Recent
    `gix-date 0.19.0` uses Jiff 1, while the existing Gitoxide graph requires
    the 0.16 driver API.
  Acceptance: select Jiff 1 using the verified 0.16 driver source and the
    existing local patch discipline. Preserve the supported Git date and
    acquisition paths under the existing duplicate and licence checks.
  Scope: adapt renamed Jiff APIs while preserving `gix_date::Zoned` and
    `Time::to_zoned` for the current Gitoxide callers. Disambiguate the
    driver's private `git.rs` filename from the production server's file.
    Use the offered Apache-2.0 option for the local patch, carry the canonical
    distribution text, mark the modified files and retain both published notices.

- ID: `GENERATED-ARTIFACTS.6.17.3.1.1`
  Status: `deferred` — retire the local Gix date compatibility patch.
  Owner: engineering, paired with the dedicated Gitoxide upgrade.
  Trigger: a published driver compatible with the supported Gitoxide
    family selects Jiff 1, or a separately qualified Gitoxide update fits
    the dependency policy and the classified HTTP API.
  Priority: P2 dependency maintenance after publication.
  Acceptance: remove the local patch and preserve the Git date and source
    acquisition controls with the same single Jiff dependency family.

- ID: `GENERATED-ARTIFACTS.6.17.3.2`
  Status: `done` — select the MCP SDK release with Chrono disabled.
  Owner: REASONBRAID-REPAIR-1778 after clean `aa18623b`.
  Scope: upgrade `rmcp` and `rmcp-macros` through the declared stdio feature
    set. The current protocol fallback and the existing SQLx and test date
    consumers keep their separate owners. Refresh the MCP entry in the
    canonical external dependency ledger for the verified SDK and macros.
  Acceptance: select the verified `rmcp` release and matching macros,
    retain the stdio transport and exact initialization profile, and verify
    the focused tool and stdio tests. Confirm no duplicate date dependency.

- ID: `GENERATED-ARTIFACTS.6.17.4`
  Status: `done` — remove the A2A SDK's Chrono requirement.
  Owner: REASONBRAID-REPAIR-1779 after clean `118caaeb`.
  Reproduction: the crates.io index lists mandatory Chrono in all seven
    `a2a-lf` releases through `0.4.3`. The locked `0.3.0` core has two
    timestamp fields and generates one error metadata timestamp.
  Scope: patch the locked SDK core from the published archive, retain the
    original Apache grant, and replace the timestamp dependency. Check the
    legacy JSON representations and the facade's message and ID mapping.
    The transport qualification remains owned by `SIGNOFF-REPAIR.6.3.2`.
  Acceptance: retain the §9.7 supported serialization profile, check the
    timestamp fields and error envelope, and remove the SDK's Chrono edge.
  Result: the verified `0.3.0` core now uses Time `0.3.55`. Jiff rejected the
    protocol's maximum UTC instant because it reserves room for applying any
    offset. Both protocol endpoints are covered by the final focused check.
    The workspace date migration remains active under `.6.17.5`.

- ID: `GENERATED-ARTIFACTS.6.17.4.1`
  Status: `deferred` — retire the local A2A timestamp patch.
  Owner: engineering, paired with the dedicated A2A qualification.
  Trigger: an official SDK release provides the required core types without
    Chrono, or the first product surface takes the dedicated A2A upgrade.
  Priority: P2 dependency maintenance after publication.
  Acceptance: select a published pin, retain the checked wire and ID controls,
    and qualify any new transport under `SIGNOFF-REPAIR.6.3.2`.

- ID: `GENERATED-ARTIFACTS.6.17.5`
  Status: `active` — migrate workspace timestamps, schema and SQLx codecs.
  Owner: engineering, after the completed A2A patch at `3d66f640`.
  Acceptance: split workspace consumers by clock and persistence boundary,
    verify historical and new data before switching each consumer, then
    remove the final Chrono edge and pass the normal advisory gate.

- ID: `GENERATED-ARTIFACTS.6.17.5.1`
  Status: `done` — establish the UTC output boundary and migrate release signing.
  Owner: REASONBRAID-REPAIR-1780 after clean `3d66f640`.
  Reproduction: release generation uses `Utc::now().to_rfc3339()` inside
    the signed JSON. The mailbox controls exercise the extended years
    `-262143` and `+262142`. The independent Python input reader accepts
    calendar seconds of 60 and preserves ordering at nanosecond precision.
  Scope: add a Time-backed UTC representation for the existing instant
    range and fraction widths. Migrate the normal release-manifest generator
    first. Keep its saved `created_at` field as a string so verification and
    re-signing preserve the original bytes.
  Acceptance: compare UTC output with the original Chrono formatter on
    ordinary, extended, epoch and leap-second instants, then exercise the
    manifest generation, verification and re-sign entry points. Keep parser,
    schema and SQLx work under the parent for later slices.

- ID: `GENERATED-ARTIFACTS.6.17.5.2`
  Status: `done` — preserve JSON timestamp parsing and schema representation.
  Owner: REASONBRAID-REPAIR-1781 after clean `eca3a72a`.
  Scope: establish the UTC timestamp input codec for older and current wire
    forms. Keep chronology and distinguish an invalid timestamp from an
    absent field. Use the codec and existing `date-time` schema projection
    at the prepared mailbox reservation boundary. Retain the current Rust
    field types during this slice so other consumers can move independently.
    Check the A2A adapter's Time parser for the same calendar delimiter
    rule. The pinned parser skips the separator byte without checking it.
  Acceptance: check canonical `Z`, offsets, fractional precision, leap
    seconds, both extended-year endpoints and invalid values against the
    previous representations. Verify the supported schema with an affected
    first-party DTO before replacing the remaining fields.

- ID: `GENERATED-ARTIFACTS.6.17.5.3`
  Status: `done` — retire the MCP crate's direct Chrono edges.
  Owner: REASONBRAID-REPAIR-1782 after clean `792087e4`.
  Scope: move the MCP round-trip test's clock to Time and remove the
    direct SQLx Chrono feature. The normal MCP process constructs a pool
    and forwards tool operations to the existing server handlers. Its
    SQLx queries bind IDs or handle integer counts, so it requires no
    timestamp codec. The server's SQLx contract stays under the parent.
    The live suite includes the shared site-authority fixture by path.
    Use `SystemTime` for that fixture's validity window and convert at
    the existing Scope constructor in both callers.
  Acceptance: check the dependency declarations and run the actual
    MCP stdio and PostgreSQL scope, including the write and read refusal.

- ID: `GENERATED-ARTIFACTS.6.17.5.4`
  Status: `done` — migrate CLI mailbox clocks and persisted check-ins.
  Owner: REASONBRAID-REPAIR-1783 after clean `5bd33284`.
  Scope: replace the standalone CLI's direct date dependency. Preserve
    stored millisecond deadlines, the accepted input grammar of each
    command, the `Z` timestamp output and wake-candidate cutoffs.
    Check-ins use the strict RFC 3339 reader. Wake-candidate JSON and
    `--since` use the existing UTC wire reader with offset aliases.
  Acceptance: check the normal CLI timer, stale-session and mail-candidate
    code paths with current and existing local records at their boundaries.

- ID: `GENERATED-ARTIFACTS.6.17.5.5`
  Status: `done` — migrate the adapter deadline type and benchmark clock.
  Owner: engineering, after the CLI clock slice.
  Scope: replace the adapter crate's remaining date consumers. The
    `RunRequest` Rust field is part of the versioned SDK. Preserve its
    JSON deadline shape and follow the SDK token and qualification contract
    for the Rust type change. Keep the existing benchmark run-ID shape.
  Acceptance: check the adapter and affected Node callers, distinguish
    current SDK evidence from historical attestations, and verify the
    new clock through the normal benchmark output path.

- ID: `GENERATED-ARTIFACTS.6.17.5.5.1`
  Status: `done` — migrate the benchmark clock and portable corpus lookup.
  Owner: REASONBRAID-REPAIR-1784 after clean `122468a0`.
  Reproduction: run the existing built `rb-bench` inside a same-volume
    checkout fixture whose own corpus has a distinct case. The default
    lookup uses the compiled original `CARGO_MANIFEST_DIR` path. Earlier
    `SIGNOFF-REPAIR.11.2.1.2.2.1` classifies this as tracked source, while
    repository relocation still leaves the executable pointing at the
    original path. Under §12 the default follows the current checkout.
  Scope: move the two benchmark clock reads to Time. Preserve the UTC
    run stamp, exclusive output directories, and explicit corpus override.
  Acceptance: prove the default uses the current checkout's corpus and
    emits a real scripted report to the current checkout's output location.

- ID: `GENERATED-ARTIFACTS.6.17.5.5.2`
  Status: `done` — migrate the adapter deadline and advance the SDK.
  Owner: REASONBRAID-REPAIR-1785 after clean `5a5730f3`.
  Scope: preserve `RunRequest` wire data while replacing its Rust deadline
    type. Follow the adapter contract's SDK token rule and record the
    status of existing signed reports and affected Node and resolver tests.
    Bridge exact UTC values at the Node's still-existing Chrono clock
    boundaries until the corresponding Node storage migration. Preserve
    guest payload and channel versions. Historical SDK 1 reports retain
    their original signatures and qualification scope.
  Acceptance: exercise the adapter and affected Node callers, and preserve
    which matrix claims belong to the previous SDK and the current SDK.

- ID: `GENERATED-ARTIFACTS.6.17.5.6`
  Status: `done` — establish the PostgreSQL timestamp codec boundary.
  Owner: REASONBRAID-REPAIR-1786 after clean `a00ce0ae`.
  Scope: compare the maintained Time and existing Chrono SQLx timestamp
    adapters using actual `TIMESTAMPTZ` values, including historical data
    and the existing microsecond normalization. Route a bounded server
    consumer through the verified codec before broader field replacement.
  Acceptance: prove stored value, precision, ordering and refusal behavior
    through an owned PostgreSQL fixture and the affected server operation.
    Keep SQLite text, remaining public fields and retired dependencies
    under the parent for subsequent slices.

- ID: `GENERATED-ARTIFACTS.6.17.5.7`
  Status: `done` — preserve cached-admission timestamps in SQLite.
  Owner: REASONBRAID-REPAIR-1787 after clean `1cb585b5`.
  Scope: move a bounded journal reader and writer boundary to the shared
    UTC codec. Compare existing `commands.decided_at` text and newly written
    values, including the strict admission grammar and saved retry context.
  Acceptance: prove typed refusal of corrupt data, retained exact stored
    precision and normal prepare/retry operations through the owned journal.

- ID: `GENERATED-ARTIFACTS.6.17.5.8`
  Status: `done` — preserve checked clock-correction arithmetic.
  Owner: REASONBRAID-REPAIR-1788 after clean `31de1d6b`.
  Scope: establish a shared checked millisecond shift over the existing UTC
    range. Move the journal's stored server-minus-local offset application to
    that operation, retaining the existing signed offset and error contract.
    Review the shared clock source that now feeds the guarded deadline path.
    Keep midpoint estimation under its own later slice.
  Acceptance: compare the original clock arithmetic at both signs, limits
    and leap-second edges. Run the signed offset and corrupted-state controls
    through the real journal and Worker.

- ID: `GENERATED-ARTIFACTS.6.17.5.9`
  Status: `done` — preserve the measured server clock estimate.
  Owner: REASONBRAID-REPAIR-1789 after clean `2df68fd7`.
  Scope: move `record_server_time` to the shared UTC midpoint and difference
    operations. Preserve half-nanosecond rounding of the old midpoint, the
    signed millisecond offset and its SQLite text, and the 5,000 ms diagnostic
    threshold.
  Acceptance: compare the previous estimate and stored result across both
    offset signs, equal endpoints, fractional and leap-second cases, and run
    the existing Worker clock and reservation applicability controls.

- ID: `GENERATED-ARTIFACTS.6.17.5.10`
  Status: `done` — preserve cached authorization decisions on shared UTC.
  Owner: REASONBRAID-REPAIR-1790 after clean `ef71214c`.
  Scope: move `CachedDecision` timestamps and their expiry calculation onto
    the shared UTC type. Preserve the existing JSON, freshness, epoch,
    deny and future-dated behavior through the Node journal and Worker. Test
    direct construction at the outer timestamp range and own any overflow.
  Acceptance: prove exact TTL bounds and serialized compatibility, typed
    invalid-date handling, and ordinary cached dispatch and host admission
    through the relevant focused controls.

- ID: `GENERATED-ARTIFACTS.6.17.5.11`
  Status: `done` — preserve prepared mailbox reservation timestamps.
  Owner: REASONBRAID-REPAIR-1791 after clean `75a079d7`.
  Scope: move `MailboxReservationParts` to the shared UTC type. Preserve the
    prepared JSON and schemas, exact original ownership and validity window,
    and the independent reader's supported timestamp range and precision.
  Acceptance: check historic prepared values, unchanged named schemas, and
    real Node/SQLite and scoped server operations through the original
    reservation and cutoff boundaries.

- ID: `GENERATED-ARTIFACTS.6.17.5.12`
  Status: `done` — preserve mailbox policy and root limit windows.
  Owner: REASONBRAID-REPAIR-1792 after clean `5aae3ab4`.
  Scope: move `MailboxLimitsParts` date fields and applicability checks to
    shared UTC. Keep the policy and inherited root limits, local SQLite
    ceiling, original policy and cutoff comparisons, and channel JSON.
  Acceptance: check the exact inclusive issuance and exclusive expiry boundaries,
    historical date representation, named schemas and original Node and server
    budget ownership through the focused controls.

- ID: `GENERATED-ARTIFACTS.6.17.5.13`
  Status: `done` — preserve the prepared mailbox input window.
  Owner: REASONBRAID-REPAIR-1793 after clean `26472d14`.
  Scope: move `MailboxMessageParts` creation and expiry to the shared UTC
    type. Preserve the role-to-role body and source references, original
    message and reservation chronology, canonical JSON and bounded schemas.
  Acceptance: check the old UTF-8 input data, nanosecond window and schema,
    and the original projection and local read behavior on real storage.

- ID: `GENERATED-ARTIFACTS.6.17.5.14`
  Status: `done` — preserve ordinary work reservation timestamps.
  Owner: REASONBRAID-REPAIR-1794 after clean `8e70b395`.
  Scope: move `ReservationReference` issuance and expiry to the shared UTC
    type. Keep the ledger's timestamp provenance, exact diagnostic format,
    stored and transmitted JSON, applicability and original local host cuts.
  Acceptance: check the expiry edge and persisted values through the
    existing ordinary Node and server cutoff and settlement controls.

- ID: `GENERATED-ARTIFACTS.6.17.5.15`
  Status: `done` — preserve the stored authorization decision instant.
  Owner: REASONBRAID-REPAIR-1795 after clean `73f82c1b`.
  Scope: move `AuthorizationDecisionRecord.decided_at` to shared UTC.
    Preserve the instant read from PostgreSQL, the tenant-admin audit JSON
    and the exact clock comparison that binds a mailbox receipt to its
    original authorization. Keep the existing effect and grant clock
    inputs at their current boundaries.
  Documentation defect: the adjacent authority annex still describes three
    effect-producing families and sixteen operation kinds. The October 2
    text at `d85d9fb35` and `e97fef9a1` predates the role and mailbox additions.
    Compare that passage with `AdministrativeOperation::KINDS` and the
    current profile, federation, role and mailbox producer paths. Readers
    can miss available effect records. Correct this P2 visibility defect
    in the same annex update while retaining the historical evidence.
  Acceptance: check legacy JSON, ordinary and inspection record readback,
    and original mailbox authorization replay through the stored decisions.
    Verify the current effect coverage against its declared kinds and producers.

- ID: `GENERATED-ARTIFACTS.6.17.5.16`
  Status: `done` — preserve the stored administrative effect instant.
  Owner: REASONBRAID-REPAIR-1796 after clean `46610485`.
  Scope: move `AdministrativeEffectRecord.effected_at` and its strict wire
    reader to shared UTC. Keep the transaction-sampled instant, current
    JSON, SQL precision and equality with the associated retirement and
    mailbox effect facts. The separate administrative result types retain
    their current clock inputs at this boundary.
  Census defect: the `BOUND-INSTANTS` entry for `administrative_effects.effected_at`
    says the column is never read back. The production tenant-scoped reader
    selects it through `EffectRow`, and the retirement and grant readers
    compare it to other stored evidence. Correct the reasoning for this
    exact boundary without changing the existing contained-write invariant.
  Annex defect: the effect outcome paragraph below the overview retains the
    older sixteen-kind census and omits the `unauthorized` refusal that the
    strict decoder accepts for post-admission domain refusal. Remove the
    duplicate census and align this account with `AdministrativeRefusal::CODES`.
  Acceptance: check the adjacent effect encoder, strict reader and native
    database record and HTTP controls through original effect writers.

- ID: `GENERATED-ARTIFACTS.6.17.5.17`
  Status: `done` — preserve the submitted additional Handle-grant expiry.
  Owner: REASONBRAID-REPAIR-1797 after clean `a52d3af4`.
  Scope: move the HTTP and service request expiry and its administrative
    operation evidence to shared UTC. Keep the exact submitted instant for
    history and replay, and the canonical stored grant expiry for bounds
    and persistence.
  Acceptance: check strict JSON and exact submitted evidence, then exercise
    original request replay, PostgreSQL precision and parent-window refusal
    through the existing additional Handle-grant controls.

- ID: `GENERATED-ARTIFACTS.6.17.5.18`
  Status: `done` — preserve enrollment authority boundary windows.
  Owner: REASONBRAID-REPAIR-1798 after clean `16a55251`.
  Scope: move the enrollment boundary's start and expiry to shared UTC.
    Preserve the half-open live window, exact grant subset comparisons,
    guarded PostgreSQL insertion and readback, and public JSON. Keep the
    separate grant value and transaction clock at their existing boundaries.
  Census defect: both insertions are currently described as never read back.
    `boundary_from_row` reads each value from the stored row for evaluation.
    Correct these two reasons and retain the contained-write verdicts.
  Acceptance: check exact window edges, stored microseconds, grant issuance
    and ordinary and inspection evaluation against the original boundary.

- ID: `GENERATED-ARTIFACTS.6.17.5.19`
  Status: `done` — preserve ordinary authority grant windows.
  Owner: REASONBRAID-REPAIR-1799 after clean `164c4257`.
  Scope: move `AuthorityGrant` start and expiry to shared UTC. Keep its exact
    half-open liveness and containment within the original parent, PostgreSQL
    bindings and readback, and historical and public JSON. Keep the existing
    transaction-clock inputs at their current boundaries.
  Census defect: the two grant writer entries still describe the stored
    columns as never read back. Correct them for the stored grant loader
    and keep the writer's contained results and the ordered read cursor.
  Acceptance: check exact grant start, expiry and parent edges, stored values
    and ordinary and administrative read paths through focused authority and
    mailbox controls.

- ID: `GENERATED-ARTIFACTS.6.17.5.20`
  Status: `done` — drop unused Chrono features from the core package.
  Owner: REASONBRAID-REPAIR-1800 after clean `203042d3`.
  Scope: remove the core package's `schemars/chrono04` feature and unused
    production Chrono clock and Serde features. Keep the temporary typed
    conversion bridge and the existing old JSON compatibility oracle.
  Consumer defect: after removing core's feature, isolated Node compilation
    fails with E0277 in context, channel and mailbox DTOs that still use
    Chrono Serde. Declare that existing feature directly in the Node manifest.
    Its actual wire data and dependency versions retain their existing contract.
  Acceptance: prove the isolated core feature graph and the exact existing
    date-time schema, run focused schema and timestamp controls, and review
    the guarded build inputs affected by the manifest.

- ID: `GENERATED-ARTIFACTS.6.17.5.21`
  Status: `done` — preserve live Node channel response clocks.
  Owner: REASONBRAID-REPAIR-1801 after clean `2126d285`.
  Scope: move the server's published handshake, poll and heartbeat clock
    and lease expiry fields to shared UTC. Keep their original source
    instants, wire names, Node decoding, fencing and named schemas. Stored
    lease, enrollment and historical response types have separate owners.
  Acceptance: check a real handshake, poll and heartbeat against stored
    lease values and the existing published schema and compatibility controls.

- ID: `GENERATED-ARTIFACTS.6.17.5.22`
  Status: `done` — preserve Node certificate and presence response dates.
  Owner: REASONBRAID-REPAIR-1802 after clean `a9a0b138`.
  Scope: move server enrollment and rotation certificate expiry and the
    optional presence dates to shared UTC. Keep the actual certificate and
    lease row instants, no-lease null fields, and existing names and schemas.
  Acceptance: check actual enrollment or rotation, online and no-lease
    presence, and the ordinary channel schema comparison.

- ID: `GENERATED-ARTIFACTS.6.17.5.23`
  Status: `done` — preserve original replay decision dates.
  Owner: REASONBRAID-REPAIR-1803 after clean `1fe30aa6`.
  Scope: move the live server `ReplayCommand.decided_at` field to shared UTC.
    Preserve the instant from the original stored admission, optional field
    behavior for earlier rows, Node decoding, replay order and schema.
  Acceptance: check actual replay delivery, original admission readback and
    the current ordinary channel schema against its preserved predecessor.

- ID: `GENERATED-ARTIFACTS.6.17.5.24`
  Status: `done` — preserve event commit dates in the thread read.
  Owner: REASONBRAID-REPAIR-1804 after clean `b17bbe61`.
  Scope: move `ServedEvent.committed_at` to shared UTC for the timeline and
    thread-context readers. Preserve the PostgreSQL event date, closed JSON
    schema, reader-specific redaction and aggregate cursor order. Correct
    the context chapter's stale Worker integration statement.
  Reproduction: the context chapter still calls Worker integration pending
    below the response description. The version 2 prepared context owner
    already calls the authorized channel reader in `capture_context`.
  Acceptance: check the stored dates and the current timeline schema through
    an actual thread read and exercise the shared context reader.

- ID: `GENERATED-ARTIFACTS.6.17.5.25`
  Status: `done` — retire Chrono from the server's schema generator.
  Owner: REASONBRAID-REPAIR-1805 after clean `2dce60e8`.
  Scope: give the preserved channel recipe its own authored date-time schema
    and remove the server's Schemars Chrono feature. Keep the historical
    schema independent of live DTOs and preserve the ordinary wire window.
    Point the mailbox response's test-only metadata schema fields at shared
    UTC while retaining their existing runtime serialization and stored
    dates.
  Reproduction: removing the feature exposes E0277 on sixteen mailbox
    inspection and metadata fields. Their schema derives are enabled with
    `cfg_attr(test, derive(schemars::JsonSchema))`, outside the prior direct
    derive scan.
  Acceptance: regenerate and compare every channel 5 through 9 contract
    before and after the change, run the focused schema compatibility
    controls, and check the isolated production and test feature graphs.

- ID: `GENERATED-ARTIFACTS.6.17.5.26`
  Status: `done` — use shared UTC in Node certificate and lease readers.
  Owner: REASONBRAID-REPAIR-1806 after clean `a19becf6`.
  Scope: move Node enrollment, rotation, handshake and heartbeat expiry
    fields to shared UTC. Keep strict original-response validation, JSON
    return behavior, lease fencing and date precision. Server clock and
    cached replay readers keep their own follow-on slice.
  Acceptance: check actual enrollment or rotation, original lease and renewal
    dates, and strict reader/refusal behavior.

- ID: `GENERATED-ARTIFACTS.6.17.5.27`
  Status: `done` — use shared UTC in Node channel clock and replay readers.
  Owner: REASONBRAID-REPAIR-1807 after clean `0a70ef45`.
  Scope: carry handshake and poll clock samples and original replay decision
    dates through the shared UTC reader. Keep bracketed clock measurement,
    midpoint and millisecond behavior, original journal text, old optional
    rows and freshness and epoch checks. Review the exact Worker tick
    clock and replay substitutions under the existing source guard. Bridge
    the shared handshake clock at the certificate rotation estimator's
    existing arithmetic boundary.
  Reproduction: after the wire field changes, the first compile finds that
    `NodeChannel::handshake` also samples a local offset for certificate
    rotation and still subtracts a Chrono midpoint directly.
  Acceptance: check both live receipt paths, positive and negative clock
    offsets, old replay rows, and actual cached admission through dispatch.

- ID: `GENERATED-ARTIFACTS.6.17.5.28`
  Status: `done` — use shared UTC in the Node certificate rotation clock.
  Owner: REASONBRAID-REPAIR-1808 after clean `dd69312f`.
  Scope: move the channel's separate pre-handshake certificate rotation
    clock to shared UTC. Reuse the earlier-nanosecond midpoint already
    evaluated against Chrono for both request endpoint orders. Keep the
    signed whole milliseconds and whole-second rotation threshold.
  Acceptance: compare the previous estimator on forward and reversed
    submillisecond samples, run both clock-skew controls and verify a real
    rotation and handshake.

- ID: `GENERATED-ARTIFACTS.6.17.5.29`
  Status: `done` — use shared UTC in the Node bounded context event read.
  Owner: REASONBRAID-REPAIR-1809 after clean `9cd8037b`.
  Scope: move the typed `ThreadContextEvent.committed_at` field and its
    reader to shared UTC. Preserve the original stored event instant,
    strict response checks, original session binding and captured DATA.
  Acceptance: check a real context response against its stored event,
    refusal of invalid timestamps and original task context capture.

- ID: `GENERATED-ARTIFACTS.6.17.5.30`
  Status: `done` — use shared UTC in historical mailbox inspection.
  Owner: REASONBRAID-REPAIR-1810 after clean `53abae9b`.
  Scope: move historical command and Empty inspection dates through shared
    UTC on the server and Node. Preserve exact stored dates, required null
    slots, closed response shapes and history consistency checks. Live
    claim, receipt and correction response variants keep separate owners.
    Correct the historical inspector's reference to pending channel 9 mounting.
  Reproduction: the book still describes claim-key inspection as private
    prepared behavior awaiting channel 9 mounting. The current signed
    transport already dispatches the `inspect_claim` and `inspect_command`
    intents to their scoped inspectors.
  Acceptance: check real historical inspection and both sides of decoding,
    nullable date rules, exact stored values and the published mailbox
    metadata schema.

- ID: `GENERATED-ARTIFACTS.6.17.5.31`
  Status: `done` — use shared UTC in live mailbox metadata.
  Owner: REASONBRAID-REPAIR-1811 after clean `32ce53a0`.
  Scope: move live claim, receipt, report, start and correction metadata dates
    through shared UTC on the server and Node. Preserve the actual stored
    dates and the existing SQLite receipt and preparation boundaries.
  Acceptance: check live metadata serialization and strict decoding,
    original receipt and start observations, and exact published schema
    identity.

- ID: `GENERATED-ARTIFACTS.6.17.5.32`
  Status: `done` — use shared UTC in Node journal transport receipts.
  Owner: REASONBRAID-REPAIR-1812 after clean `3569ae63`.
  Reproduction: the normal Node delivery and report outbox convert shared
    UTC results back to Chrono for the journal. Both immutable SQLite tables
    bind the dates as text and parse them on load.
  Scope: move Node SQLite transport-receipt and report-acceptance dates
    through shared UTC. Keep the existing timestamp text, legacy readback,
    first-receipt identity, chronology checks and durable replay. Controller
    Empty decisions and other journal clocks have separate owners.
  Acceptance: check exact old and new SQLite strings, reopen and replay,
    chronology refusal and the actual Node delivery and report paths.

- ID: `GENERATED-ARTIFACTS.6.17.5.33`
  Status: `done` — use shared UTC in the Node claim, original and Empty journal dates.
  Owner: REASONBRAID-REPAIR-1813 after clean `31f23103`.
  Reproduction: Node Claim and controller paths still sample Chrono and
    convert the strict Empty wire date before binding it as SQLite text.
    Claim and original readback parse the same historical text with Chrono.
  Scope: move the immutable claim-created and original-recorded dates and
    the controller's Empty decision and first recording dates through shared
    UTC. Preserve SQLite text, original command intake, reuse and restart.
    Attempt, preparation and budget clocks stay under subsequent slices.
  Acceptance: check legacy and new dates through the SQLite and captured
    Node paths, including atomic original writes and the same Empty decision
    after the local clock advances.
  Host coordination: ReasonBraid finished its tests, book and R1812 commit
    and sent FSMGen actual OUT on 2026-12-04 at 18:56:24 UTC
    (`msg_01a2426a2e6373809104d1ebfefefca4`). ReasonBraid agreed to keep the
    proposed 19:05–19:45 UTC window clear of heavy work until FSMGen release.
    FSMGen acknowledged both ReasonBraid and LinkedSpec release at 18:56:56
    UTC. It had observed a SpecForge process and held launch. The live
    directory showed the SpecForge subscription online. ReasonBraid asked
    for its actual workload status at 18:57:45 UTC
    (`msg_01a2426b693b74b3bdc6550a7eca21f6`) and told FSMGen what was verified
    at 18:57:54 UTC (`msg_01a2426b8e3870b3b5bcdf05b45d959a`).
    At 19:05:16 UTC FSMGen reported HOLD while SpecForge was active and
    requested a latest start of 19:15 UTC. ReasonBraid confirmed the hold
    at 19:06:03 UTC (`msg_01a2427302487ae1aab678920c7754b8`). FSMGen
    confirmed a 19:45 UTC cutoff on actual IN or cancellation by 19:15 UTC
    (`msg_01a24273d19375b2820fdc129c14a111`).
    FSMGen canceled and released at 19:15:00 UTC
    (`msg_01a2427b36117ab2a2e790437c627ffa`). No timed worker started.
    ReasonBraid measured about 75% host memory use and resumed the single-worker
    focused check after the release.
    FSMGen asked for a future 40-minute quiet interval. At 19:17 UTC the
    observed SpecForge process and parent IDs were no longer present, and
    `specforge-kimi-main` was the only visible SpecForge role. ReasonBraid
    asked that role to identify the native owner and suggest a window
    (`msg_01a2427dcef37a4098e9dd7d3743c31d`) and sent FSMGen the observations
    (`msg_01a2427df14e7580ac4588a39be01923`). A reply is pending.

- ID: `GENERATED-ARTIFACTS.6.17.5.34`
  Status: `done` — use shared UTC in the Node mailbox attempt journal.
  Owner: REASONBRAID-REPAIR-1814 after clean `940d49fb`.
  Reproduction: the attempt journal still uses Chrono for the immutable
    SQLite date projections and transitions. The journal chapter refers to
    a future producer using the data-only method. The actual host calls
    `record_mailbox_budget_dispatch` from `node/mailbox/host.rs` before
    startup, so the existing text gives an incomplete picture of the gate.
    Correct this P2 documentation defect with the timestamp change.
  Scope: move attempt creation, update and transition instants through shared
    UTC while retaining the canonical SQLite text and original identities.
    Keep the paired report, budget and host clock boundaries precise.
    Preserve the ROADMAP §11.4 and §17.4 durability/recovery behavior.
  Acceptance: check exact previous SQLite text, original attempt and
    transition chronology on reopen, dispatch and recovery idempotency, and
    report and guarded host wiring through the directly affected cases.

- ID: `GENERATED-ARTIFACTS.6.17.5.35`
  Status: `done` — use shared UTC in the Node fixed mailbox report journal.
  Owner: REASONBRAID-REPAIR-1815 after clean `522c8173`.
  Reproduction: the original unknown/known/unused host terminal choices
    and never-hosted closure carry Chrono dates into the frozen report
    writer. The attempt writer now uses shared UTC and the local settlement
    record still compares the exact report timestamp text.
  Scope: move the frozen report's local date and report writer through shared
    UTC while preserving actual host completion or unused-work proof,
    the first report instant, atomic local settlement and SQLite text.
  Acceptance: check previous- and current-format SQLite report dates,
    duplicate/conflict behavior, interrupted settlement and exact outbox
    replay through the affected Node paths.

- ID: `GENERATED-ARTIFACTS.6.17.5.36`
  Status: `done` — use shared UTC in Node controller retirement receipts.
  Owner: REASONBRAID-REPAIR-1816 after clean `65f4559a`.
  Reproduction: both actual Node retirement paths sample Chrono and the
    SQLite reader validates the retirement marker's date with Chrono on
    queued, cached and transactional retry.
    The focused fixture's diagnostic still calls Native transport future
    work. The separate Native loopback controls already exist. Describe
    the controlled acceptance exercised here in the diagnostic.
  Scope: move the separate retirement marker's first local date through
    shared UTC for both an actual hosted or never-hosted original. Preserve
    the accepted report join, atomic slot release and checked replay.
  Acceptance: check prior-format SQLite markers, unchanged first dates on
    retry, invalid dated markers, and original retirement/reconcile behavior.

- ID: `GENERATED-ARTIFACTS.6.17.5.37`
  Status: `done` — retain the server's UTC CheckStart date in Node preparation.
  Owner: REASONBRAID-REPAIR-1817 after clean `4d2ad6d6`.
  Reproduction: the strict CheckStart reply already carries shared UTC,
    and the prepared result converts it back to Chrono for its accessor.
  Scope: pass the actual server response date through the prepared
    original's accessor as shared UTC. Keep the existing current protected
    policy, full hold, captured session and original ownership checks.
  Acceptance: check exact date readback from actual loopback CheckStart and
    the same original hold and custody through repeats and refusal.

- ID: `GENERATED-ARTIFACTS.6.17.5.38`
  Status: `done` — carry shared UTC through Node clock correction.
  Owner: REASONBRAID-REPAIR-1818 after clean `b41a2483`.
  Reproduction: the shared shift already preserves signed milliseconds, but
    the public clock correction methods convert Chrono inputs and outputs at
    both ends. Worker freshness, Supervisor reservation and local journal
    budget paths carry those redundant conversions.
  Scope: move measured server/local correction inputs and outputs through
    shared UTC. Keep evaluation and stored clock domains, signed offset
    range/refusals and existing caller cutoffs. Other journal and budget
    timestamps retain their current interfaces until their owned migrations.
  Acceptance: check exact inverse, extreme offsets and typed failures, then
    the directly affected Worker, Supervisor, and original mailbox budget
    or host boundary.

- ID: `GENERATED-ARTIFACTS.6.17.5.39`
  Status: `done` — use shared UTC in mailbox budget window and cutoff arithmetic.
  Owner: REASONBRAID-REPAIR-1819 after clean `41187e8d`.
  Reproduction: local admission still uses Chrono to sample the clock, check
    the server reservation and add held seconds before selecting the earliest
    local cutoff. History and the producer boundary recheck these values.
  Scope: move the protected local policy, original server window and hold
    wall-clock projection through shared UTC operations. Preserve the signed
    offset, remaining fraction, earliest cutoff and overflow refusal.
    Preserve the local root and hold storage interfaces.
  Acceptance: check finite, exact-boundary and overflowing held seconds,
    original recorded cutoff, and normal admission and boundary rechecks.
  Host coordination: a scoped native process sample on 2026-12-04 at
    20:20 UTC traced the active SpecForge executable through Python, Perl
    and shell parents to `kimi-code`. `specforge-kimi-main` was the only
    visible SpecForge role. Both workload inquiries remained queued and
    its release time was unconfirmed. ReasonBraid relayed the observation
    to FSMGen at 20:20:49 UTC (`msg_01a242b776f67bd0946685da44954f1d`).
    FSMGen's 20:17 UTC follow-up confirms no active reservation.
    At 20:24 UTC ReasonBraid sent FSMGen the supported mailbox route limits
    (`msg_01a242bad686723181d609183961741b`). The running Kimi session has
    no paired ReasonBraid wake route. The next quiet slot remains unreserved.

- ID: `GENERATED-ARTIFACTS.6.17.5.40`
  Status: `done` — carry shared UTC through local mailbox root and hold dates.
  Owner: REASONBRAID-REPAIR-1820 after clean `8268e3c8`.
  Reproduction: the window functions use shared UTC, but storage decodes
    the root creation and hold dates into Chrono and converts them for
    window checks. The host still exposes the stored local cut in Chrono.
  Scope: move stored local root creation, hold admission and hold deadline
    fields and their checks to shared UTC. Keep the existing SQLite encoding,
    historic readback, policy and offset checks, and retained host cut.
  Acceptance: reopen original hold data and check a retained host, including
    the local UTC and corrected server deadline.
  Host coordination: FSMGen confirmed at 20:27:49 UTC on 2026-12-04 that
    it has no active reservation and continues independent project work.
    ReasonBraid acknowledged `msg_01a242bddeb57872b1d72d282a95c8f0` at
    20:31:50 UTC. The two SpecForge inquiries remain outstanding.

- ID: `GENERATED-ARTIFACTS.6.17.5.41`
  Status: `done` — carry mailbox call hold and dispatch dates through shared UTC.
  Owner: REASONBRAID-REPAIR-1821 after clean `6c65439d`.
  Reproduction: after the original hold date migration, the fresh budget
    boundary converts its shared timestamp for the per-call Chrono fields.
    The call ledger and retained in-memory intent still carry that date.
  Documentation defect: P2, owned in this slice. The per-call journal
    section labels schema 17 as current, describes the schema 20 example
    as schema 18, and leaves compatibility results and the retained
    live interface pending. R1300 records the historical focused results
    and the current retained host test exercises the live intent.
  Impact: the book misstates the version and what callers can exercise.
  Scope: move recorded call dates from journal history and dispatch through
    the retained host intent. Preserve canonical SQLite timestamp spelling,
    historical checks, write-lock sampling and the first intent identity.
  Acceptance: check original call hold bytes, matching dispatch intent and
    the retained host's existing replay and refusal behavior.
  Host coordination: on 2026-12-04 SpecForge reported IN for its final
    .10i commit hook at 20:41:02 UTC, then reported a retry after a transient
    index lock at 20:42:04 UTC. ReasonBraid relayed the two notices to FSMGen
    at 20:42:55 UTC (`msg_01a242cbb24373329954d27851723fcc`) and acknowledged
    both at 20:43:55 UTC. FSMGen confirmed receipt of the direct notices and
    no active reservation. Acknowledged its follow-up at 20:44:26 UTC.

- ID: `GENERATED-ARTIFACTS.6.17.5.42`
  Status: `done` — carry the mailbox run's corrected server deadline through shared UTC.
  Owner: REASONBRAID-REPAIR-1822 after clean `2dbaf46f`.
  Reproduction: the retained host converts the corrected shared deadline to
    Chrono for the mailbox run, then the run converts the deadline back for
    the SDK request or fresh validation.
  Documentation defect: P2, owned in this slice. The host clock section in
    the messages chapter repeats historical per-call gaps as current even
    though the product retains the original slot, holds and first intent.
    Refer to the implemented lifecycle and completed journal checks.
  Scope: move `GuestMailboxRun` constructors, the stored deadline and
    SDK request projection to shared UTC. Keep the reservation window,
    exact command payload and encoded boundary. The local monotonic cut
    still belongs to the original host.
  Acceptance: check the closed mailbox run and retained host, including
    the existing inclusive expiry, invalid cutoff and exact request data.

- ID: `GENERATED-ARTIFACTS.6.17.5.43`
  Status: `done` — derive the mailbox attachment's first monotonic deadline from shared UTC.
  Owner: REASONBRAID-REPAIR-1823 after clean `a7404aa7`.
  Reproduction: after the local and server cuts move to shared UTC,
    attachment still converts the local held deadline and subtracts a
    separate Chrono wall-clock sample before building its first Instant.
  Scope: expose precise nonnegative UTC duration through the existing
    shared elapsed-time arithmetic and use it to translate the original
    local deadline onto the monotonic clock. Preserve the sampling order
    and the expired, zero-remaining and overflowing cut refusals.
  Acceptance: compare the duration with the previous clock including
    nanosecond, calendar, leap-second and reverse-order cases, and run
    the actual retained host attachment.

- ID: `GENERATED-ARTIFACTS.6.17.5.44`
  Status: `done` — carry shared UTC through ordinary attempt and result-event writers.
  Owner: REASONBRAID-REPAIR-1824 after clean `098965b9`.
  Reproduction: the canonical prepared-attempt insert and transition write
    still format their Chrono timestamps into the same SQLite rows.
  Documentation defect: P2, owned here. The terminal transaction section
    describes composite host finalization as future, while the actual
    host-budget terminal writer commits finalization and state together.
  Scope: move canonical initial attempt and transition writes and their
    internal adapter and host-budget callers to shared UTC. Keep the
    original transaction boundaries, stored dates and transition and
    outbox link semantics. Public ordinary journal signatures still
    provide their existing wall-clock input at the compatibility seam.
  Acceptance: check transaction rollback, matching prior-format date
    bytes and the original ordinary adapter's durable dispatch boundary.
  Host coordination: at 21:17 UTC on 2026-12-04 a read-only Git check
    showed SpecForge still at `.10h` (`fbfa68c3a`). The earlier Kimi
    process's actual child tree still contained a Git hook with an active
    native SpecForge worker. ReasonBraid relayed the observation to FSMGen
    as `msg_01a242ebdac77150bbdd1e156a10659d`. The quiet window remained
    unreserved and the release time was unconfirmed.
    FSMGen's 21:19:34 UTC reply confirms independent work continues and
    timing stays unreserved until an OUT and fresh host checks. ReasonBraid
    acknowledged `msg_01a242ed421e7e83bf6ff69c6a030780` at 21:20:42 UTC.

- ID: `GENERATED-ARTIFACTS.6.17.5.45`
  Status: `done` — carry shared UTC through command admission observation writes.
  Owner: REASONBRAID-REPAIR-1825 after clean `cabed544`.
  Reproduction: the private command admission and legacy-floor writers
    format Chrono wall-clock values for local observations. The same
    transaction keeps the original server authorization string and causal
    cursor facts independently.
  Scope: move internal initial admission, observed delivery, renewal,
    refusal retirement and legacy floor date handling to shared UTC.
    Preserve the local receipt spelling, exact authorization snapshot
    fields, causal order and unchanged public input boundary.
  Acceptance: check matching initial observation and receipt dates, exact
    replay and original/renewal/legacy floor classification with no timer
    reset from later clock samples.
  Publication check on 2026-12-04: the current
    [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)
    classifies Chrono as unmaintained and lists no fixed version.
    `cargo deny --frozen check advisories` returned exit 1 for Chrono
    0.4.45 under the unchanged policy. The remaining graph paths include
    Core, Node, Server and the SQLx drivers.

- ID: `GENERATED-ARTIFACTS.6.17.5.46`
  Status: `done` — migrate ordinary event delivery timestamps end to end.
  Owner: REASONBRAID-REPAIR-1826 after clean `0c6557bc`.
  Reproduction: after the canonical transition date migration, ordinary
    emission and live or recovered acknowledgement still accept Chrono
    dates and the Node reconciliation loop supplies a Chrono clock sample.
  Scope: move ordinary outbox emission, recovered receipt and live or
    reconnect acknowledgement timestamp interfaces and their callers
    to shared UTC. Keep SQLite columns, exact first dates and channel
    metadata, recovery lookups, conflict behavior and pending-event order.
  Acceptance: check original emission and acknowledgement date bytes,
    exact replay, reconnect and recovery, and consistent public entry points.

- ID: `GENERATED-ARTIFACTS.6.17.5.47`
  Status: `done` — migrate ordinary command intake and operation timestamps end to end.
  Owner: REASONBRAID-REPAIR-1827 after clean `3bd7f1ee`.
  Reproduction: the command receipt and legacy floor writers already format
    shared UTC, but the public Journal entry points still require Chrono.
    Operation creation also formats a Chrono timestamp. The 120 direct calls
    share dates with other ordinary journal operations.
  Scope: move command receipt, legacy high-water observation and ordinary
    operation creation APIs and their Node, Worker and fixture callers to
    shared UTC. Keep the existing sample points, exact SQLite date values,
    authorization data, idempotency and concurrent operation selection.
  Acceptance: check original receipt, operation replay and caller-owned
    application ingress including the reconnect and retry observation paths.

- ID: `GENERATED-ARTIFACTS.6.17.5.48`
  Status: `done` — migrate ordinary attempt lifecycle and recovery timestamps end to end.
  Owner: REASONBRAID-REPAIR-1828 after clean `efd4cdcc`.
  Scope: move prepare, dispatch, failure, completion, proven outcome,
    reconciliation and recovery date interfaces through shared UTC.
    Follow the existing Node, Supervisor, Worker and test callers.
    Preserve the local sample points, exact persisted date bytes,
    terminal evidence, dispatch boundary and transactional rollback.
  Acceptance: check shared first dates and transition history, the normal
    SDK and recovery paths, and type-check other direct callers.

- ID: `GENERATED-ARTIFACTS.6.17.5.49`
  Status: `done` — migrate Worker deadline selection and local clock diagnostics.
  Owner: REASONBRAID-REPAIR-1829 after clean `da895a7f`.
  Scope: construct SDK and configured guest task deadlines from shared UTC at
    their existing sample points. Preserve the configured duration and the
    ordinary reservation default and cap. Render clock disagreement and stale
    cached admission diagnostics using shared UTC with their existing date text.
    Keep the conversion at any legacy guest consumer boundary until its API
    moves. Compare the protected Worker body with the exact clock-only edits.
  Acceptance: check exact elapsed and added fractions, the existing deadline
    and refusal paths, and the original diagnostic date spelling.
  Shared host follow-through: at 22:18 UTC, SpecForge `13348dde7` showed
    gate `.10i` committed and its specific observed validator processes exited.
    The broker queued `msg_01a2432362b07bc0b154642b62d6e8bf` asking SpecForge
    for its own OUT or next IN, and `msg_01a2432362c275918aee696e10500114`
    relayed the verified completion to FSMGen. The commit proves completion of
    the observed gate. SpecForge's release and the next window remain pending.
    FSMGen acknowledged the evidence and proposed 22:28–23:08 UTC under an
    at-least-5-GiB free-memory condition. At 22:21 UTC the broker queued
    `msg_01a24326666576438174dbc5453aa943` proposing 22:33–23:13 around
    ReasonBraid's focused build and normal commit gate. Wait for actual peer
    release and IN notices before treating the slot as active.
    FSMGen accepted provisionally at 22:23 UTC and released the interval at
    22:27 UTC because LinkedSpec's mandatory gate was still active. The broker
    queued `msg_01a2432c54e37d23984a7b13fd6f7c6c` confirming ReasonBraid's
    gate was active. FSMGen confirmed independent work continues at 22:29 UTC.
    Both FSMGen notices were acknowledged. No timed FSMGen worker launched.

- ID: `GENERATED-ARTIFACTS.6.17.5.50`
  Status: `done` — migrate retained guest turn and Task deadline interfaces.
  Owner: REASONBRAID-REPAIR-1830 after clean `ada29e19`.
  Scope: move `GuestFixtureRun`, `GuestTaskRun` and context Task deadlines to shared
    UTC through their ordinary and system consumers. Follow the actual retained
    guest and task data into SDK requests, original start, and the monotonic
    timeout calculation. Preserve their original bound, stored/serialized
    precision and rejection of expired work. Land any still-required host
    journal conversions explicitly at their remaining legacy boundary.
  Book defect: the current context data, source-review and start passages in
    `adapter-boundary.md` say CLI selection is pending. The explicit context
    CLI section and `rb-node` implement both `--guest-context-task-config`
    and `--resume-context-task`. This makes the availability of the supported
    context route ambiguous. Correct the affected chapter here and link the
    existing settings, host and enrollment requirements. The separately owned
    Rustdoc follow-up remains deferred.
  Acceptance: check original context and non-context request equality, fixed
    deadline refusal, and the directly affected normal Worker and SDK types.
  Shared host follow-through: the normal ReasonBraid gate passed at
    `ada29e19`. At 22:41 UTC the broker queued its actual OUT to FSMGen as
    `msg_01a2433898737060a281fb517e53d961`. ReasonBraid has no active timing
    reservation. FSMGen acknowledged receipt at 22:43 UTC and is continuing
    independent work before proposing a later interval. SpecForge's own
    release remains pending.
    At 22:51 UTC FSMGen reported actual LinkedSpec OUT and sustained-work
    releases from ANVIL and StitchCAD. ReasonBraid observed only the subscribed
    `specforge-kimi-main` directory entry, unchanged SpecForge `13348dde7`,
    and the known Kimi process with its listener descendants. At 22:53 UTC
    the broker queued this bounded observation and notice of the next normal
    gate as `msg_01a24342e1607122b2fd7b7e49e83ef7`. FSMGen's request was
    acknowledged. The observation supplies no owner handoff or release.

- ID: `GENERATED-ARTIFACTS.6.17.5.51`
  Status: `done` — migrate frozen host scope deadlines and admission clocks.
  Owner: REASONBRAID-REPAIR-1831 after clean `5d8e8c5a`.
  Scope: move `HostBudgetScope` and its SQLite deadline reader, canonical
    scope writer, Node original work/turn preparation and the direct start and
    per-call expiry checks to shared UTC. Keep the clock sample after the
    existing transaction wait, first SQLite text and original reservation cut.
    Remove guest-to-host deadline conversions as their legacy boundary moves.
    Preserve the local hold and unchanged transaction/refusal order.
  Acceptance: check exact parent cutoff and elapsed duration edges, existing
    retained scope reads and direct start/call admission through the Node.
  Shared host follow-through: the normal ReasonBraid gate passed at
    `5d8e8c5a`. At 23:01 UTC the broker queued its actual OUT to FSMGen as
    `msg_01a2434a6ac87921bdc8f27bfa3056f1`. FSMGen had acknowledged the gate
    plan and reported it would keep timing unreserved while waiting for the
    owners' actual releases. At 23:02 UTC FSMGen confirmed receipt of OUT and
    reported a new LinkedSpec gate. The SpecForge owner release remained pending.

- ID: `GENERATED-ARTIFACTS.6.17.5.52`
  Status: `done` — migrate host fact, closure and terminal receipt timestamps.
  Owner: REASONBRAID-REPAIR-1832 after clean `1f98f554`.
  Scope: move recorded host call facts, original resolution and uncertainty,
    scope closure and frozen terminal recording dates to shared UTC through
    their journal readers, writers and direct Node producers. Keep first-write
    SQLite text, exact replay, retained attempt identity and charge custody.
    Remove the temporary date bridges at the existing call fact boundary.
  Book defect: the admission-closure section still describes durable final
    reporting as future integration even though the bound finisher already
    persists the terminal event before local settlement. Link the actual
    separate terminal API and describe its current requirements in this slice.
  Acceptance: check late evidence, closure and terminal replay under retained
    host state, exact date bytes and the original settlement outcome.
  Shared host follow-through: ReasonBraid IN for R1831 was queued at 23:11 UTC
    as `msg_01a243540efa75e1814eb53616e74ca0`. FSMGen confirmed no reserved
    interval while LinkedSpec and the SpecForge owner release remained pending.
    The normal gate passed at `1f98f554`. The broker queued ReasonBraid's actual
    OUT at 23:18 UTC as `msg_01a2435a74ad781096a383bbc82017fc`. FSMGen
    confirmed receipt at 23:19 UTC and is continuing independent work while
    the other owners' releases remain pending.

- ID: `GENERATED-ARTIFACTS.6.17.5.53`
  Status: `done` — migrate Node library clock fixtures to shared UTC.
  Owner: REASONBRAID-REPAIR-1833, after clean `4379e29e`.
  Scope: replace Chrono in the Node's library test modules and shared test
    support. Preserve exact historical clock inputs, legacy SQLite text,
    fractional and overflow bounds, and the original tests' refusal controls.
    Cover any shared signed-duration helper used to keep a nanosecond edge.
  Acceptance: select representative journal, mailbox and Node controls with
    unchanged stored evidence and exact cutoff outcomes. Inventory any remaining
    Node integration fixture edges before removing the crate dependency.
  Host coordination: R1832 passed on clean `4379e29e`. FSMGen acknowledged
    the actual OUT at 23:36 UTC and reported that LinkedSpec had released
    its second gate. A scoped broker check showed SpecForge's Kimi role
    subscribed while the owner's earlier request remained queued without
    acknowledgement. At 23:37 UTC, ReasonBraid sent these results to FSMGen.
    FSMGen confirmed receipt at 23:38 UTC and continued independent work
    with no reserved interval. The check confirms subscription and queue
    state. Harness delivery and an owner release remain unverified.
    Harness attention work remains owned under `PEER-COLLAB.7.3.1.2`.

- ID: `GENERATED-ARTIFACTS.6.17.5.54`
  Status: `done` — retire the Node crate's direct Chrono dependency.
  Owner: REASONBRAID-REPAIR-1834, after clean `4e8797b5`.
  Scope: move Node integration fixture clocks to shared UTC and drop the
    direct Node Chrono declaration. Retain the expected sample instants,
    checked arithmetic and historical wire and SQLite precision.
  Book defect: the prepared host admission example still passes a Chrono
    deadline to `Node::prepare_host_turn`. Use the shared UTC deadline already
    required by the actual API and verify the rendered example.
  Acceptance: confirm the direct Node edge is gone from the locked graph.
    Run representative tests through the changed integration entry points.
    Inventory which workspace paths still need Chrono for the ongoing
    advisory repair before choosing the next Server or Core slice.

- ID: `GENERATED-ARTIFACTS.6.17.5.55`
  Status: `done` — migrate PostgreSQL outbox lease timestamps.
  Owner: REASONBRAID-REPAIR-1835, after clean `003ccb7f`.
  Scope: move the Server's original outbox claim and completion clocks and
    test callers to shared UTC and the existing SQLx Time driver. Retain the
    signed lease interval, exact expiry comparisons and fencing.
  Defect: `claim_ready` adds a signed duration with Chrono's panicking
    addition. Its maximum ordinary UTC date plus one second exceeds the
    calendar range before binding any SQL. Refuse that input as an invalid
    argument and verify the original outbox row remains unleased.
  Source finding: the locked SQLx 0.8.6 Chrono and Time encoders both reduce
    the signed distance from the PostgreSQL epoch, 2000-01-01, to whole
    microseconds. A bridge that rounds first at a different epoch can move a
    date before 2000 by a microsecond. Exercise sub-microsecond timestamps on
    both sides of that epoch before retiring the old comparison. Verify
    the caller-supplied time and the existing expiry and ownership controls
    through the actual PostgreSQL entry points.

- ID: `GENERATED-ARTIFACTS.6.17.5.56`
  Status: `done` — validate PostgreSQL dates in the cross-domain receipt reader.
  Owner: REASONBRAID-REPAIR-1836, after clean `53414946`. Priority P2.
  Source finding: the Server's receipt listing decodes PostgreSQL
    `TIMESTAMPTZ` directly as Chrono. The locked binary decoder adds the
    stored microsecond count with panicking arithmetic. PostgreSQL's infinity
    marker uses the maximum signed count, roughly 292277 years from 2000.
    That exceeds the supported UTC calendar and can interrupt this read.
  Scope: move the receipt dates to the existing SQLx Time driver and
    validate them as shared UTC before returning them. Keep receipt order,
    tenant and authorization scope, and UTC JSON spelling.
  Acceptance: test valid historical and current receipts and a stored date
    outside the supported calendar through the guarded receipt listing.
    The unsupported date yields a controlled error. Reuse the checked
    conversion where later Server read slices require it.
  Continuity: the director reported a harness notice and recap before
    verification. At 05:03 UTC, resume from committed `53414946` and the
    four intact worktree changes. The test runner started after resumption.
  Host coordination: at 05:04 UTC the only visible SpecForge role was
    `specforge-kimi-main`, subscribed to the broker. ReasonBraid's earlier
    owner request stayed queued without acknowledgement. Reply to FSMGen's
    latest coordination message and acknowledge its five pending requests.
    No owner release or host reservation was confirmed.

- ID: `GENERATED-ARTIFACTS.6.17.5.57`
  Status: `done` — migrate policy review scheduling dates to shared UTC.
  Owner: REASONBRAID-REPAIR-1837, after clean `00917844`.
  Scope: decode the three stored occurrence sources and latest review dates
    using checked UTC. Preserve the existing database-clock waiver window,
    exact timestamp comparisons and per-tenant repeat scheduling. Explain the
    current cutoff in the book. Track completion coverage separately in `.6.22`.
  Acceptance: run the existing recurrence and tenant-scope checks in
    PostgreSQL, including equality and a one-microsecond difference. Recheck
    the guarded receipt listing after moving its decode into the shared helper.

- ID: `GENERATED-ARTIFACTS.6.17.5.58`
  Status: `done` — migrate evidence assessment and derivation dates.
  Owner: REASONBRAID-REPAIR-1838, after clean `0d3fe89a`.
  Scope: move the assessment and derivation reads to checked UTC. Keep
    chronological ordering, author and citation visibility, namespace labels
    and the existing JSON fields. Correct the Server manifest comments that
    still cite the outbox lease clock as the reason for the Chrono features.
    Clarify the two claim identifier namespaces and the visibility of older
    records under the existing authoring-tenant predicate.
  Acceptance: check both assessment routes and the derivation listing against
    PostgreSQL with exact historical microseconds. Check a co-citation case
    that distinguishes an assessment's author from the snapshot's citers.

- ID: `GENERATED-ARTIFACTS.6.17.5.59`
  Status: `done` — migrate stored deployment receipt dates.
  Owner: REASONBRAID-REPAIR-1839, after clean `bc76e134`.
  Scope: move deployment receipt listing dates to checked UTC. Preserve
    the recorded time, oldest-first order with the receipt ID tiebreaker,
    the tenant predicate, immutability and assignment/receipt custody.
  Acceptance: compare the listed timestamps with the exact database values
    through the deployment HTTP case. Retain the foreign-tenant, ordering
    and atomicity assertions.

- ID: `GENERATED-ARTIFACTS.6.17.5.60`
  Status: `done` — migrate policy correction expiry input and storage.
  Owner: REASONBRAID-REPAIR-1840, after clean `351ae722`.
  Scope: use the shared RFC 3339 parser and PostgreSQL encoder for correction
    expiries. Preserve the submitted spelling in the write response, the
    database's existing precision and the typed refusals. Use the same UTC
    inputs in the correction and waiver-window fixtures.
  Acceptance: check both sides of the PostgreSQL epoch and a nonzero offset
    through the correction HTTP route. Recheck the waiver schedule and exact
    outbox lease precision after sharing the encoder.

- ID: `GENERATED-ARTIFACTS.6.17.5.61`
  Status: `done` — migrate dependency health observation dates.
  Owner: REASONBRAID-REPAIR-1841, after clean `188018b9`.
  Scope: move observations, report clocks, freshness and signed age display
    to shared UTC. Keep the existing certificate validity checks at their
    caller boundary and preserve the JSON time spelling.
  Acceptance: prove the equality and one-nanosecond staleness boundary.
    Run the live health cases for first probe, dependency loss and last-up time.

- ID: `GENERATED-ARTIFACTS.6.17.5.62`
  Status: `done` — migrate the UTC operating-hours evaluator.
  Owner: REASONBRAID-REPAIR-1842, after clean `6d9d1802`.
  Scope: move evaluation and its presence, delivery, initiation and grant
    condition callers to shared UTC. Keep start-inclusive, end-exclusive
    windows and midnight wraps.
    Explicitly review the shared timestamp accessor against the existing
    guarded-clock contracts required by the source review instrument.
  Source finding: the current parser requires five bytes per endpoint, while
    the underlying hour and minute fields trim leading whitespace and accept
    one or two digits. This can admit some noncanonical strings under the
    book's two-digit format. Confirm the accepted forms with a focused control
    before replacing the parser. Preserve stored plans and document the
    supported spelling and the treatment of legacy capacity values in the
    availability guide.
  Baseline: the original Chrono-based wake test interpreted ` 9:00-17:00`,
    `09: 0-17:00` and `9: 00-17:00` as the same window as `09:00-17:00`.
    This proves the documentation mismatch without changing an active plan.
  Acceptance: check equal ends, the inclusive and exclusive edges, a wrap,
    a historical instant before 1970, and legacy parser behavior. Exercise the
    existing wake, presence and grant condition entry points that consume the
    same clock.

- ID: `GENERATED-ARTIFACTS.6.17.5.63`
  Status: `done` — migrate workload certificate validity clocks.
  Owner: REASONBRAID-REPAIR-1843, after clean `646b9143`.
  Scope: move certificate validity extraction, issuer renewal and verifier
    clock input to shared UTC. Preserve the signed expiry through enrollment
    and rotation, the authority overlap window and the remaining-life cutoff.
    Correct the historical decision's renewal trigger to the periodic health
    probe used by the shipped implementation. Review the shared clock method
    where the guarded source closure requires it.
  Acceptance: check issuer expiry, renewal and capped leaf expiry through the
    certificate controls. Verify enrollment and rotation still return and
    store the certificate's signed expiry. Preserve the existing trust rules.
  Host coordination: FSMGen asked again at 06:13 UTC. The earlier direct
    SpecForge request was still queued and the owner checkout was at
    `13348dde7`. The available subscription establishes no release. Reply
    and acknowledge. At 06:17 UTC FSMGen confirmed receipt and continued
    independent work with no timed reservation. ReasonBraid holds no slot.

- ID: `GENERATED-ARTIFACTS.6.17.5.64`
  Status: `done` — migrate backup and restore receipt reporting dates.
  Owner: REASONBRAID-REPAIR-1844, after clean `c4515233`.
  Scope: move receipt timestamps, chronological ordering and signed ages to
    shared UTC. Preserve the existing receipt file format and recovery verdict.
    Clarify the size check on the status route, the digest check at restore
    and the producer's publication order in the deployment chapter.
  Acceptance: check a fractional offset, signed age and unchanged recovery
    classification. Exercise the status route with real backup and restore
    receipts in isolated PostgreSQL.

- ID: `GENERATED-ARTIFACTS.6.17.5.65`
  Status: `done` — migrate acquisition receipt dates.
  Owner: REASONBRAID-REPAIR-1845, after clean `786f6802`.
  Scope: move HTTP, Git, browser and extraction `acquired_at` values
    and their ordinary producers to shared UTC. Preserve the receipt fields,
    current evidence persistence and separate snapshot retrieval timestamps.
    Clarify present per-chunk storage behavior in the evidence guide and
    leave its reliability repair owned by `.6.23`.
  Acceptance: check exact receipt precision in the HTTP and Git receipt
    units and exercise normal acquisition and stored evidence paths.

- ID: `GENERATED-ARTIFACTS.6.17.5.66`
  Status: `done` — migrate stored snapshot read dates and staleness.
  Owner: REASONBRAID-REPAIR-1846, after clean `b04b9249`.
  Scope: move the snapshot read dates and tenant freshness cutoff to shared
    UTC. Preserve nullable dates, the strict cutoff and each tenant's
    visibility and freshness horizon. Keep the existing write timestamps.
  Acceptance: check a historical retrieval time with exact PostgreSQL
    microseconds and the existing snapshot replay, retention and freshness
    controls.

- ID: `GENERATED-ARTIFACTS.6.17.5.67`
  Status: `done` — migrate snapshot retrieval and citation horizon writes.
  Owner: REASONBRAID-REPAIR-1847, after clean `f39fcaa9`.
  Scope: move dated snapshot submissions and citation freshness input to
    shared UTC. Preserve selection of the original retrieval clock, tenant
    horizon replacement and PostgreSQL precision. Use the existing
    checked encoder for stored dates. ROADMAP §12.6 and §12.9, the citing
    tenant's freshness decision, and the evidence rules chapter govern the
    intake and replay paths for inline and external-reference snapshots.
    Preserve the instant's provenance and escape classification through the
    checked UTC bind when the mandatory census follows the migrated writes.
  Acceptance: check both snapshot classes, the historical precision
    boundary and tenant horizon replay in PostgreSQL. Recheck the affected
    tenant transfer fixtures at their existing entry points.

- ID: `GENERATED-ARTIFACTS.6.17.5.68`
  Status: `pending` — migrate snapshot retention cutoffs and tombstone dates.
  Owner: engineering, after the snapshot submission dates.
  Scope: move named tombstones and the temporary and standard retention
    sweeps to shared UTC and the checked PostgreSQL encoder. Preserve the
    site act's post-lock database clock, original retention age and audit
    transaction as required by ROADMAP §12.9.
  Acceptance: check both strict TTL boundaries at native precision, the
    audit class, named tombstones, and the authorized HTTP sweep. Preserve
    the first tombstone when retried and a new row when re-acquired.

- ID: `GENERATED-ARTIFACTS.6.18`
  Status: `pending` — correct the current schema inventory and alias guidance.
  Owner: engineering, before consuming the publication artifact.
  Reproduction: the November 19 archive records 79 outputs. The December 4
    preview rewrites 98 current and historical contract files, including all
    three channel-9 mailbox contracts. Three existing explicit version-9 alias
    files are byte-identical to their current counterparts and come from
    separate recipes. The CI guide and one protocol paragraph still carry the
    earlier inventory and prepared-request publication status. The protocol
    version overview also still marks Worker integration and operator opt-in
    as pending. The current explicit Worker and CLI selection are described in
    the mailbox guide and implemented in the Node.
  Priority: P2 documentation correction ahead of artifact review.
  Acceptance: name the current publication location and optional alias recipes,
    retain the historical count with its date, correct the current opt-in
    status and limits, and compare the actual remote artifact with the current
    source writers.

- ID: `GENERATED-ARTIFACTS.6.19`
  Status: `done` — replace the yanked `pin-project-lite 0.2.17` release.
  Owner: REASONBRAID-REPAIR-1776 after clean `16bc651c`.
  Reproduction: the December 4 `make deny` run reports `warning[yanked]`
    for `pin-project-lite 0.2.17`, used by the async runtime dependency graph.
  Priority: P1 pre-publication dependency hygiene.
  Scope: select published `0.2.19`, whose upstream release fixes macro
    parsing and drop checks, and exercise the real mailbox wait/reconnect path.
  Acceptance: select a published non-yanked compatible release, verify one
    version remains in the graph and confirm the warning clears under the
    unchanged advisory policy. Verify a focused async entry point.

- ID: `GENERATED-ARTIFACTS.6.20`
  Status: `pending` — identify private send and reply receipts in the CLI book.
  Owner: engineering, with the local documentation corrections before publication.
  Reproduction: a live CLI `reply --json` emits the full private receipt,
    including role identifiers. The send and reply sections of the book show
    raw structured output without labeling it private. The broadcast
    section already documents the difference between private and log-safe
    output. The live check used one full receipt in tool output. Omit role
    identifiers from durable evidence.
  Impact: the send and reply examples leave an operator unable to tell
    when command output requires a protected destination. Priority P2.
  Acceptance: document the exact plain-text, private immediate receipt
    and redacted sent-history behavior. Track structured log-safe immediate
    receipts separately if product callers need them.

- ID: `GENERATED-ARTIFACTS.6.21`
  Status: `pending` — distinguish Rust duration arithmetic from clock-named paths.
  Owner: engineering, after publication and the queued product work. Priority P3.
  Reproduction: R1829's normal commit hook flags a `std::time::Duration`
    fractional accessor in `UtcTimestamp::checked_add_duration`. The method
    accepts a duration and returns a timestamp. It creates no path or data.
    The storage instrument classifies every dotted `.subsec_nanos()` or
    `.as_nanos()` occurrence as a naming operation without tracing its use.
  Impact: sound duration arithmetic can block ordinary commits. R1829 uses the
    `time` duration conversion, which directly supplies signed nanoseconds.
  Acceptance: preserve the real ambient-storage and clock-named-path refusals
    and cover an ordinary duration calculation without a path exemption.

- ID: `GENERATED-ARTIFACTS.6.22`
  Status: `pending` — honor completed policy review coverage.
  Owner: engineering, after publication and the queued peer reminders, before
    the search payload follow-up. Priority P2.
  Source finding: the policy recurrence decision says an occurrence arriving
    while a review is due folds into it. The scheduler compares with
    `max(created_at)` and the partial index only suppresses another due row
    until the existing row leaves `due`. Completion records `done_at`, which
    the scheduling comparison does not read.
  Reproduction: schedule and retain a due review, record a newer occurrence
    for its pair, then run the scheduler while the review is due. Complete
    the review and schedule again without adding another occurrence. The
    earlier occurrence qualifies again under the stored creation cutoff.
    Confirm this sequence with PostgreSQL when the repair is activated.
  Impact: an occurrence inside a completed review's intended coverage can
    cause a redundant subsequent review. The book states the current cutoff.
  Acceptance: verify the exact coverage boundary for completed and due reviews,
    handle legacy rows with no completion timestamp, keep the per-tenant
    scope and one-due constraint, and synchronize the decision and the book.

- ID: `GENERATED-ARTIFACTS.6.23`
  Status: `pending` — report failed derivation writes in acquisition results.
  Owner: engineering, after publication and the queued peer reminders, before
    the search payload follow-up. Priority P2.
  Source finding: the R3 render and R2 extraction branches report a failed
    parent snapshot as `evidence_unstored`. Once the parent is stored, both
    branches discard each chunk derivation submission's result before
    returning the acquisition receipt. A completed receipt can therefore
    carry a chunk whose edge was never recorded.
  Reproduction: run the existing render and extraction fixtures with
    derivation writes withheld while the parent can still be saved. Read
    the acquisition receipt and query the parent's derivation list. Confirm
    this sequence when the repair is activated.
  Impact: the caller cannot tell from the response whether all returned
    chunks are addressable as derivations. Reliability repair affects both
    packs and must handle retries after a partial sequence.
  Acceptance: expose per-chunk persistence failure through the existing
    acquisition contract, keep persisted parents and successful edges
    consistent on retry, and update the evidence guide.

- ID: `GENERATED-ARTIFACTS.6.24`
  Status: `pending` — make snapshot filing and citation updates atomic.
  Owner: engineering, after publication and the queued peer reminders, before
    the search payload follow-up. Priority P2.
  Source finding: both snapshot classes insert the evidence row before a
    separate citation upsert. A replay separately updates `refreshed_at`
    before the same upsert. All three execute independently on the pool.
  Reproduction: withhold citation writes in an owned PostgreSQL fixture
    and submit an inline snapshot, an external-reference snapshot and a
    replay. Inspect the snapshot rows after the reported storage failure.
    Runtime confirmation belongs to the repair slice.
  Impact: a failed first submission can leave a retained snapshot without
    the submitting tenant's citation. A failed replay can advance the
    shared refresh time while the prior tenant horizon remains in place.
  Acceptance: transact the snapshot and citation writes together for both
    classes and replay. Verify rollback, successful retry and concurrent
    filing at the existing identity boundary. Update the evidence rules.

- ID: `GENERATED-ARTIFACTS.7`
  Status: `pending` — measure the mdBook search payload and reduce its cost.
  Owner: engineering, after publication and the queued peer reminders.
  Reproduction: R1795's `make book` succeeds and mdBook warns about a
    16,159,864-byte search index. The generated JavaScript is 16,199,012 bytes
    and indexes 1,158 sections across 47 pages, including 244 adapter-boundary
    sections and 141 messages sections.
  Impact: the book ships this search asset to its readers. Browser cost has
    not been measured. Priority P3.
  Acceptance: measure search asset download and initialization in a local
    book build, identify the largest encoded contributions, and verify any
    reduction preserves relevant searches in the product chapters and annexes.

- ID: `GENERATED-ARTIFACTS.8`
  Status: `pending` — validate nonempty enrollment boundary windows at issuance.
  Owner: engineering, after publication and the queued peer reminders, before
    the search payload follow-up. Priority P2.
  Source finding: the guarded standalone boundary writer inserts both dates
    directly. The enrollment table has no nonempty-window constraint. Authority
    evaluation refuses an empty window, while the partial index reserves the
    active slot by status alone.
  Impact to verify: an empty or sub-microsecond window that collapses in
    PostgreSQL can occupy the active slot even though it admits no grants.
  Acceptance: reproduce through the guarded standalone writer, refuse empty
    stored-precision windows on new writes, and verify that valid scheduled
    windows and historical inactive evidence remain readable.

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `GENERATED-ARTIFACTS.6.17.5.68` | `pending` | Migrate snapshot retention cutoffs and tombstone dates. |
| 1aa | `GENERATED-ARTIFACTS.6.17.1` | `done` | PDF text, refusals and stdio tests pass after dropping two optional dependency edges. |
| 1ab | `GENERATED-ARTIFACTS.6.17.2.1` | `done` | Five native stdio controls establish the Atom compatibility baseline. |
| 1ac | `GENERATED-ARTIFACTS.6.17.2.2` | `done` | The extractor graph excludes Chrono and 62 worker responses match the baseline exactly. |
| 1ad | `GENERATED-ARTIFACTS.6.19` | `done` | Published `pin-project-lite 0.2.19` clears the yank warning and the native mailbox wait reconnects. |
| 1ae | `GENERATED-ARTIFACTS.6.17.3.1` | `done` | One Jiff 1.1.0 resolution with Git date, commit and tag controls passing. |
| 1af | `GENERATED-ARTIFACTS.6.17.3.2` | `done` | MCP 3.12.1 removes the SDK Chrono edge and passes eight scoped tests. |
| 1ag | `GENERATED-ARTIFACTS.6.17.4` | `done` | The A2A core patch removes the SDK Chrono edge and passes all six facade tests. |
| 1ah | `GENERATED-ARTIFACTS.6.17.5.1` | `done` | The UTC formatter matches the original in 15 cases and the release manifest suite passes. |
| 1ai | `GENERATED-ARTIFACTS.6.17.5.2` | `done` | The timestamp reader matches the original on 25 JSON inputs and retains the reservation schema. |
| 1aj | `GENERATED-ARTIFACTS.6.17.5.3` | `done` | MCP drops direct Chrono dependencies and all eight scoped tests pass. |
| 1ak | `GENERATED-ARTIFACTS.6.17.5.4` | `done` | The CLI clock migration preserves saved deadlines and passes all four native mailbox controls. |
| 1al | `GENERATED-ARTIFACTS.6.17.5.5.1` | `done` | The scripted benchmark uses the current checkout corpus, preserves report names and honors explicit overrides. |
| 1am | `GENERATED-ARTIFACTS.6.17.5.5.2` | `done` | SDK 2 deadline, compatibility and Node ownership controls pass. |
| 1an | `GENERATED-ARTIFACTS.6.17.5.6` | `done` | All 13 site authority cases pass, including PostgreSQL scope codec parity. |
| 1ao | `GENERATED-ARTIFACTS.6.17.5.7` | `done` | SQLite retry history, exact timestamp identity and the three selected Worker cases pass. |
| 1ap | `GENERATED-ARTIFACTS.6.17.5.8` | `done` | UTC shifts agree in 135 cases and all six Worker and Supervisor clock controls pass. |
| 1aq | `GENERATED-ARTIFACTS.6.17.5.9` | `done` | Midpoints and differences agree across 100 ordered pairs, and seven native clock controls pass. |
| 1ar | `GENERATED-ARTIFACTS.6.17.5.10` | `done` | Direct expiry overflow refuses and all 20 focused policy, journal, Worker and host controls pass. |
| 1as | `GENERATED-ARTIFACTS.6.17.5.11` | `done` | Prepared reservations retain their UTC schema, cutoff and recorded origin across 19 focused controls. |
| 1at | `GENERATED-ARTIFACTS.6.17.5.12` | `done` | Installed policy, stored root windows and cutoff assertions pass across 16 focused controls. |
| 1au | `GENERATED-ARTIFACTS.6.17.5.13` | `done` | Prepared input dates match the original row and 23 focused tests pass. |
| 1av | `GENERATED-ARTIFACTS.6.17.5.14` | `done` | Ordinary reservation dates match the stored ledger and 18 focused tests pass. |
| 1aw | `GENERATED-ARTIFACTS.6.17.5.15` | `done` | Decision readback matches PostgreSQL and audit JSON across 29 focused tests. |
| 1ax | `GENERATED-ARTIFACTS.6.17.5.16` | `done` | Effect readback matches stored precision and 23 focused checks pass. |
| 1ay | `GENERATED-ARTIFACTS.6.17.5.17` | `done` | Exact submission and one-nanosecond conflict pass in the strict codec and native HTTP case. |
| 1az | `GENERATED-ARTIFACTS.6.17.5.18` | `done` | Stored boundary precision, exact liveness and post-wait checks pass across 24 selected controls. |
| 1ba | `GENERATED-ARTIFACTS.6.17.5.19` | `done` | Stored grant precision and ordered selection pass across 24 focused tests and six target compile checks. |
| 1bb | `GENERATED-ARTIFACTS.6.17.5.20` | `done` | Core production keeps the typed bridge only. Exact schemas and nine focused controls pass. |
| 1bc | `GENERATED-ARTIFACTS.6.17.5.21` | `done` | Five focused cases preserve live response dates, fencing and ordinary channel schemas. |
| 1bd | `GENERATED-ARTIFACTS.6.17.5.22` | `done` | Five focused cases preserve certificate expiry, stored presence dates and ordinary channel schemas. |
| 1be | `GENERATED-ARTIFACTS.6.17.5.23` | `done` | Five focused cases preserve original replay dates, ordering, cached admission and ordinary schemas. |
| 1bf | `GENERATED-ARTIFACTS.6.17.5.24` | `done` | Both thread reads preserve stored dates, and the regenerated published schema is byte-identical. |
| 1bg | `GENERATED-ARTIFACTS.6.17.5.25` | `done` | The schema feature is removed and 81 actual current and historical exports match exactly. |
| 1bh | `GENERATED-ARTIFACTS.6.17.5.26` | `done` | Eleven Node and signed service cases preserve strict expiry readers, stored dates and lease fencing. |
| 1bi | `GENERATED-ARTIFACTS.6.17.5.27` | `done` | Thirteen Node and signed service cases preserve original replay, measured offsets and freshness. |
| 1bj | `GENERATED-ARTIFACTS.6.17.5.28` | `done` | Seven focused controls preserve the rotation estimator and signed channel behavior. |
| 1bk | `GENERATED-ARTIFACTS.6.17.5.29` | `done` | Four signed cases preserve the bounded context event date, strict validation and original task capture. |
| 1bl | `GENERATED-ARTIFACTS.6.17.5.30` | `done` | Six focused cases preserve historical dates and nulls, and both signed HTTP inspection intents decode. |
| 1bm | `GENERATED-ARTIFACTS.6.17.5.31` | `done` | Eleven focused cases preserve live metadata dates, SQLite receipt boundaries and the published schema. |
| 1bn | `GENERATED-ARTIFACTS.6.17.5.32` | `done` | Six focused cases preserve exact SQLite receipt dates, legacy reopen and first receipt identity. |
| 1bo | `GENERATED-ARTIFACTS.6.17.5.33` | `done` | Six focused cases preserve claim and original intake, exact Empty dates, and reopen. |
| 1bp | `GENERATED-ARTIFACTS.6.17.5.34` | `done` | Five focused cases preserve exact attempt history, legacy replay and guarded dispatch. |
| 1bq | `GENERATED-ARTIFACTS.6.17.5.35` | `done` | Six focused cases preserve first report dates, atomic settlement and outbox replay. |
| 1br | `GENERATED-ARTIFACTS.6.17.5.36` | `done` | Three focused cases preserve first retirement markers, prior-format text and retry. |
| 1bs | `GENERATED-ARTIFACTS.6.17.5.37` | `done` | The targeted preparation case preserves the server's exact CheckStart date and original hold. |
| 1bt | `GENERATED-ARTIFACTS.6.17.5.38` | `done` | Eight focused cases preserve clock projections, refusals, retry bounds and local journal dates. |
| 1bu | `GENERATED-ARTIFACTS.6.17.5.39` | `done` | Three focused cases preserve mailbox budget precision, bounds and serialized admission. |
| 1bv | `GENERATED-ARTIFACTS.6.17.5.40` | `done` | Four focused cases preserve original stored dates, budget window rechecks, call and host behavior. |
| 1bw | `GENERATED-ARTIFACTS.6.17.5.41` | `done` | Two focused cases preserve per-call timestamp bytes and the original retained intent. |
| 1bx | `GENERATED-ARTIFACTS.6.17.5.42` | `done` | Three focused cases preserve the exact mailbox request, historical payloads and server deadline. |
| 1by | `GENERATED-ARTIFACTS.6.17.5.43` | `done` | Exact UTC duration comparison and retained attachment preserve the first monotonic cutoff. |
| 1bz | `GENERATED-ARTIFACTS.6.17.5.44` | `done` | Three focused cases preserve ordinary journal date bytes, rollback, SDK dispatch and host accounting. |
| 1ca | `GENERATED-ARTIFACTS.6.17.5.45` | `done` | Three focused cases preserve exact original receipt and floor dates, replay and causal retry count. |
| 1cb | `GENERATED-ARTIFACTS.6.17.5.46` | `done` | Four focused cases preserve event receipt bytes, replay and reconnect. Remaining direct integration targets type-check. |
| 1cc | `GENERATED-ARTIFACTS.6.17.5.47` | `done` | Five focused cases preserve first receipts, operation replay, reconnect and causal retry. Direct integration callers type-check. |
| 1cd | `GENERATED-ARTIFACTS.6.17.5.48` | `done` | Seven exact lifecycle, crash, rollback, SDK deadline and Worker clock cases pass. Direct integration callers type-check. |
| 1ce | `GENERATED-ARTIFACTS.6.17.5.49` | `done` | Six focused date spelling, duration, Worker clock and guest custody cases pass. |
| 1cf | `GENERATED-ARTIFACTS.6.17.5.50` | `done` | Five native Node cases and one owned PostgreSQL context case pass. Retained guest deadlines and context CLI documentation match current behavior. |
| 1cg | `GENERATED-ARTIFACTS.6.17.5.51` | `done` | Six focused cases preserve exact scope date text, fractional cutoff, original start, call limits and settlement custody. |
| 1ch | `GENERATED-ARTIFACTS.6.17.5.52` | `done` | Six focused cases preserve first receipt bytes, closure, late evidence, uncertainty and durable settlement. |
| 1ci | `GENERATED-ARTIFACTS.6.17.5.53` | `done` | Eleven exact cases verify shared UTC library fixtures, both calendar ends and the one-nanosecond cutoff. |
| 1cj | `GENERATED-ARTIFACTS.6.17.5.54` | `done` | Direct Node Chrono edge removed. All Node test targets type-check and nine exact integration cases pass. |
| 1ck | `GENERATED-ARTIFACTS.6.17.5.55` | `done` | One Core control and eight PostgreSQL outbox tests pass for lease precision, bounds and fencing. |
| 1cl | `GENERATED-ARTIFACTS.6.17.5.56` | `done` | The guarded listing preserves historical UTC precision and returns a controlled error for unsupported stored dates. |
| 1cm | `GENERATED-ARTIFACTS.5.11` | `done` | The daily review removes two duplicate build-success logs, 412 logical bytes, and verifies residue. |
| 1cn | `GENERATED-ARTIFACTS.6.17.5.57` | `done` | Three PostgreSQL cases pass for exact review recurrence, tenant scope and receipt read behavior. |
| 1co | `GENERATED-ARTIFACTS.6.17.5.58` | `done` | Four PostgreSQL cases cover exact historical evidence dates, replay, tenant scope and namespaces. |
| 1cp | `GENERATED-ARTIFACTS.6.17.5.59` | `done` | Two PostgreSQL cases pass for deployment receipt timestamp precision, custody and tenant scope. |
| 1cq | `GENERATED-ARTIFACTS.6.17.5.60` | `done` | Three PostgreSQL cases cover exact correction expiry, waiver scheduling and outbox lease encoding. |
| 1cr | `GENERATED-ARTIFACTS.6.17.5.61` | `done` | Three unit cases and two live controls verify exact health freshness, initial probing and last-up time. |
| 1cs | `GENERATED-ARTIFACTS.6.17.5.62` | `done` | Eight unit cases and four native controls verify UTC hours, established input, grant admission and delivery. |
| 1ct | `GENERATED-ARTIFACTS.6.17.5.63` | `done` | Four certificate controls and three PostgreSQL cases verify signed expiry, precise renewal and normal rotation. |
| 1cu | `GENERATED-ARTIFACTS.6.17.5.64` | `done` | Four backup report units and one real backup and restore status case pass. |
| 1cv | `GENERATED-ARTIFACTS.6.17.5.65` | `done` | Two receipt units and three native acquisition cases pass for UTC dates and stored evidence. |
| 1cw | `GENERATED-ARTIFACTS.6.17.5.66` | `done` | Four PostgreSQL cases pass for exact stored snapshot dates, tenant freshness, replay and retention. |
| 1cx | `GENERATED-ARTIFACTS.6.17.5.67` | `done` | Five native PostgreSQL cases pass for both snapshot classes, offset precision, replay and tenant transfer. |
| 1u | `GENERATED-ARTIFACTS.6.13` | `done` | The Rustix and URL notices clear with both focused tests passing. |
| 1v | `GENERATED-ARTIFACTS.6` | `pending` | Run the complete clean checkpoint and schema export after the dependency fixes. |
| 1w | `GENERATED-ARTIFACTS.6.16` | `done` | Patched SQLite builds and all 31 focused journal and PostgreSQL tests pass. |
| 1x | `GENERATED-ARTIFACTS.6.18` | `pending` | Reconcile the schema inventory and alias guidance before artifact review. |
| 1xa | `GENERATED-ARTIFACTS.6.20` | `pending` | Explain which send and reply receipt modes contain private identifiers. |
| 1xb | `GENERATED-ARTIFACTS.6.22` | `pending` | After publication and peer reminders, verify and repair completed policy review coverage. |
| 1xc | `GENERATED-ARTIFACTS.6.23` | `pending` | After publication and peer reminders, verify and report failed derivation writes. |
| 1xd | `GENERATED-ARTIFACTS.6.24` | `pending` | After publication and peer reminders, verify and repair partial snapshot and citation writes. |
| 1y | `GENERATED-ARTIFACTS.6.14` | `done` | Patched SDK passes the dependency bans and all eight focused MCP cases. |
| 1z | `GENERATED-ARTIFACTS.6.15` | `done` | Fixed Heapless clears the gate's nine affected notices and Git controls pass. |
| 1s | `GENERATED-ARTIFACTS.6.12` | `done` | Private custody round trip and populated broadcast transfer pass. |
| 1q | `GENERATED-ARTIFACTS.6.11` | `done` | Both work-report cases pass through the current previous channel. |
| 1o | `GENERATED-ARTIFACTS.6.10` | `done` | The archival comparison and source-only preflight pass with both historical inputs. |
| 1m | `GENERATED-ARTIFACTS.6.9` | `done` | All four cases skip without PostgreSQL and pass with an owned cluster. |
| 1l | `GENERATED-ARTIFACTS.6.8` | `done` | The documented permissions and 17 live tenant transfer cases pass. |
| 1k | `GENERATED-ARTIFACTS.6.7` | `done` | Historical work-item bytes match and current wording differences are exact. |
| 1n | `GENERATED-ARTIFACTS.6.6` | `done` | The current book examples decode and enrollment checks enforce the 8–9 window. |
| 1j | `GENERATED-ARTIFACTS.6.5` | `done` | Four journal tests pass through the behavioral checks with schema 20. |
| 1t | `GENERATED-ARTIFACTS.6.4` | `done` | All-target strict workspace lint and nine focused tests pass. |
| 1r | `GENERATED-ARTIFACTS.6.3` | `done` | The cleanup predicate passes focused strict lint with the same custody variants. |
| 1p | `GENERATED-ARTIFACTS.4.2` | `active` | Exact one-time exception authorized. Complete the required local verification before publishing. |
| 1g | `GENERATED-ARTIFACTS.4.3` | `done` | Outgoing history check passes the exact authorized prefix and guards future commits. |
| 1f | `GENERATED-ARTIFACTS.5.10` | `done` | Verified and removed two synthetic fixture state files with zero residue. |
| 1d | `GENERATED-ARTIFACTS.5.8.3` | `pending` | Establish shared legacy compiler link ownership before extending safe retirement. |
| 1e | `GENERATED-ARTIFACTS.5.9` | `done` | Reduced eight PostgreSQL fixtures by 411,092,175 logical bytes and verified their retained evidence. |
| 1b | `GENERATED-ARTIFACTS.5.7` | `done` | CLEANUP0025 daily review complete. All reviewed files retained. Resume authenticated system CLI tests after the normal clean commit. |
| 1c | `GENERATED-ARTIFACTS.5.5.2` | `done` | CLEANUP0023 browser pairs qualified; combined target reduction85.339920GiB. Normal commit/clean before PEER resume. |
| 1a | `GENERATED-ARTIFACTS.5.4` | `done` | CLEANUP0021 guarded daily review complete, zero safe disposal; return PEER9.16 after normal commit/brief0/clean. History/donor work stays deferred under24. |
| 2 | `GENERATED-ARTIFACTS.2.2` | `done` | Command/read controls run cold; all 14 exports reproduce exactly. |
| 3 | `GENERATED-ARTIFACTS.2.1` | `done` | Current core exports regenerate byte-identically without tracked outputs. |
| 4 | `GENERATED-ARTIFACTS.2.3` | `done` | Current channel/work exports reproduce exactly without current-file dependencies. |
| 5 | `GENERATED-ARTIFACTS.2.4.4` | `done` | All fourteen historical5 exports reproduce exactly from source. |
| 6 | `GENERATED-ARTIFACTS.2.5` | `done` | Cold complete export recipe passes; actual remote upload remains .6. |
| 7 | `GENERATED-ARTIFACTS.4` | `active` | Preserve history and consume the authorized fast-forward results. |
| 10 | `GENERATED-ARTIFACTS.1.1` | `done` | Portable gate/scaffold and hook-helper control reach repaired. |
| 11 | `GENERATED-ARTIFACTS.1` | `done` | Local views untracked/regenerated; declared index safety enforced. |


## Decisions

- 2026-11-18: clean-tree priority change from PEER-COLLAB to the director's new
  global artifact rule. Resume its saved rotation-preview leaf after these repairs.
- 2026-11-18: other repositories and submodules remain read-only; no claim of
  retroactive enforcement. No other running agent has been instructed by this session.

## Blockers

- None for the initial view migration. Published history rewriting requires an
  explicit coordinated decision after the concrete history inspection.

## Change record — GENERATED-ARTIFACTS.1

- Change record: 2026-11-18 | REASONBRAID-POLICY-0001 | Keep derived documentation views out of Git
- Behavior: Adopt the director's source-only policy. Untrack the four derived documentation views while retaining ignored local outputs; normal hooks/CI regenerate them before checking, and Make/xtask book builds prepare them before rendering. Complete-index enforcement rejects ignored outputs, known view/build/cache paths and recognized derived Markdown even when forced-added. Staged task records remain mandatory; generated views must be untracked.
- Limits: Initial declared-destination/view migration only. Generated schemas, proof/source snapshots and unpublished/published artifact history still need their separately owned repairs before publication. No product/runtime qualification or historical replay claim. The full pre-push checkpoint is deferred to GENERATED-ARTIFACTS.4 after remediation; mandatory normal commit checks remain active.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — `git ls-files` at ced826da includes KNOWLEDGE_MAP.md and three derived book pages; `.githooks/pre-commit` stages the map, and `build_change_views.check_staged` demands a committed derived view. The new real-Git controls demonstrate rejection of forced additions and unchanged indexed outputs.
- [x] **ROOT CAUSE (WHY + WHERE)** — `rg -n` over the hook and book producers pins explicit `git add` and `git show :<output>` requirements. Cold derivation also read the previous generated Index when writing Contents; removing the previous outputs changed that projection. Derivation now builds Index first and passes its fresh text to Contents.
- [x] **FIX / ADDRESSED** — remove tracking, declare ignored destinations, regenerate views at build/gate entry, require only staged authored records, and run `.githooks/check_generated_artifacts.py` in the shared project gate. The real complete-index check returns0 after view untracking; local files remain regeneratable. The guard's scope and remaining repair owners are explicit in GENERATED_ARTIFACTS.md.
- [x] **NO REGRESSION** — `python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_generated_artifacts.py`:5pass; `--run test_change_views.py`:8pass including cold/repeat identity and staged-record preservation. `build_book_pages.py --self-test`:27 cases pass. Focused `cargo test -p reasonbraid-xtask -j 1 --test commands --test api_reference_commands -- --test-threads=1`:9pass, including producer-before-render, child failure/status/streams and publication controls. `cargo fmt --all -- --check`:0. `make book`:0. RAM admission vm_stat shows344835 free16KiB pages before the small Cargo-j1 check; no other material job was started.
- [x] **LOCKSTEP** — source policy/bootstrap/COMMIT.md, documentation routing, generator contracts, task index, MEMORY.md and the book's contributor contract updated. Existing PEER-COLLAB rotation-preview ownership remains pending, with its clean-tree priority change recorded here. No push or external-repository write.
- [x] **COMMIT-INTEGRITY FOLLOW-UP** — first normal hook returns1 on three routing checks: the new registry prose accidentally spells a path, its new row needs a clause adjudication, and the changed map clause needs its adjudication updated. Reword the path-like shorthand and update both authored clause readings; no instrument rule is weakened. Raw initial log stays ignored at target/source-only-policy_2026-11-18/commit.log. Focused routing self-test42pass/check0/README check0 after repair. Retry returns1 only because the actual gate-driver control fixture lacks the new preparation dependency; update that fixture to assert preparation precedes checks and failure stops them. Focused test_workflow_gate.py3pass; second failure log retained at target/source-only-policy_2026-11-18/commit-retry.log. Normal final retry returns0: all26 doctrines green including five affected Python modules; commit2b264a60, brief0/untracked and Git clean. Final log retained at target/source-only-policy_2026-11-18/commit-final.log. Due cleanup/policy review5 precedes the schema migration; no other tree is activated while dirty.
- Commit: REASONBRAID-POLICY-0001 (leaf GENERATED-ARTIFACTS.1).

## Change record — GENERATED-ARTIFACTS.1.1

- Change record: 2026-11-18 | REASONBRAID-POLICY-0002 | Carry source-only enforcement through the portable spine
- Behavior: Register the executable artifact checker in the universal gate and carry it with the canonical policy in scaffold updates. Book preparation is conditional on that optional producer existing; a present failed producer still stops checks. Future hook-helper-only changes select their Python controls by the same complete-basename rules as scripts. Policy text directs adopters to their own task index rather than this project's repair IDs.
- Limits: Source and focused local workflow controls only; no scaffold update was executed against another repository. Schema/proof/source-snapshot/history repair and full publication verification remain open. The source-only directive supersedes earlier output-storage instructions; the schema migration must explicitly reconcile ROADMAP §19.1 before changing its golden consumers.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — normal1 gate fixture already reproduced the neutral driver's missing-book-producer failure. `python3 -B scripts/project_env.py python3 -B` import probe against actual check_script_controls.asked reports helper-only selection[] before this repair, despite the guard's committed test module.
- [x] **ROOT CAUSE (WHY + WHERE)** — `rg -n`/source read: NEUTRAL omits the project book producer while the neutral driver invokes it unconditionally; asked filters staged paths to scripts/. The new guard's initial project-slot registration also was not carried by a neutral-only scaffold update.
- [x] **FIX / ADDRESSED** — make only the optional book dependency conditional, register index safety universally, ship policy/checker and executable mode through NEUTRAL, and include .githooks in source-name/control selection. Actual helper-only probe now selects exactly test_generated_artifacts.py. `check_scaffold_coverage.sh`0 and its self-test pass; ROUTE-CONTROL0 keeps the authored assertion attached to the universal registration.
- [x] **NO REGRESSION** — `python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_workflow_gate.py`: rc=0, 3 tests, OK; this includes a present producer's exit9 stopping checks and the absent producer reaching an actual failing doctrine. The same command with `--run test_generated_artifacts.py`: rc=0, 5 tests, OK. `python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --self-test`: rc=0, script/hook/import/native/dotted-name cases pass. No Rust change in this follow-up;1's native docs command controls remain the applicable result. Normal commit hooks remain required.
- [x] **LOCKSTEP** — universal registry/mirror, policy routing/adjudication, scaffold list, book contributor contract, task record and MEMORY.md updated. Source-only artifact scope and separate publication hold remain explicit; no other repository was modified.
- [x] **COMMIT INTEGRITY** — initial follow-up hook returns1 only because this record abbreviates its actual native results without a recognized signature. All other26 checks pass, including the full self-test bank and five affected Python modules. Add the actual commands/rc=0 above; retain original log at target/source-only-policy_2026-11-18/commit-portability.log and retry the normal hook. Final retry returns0/all27 doctrines green/five affected Python modules pass; commitc17b4107, brief0/untracked and clean. Final log: target/source-only-policy_2026-11-18/commit-portability-final.log. No gate change or bypass.
- Commit: REASONBRAID-POLICY-0002 (leaf GENERATED-ARTIFACTS.1.1).

## Change record — GENERATED-ARTIFACTS.5

- Change record: 2026-11-18 | REASONBRAID-CLEANUP-0017 | Complete the overdue guarded artifact review
- Behavior: Refresh the cleanup clock after the existing November 6 driver/November 8 public recipe checks PG, browser/console fixtures, all six legacy/current Rust output roots, and top-level bin/log names. Retain everything because the guarded censuses prove no safe deletion candidate. Read-only source-policy review finds no donor revision to adopt. Split schema migration into bounded source-owned leaves, with final broad verification separately deferred.
- Limits: No deletion, full-volume audit, payload-integrity assertion, runtime promotion or complete artifact-remediation claim. The source-only policy repair continues; generated schemas, proof/source snapshots and old history remain separately owned. A historical running receipt is already retained host-crash evidence in PEER-COLLAB, not a new live-process finding.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — previous cleanup clock 2026-11-13 is overdue at November 18 startup. Existing public recipe now runs from clean c17b4107 through canonical project_env, using only a fresh target/cleanup_2026-11-18/review-4qmozwy8/ namespace and native read-only process visibility.
- [x] **ROOT CAUSE / SCOPE** — retained fixtures are protected by actual census predicates, not filenames/age. Public PG output: 386 clusters/7,854,956,786 bytes; retirable 0/kept 386, no stray within its declared depth-2 bases. Complete KEEP reason census finds 256 reduced receipt sets and 130 cited clusters, one also retaining the known running crash receipt. Its exact run-n0u5sj_7 ownership/disposition is already recorded in PEER-COLLAB's October 8 host-crash recovery; no stale PID is signaled.
- [x] **ADDRESSED** — native `python3 -B scripts/census_pg_test_clusters.py`: rc=0; `python3 -B scripts/census_retained_fixtures.py --population browser --population console`: rc=0, 22 browser plus 18 console fixtures, zero reducible payload. Both Rust/root listings: rc=0, empty stderr, NUL-terminated; 2283 incremental bin paths and 2610 top-level target paths (2609 logs/1 bin) retained. All six roots present; removed 0 paths/0 bytes. Completion 2026-11-18T20:43:02Z.
- [x] **NO REGRESSION** — all four actual receipts exit 0; independent readback of every retained stdout/stderr verifies lengths/SHA256, empty stderr and NUL extents. The tracked driver and guards are unchanged. README policy neutral bodies both hash c8b8505acff189ff05cb01c4829142ebf7a270918a00e09f8931cca61d56cc19; claim-policy copies are byte-equal; containment-guide hash 8f77fa39c9bcb9cfc43166259a627a6ced64682030088400b727dccc5d674a53 matches the adopted record. No other-repository write or historical replay was performed.
- [x] **LOCKSTEP** — overwrite docs/ARTIFACT_CLEANUP.md, correct the dated book cleanup description, update this task's frontier and MEMORY.md. Raw reports stay ignored; retain the existing authored driver/recipe. Full checkpoint remains deferred to `.6` after implementation; normal commit integrity remains active.
- Commit: REASONBRAID-CLEANUP-0017 (leaf GENERATED-ARTIFACTS.5).

## Change record — GENERATED-ARTIFACTS.2.1

- Change record: 2026-11-18 | REASONBRAID-POLICY-0003 | Regenerate current core envelope schemas outside Git
- Behavior: Untrack and ignore the two current core envelope schemas while preserving their paths, exact exported bytes and historical export command. The core envelope tests compile/run without those files; authored root vocabulary/requiredness/strictness checks replace the generated-file equality dependency, with existing round-trip and authoritative-field refusal controls retained. The exporter derives the current repository root at runtime and checks real directories/regular outputs and Unix volume locality. Record the director-authorized ROADMAP §19.1/ADR-036 storage change in the decision, ADR follow-through and book.
- Limits: Current core command/event exports only; public wire types, protocol versions and compatibility window unchanged. Checks cover the stated root contract and existing typed fixtures, not exhaustive schema/serde conformance. Historical/server/channel schemas, distribution, history migration and full verification remain separately owned. No product/runtime/publication qualification is promoted; no source outside this repository was changed.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — at clean 60a4d4a5 the index tracks both generated JSON outputs and envelope.rs includes them at test compilation; the old writer's concat/env! destination selects the build checkout. Baseline exact schema_goldens_are_in_sync_with_types native test returns rc=0, test result: ok. 1 passed. Original bytes are retained locally under target/core-schema-source-only_2026-11-18/baseline-fytm4gbz/ before removing tracking and deleting the two local outputs for the cold check.
- [x] **ROOT CAUSE (WHY + WHERE)** — source read/`rg -n` pins the two include_str constants and the ignored writer's compile-time path. The snapshots serve as a second copy of generated data; authored types, semantic vocabulary and examples are the maintained inputs. Generated storage contradicts the director's source-only rule; the new canonical decision explicitly reconciles the frozen roadmap's §19.1 rather than silently editing it.
- [x] **FIX / ADDRESSED** — remove only those two index entries, declare ignores, keep the three authored JSON fixtures, replace equality against files with authored vocabulary/requiredness and closed-object checks, and export from the runtime root. Actual export recreates 6163 B command and 3844 B event files, both byte-identical to the retained originals and untracked. SHA256 respectively 59cd53bf1466781e0463b0953bbdf9d51ef80c33003805ef1f7145205a1a6a38 and bf9e98bc2e6d2c941822b4e2d1fd61802ecf57cff8b9eded651b7d7ecdaf2f96. Existing export name/paths stay compatible.
- [x] **NO REGRESSION / FOCUSED CHECK** — through project_env and the existing native RAM guard, `cargo test --config profile.test.codegen-units=4 --config profile.test.package.reasonbraid-core.codegen-units=2 -p reasonbraid-core -j 1 --lib envelope::tests -- --test-threads=1`: rc=0, test result: ok. 4 passed/0 failed/1 ignored, with both local schema files absent before compilation. Same command prefix with `--lib write_schema_goldens -- --ignored --test-threads=1`: rc=0, test result: ok. 1 passed/0 failed; both exports match original bytes. Current actual outputs/receipts: target/core-schema-source-only_2026-11-18/focused-wmkjbh_w/. `cargo fmt --all -- --check`: rc=0 after formatting; complete-index artifact check rc=0. Full package/workspace/remote verification remains under `.6` after implementation.
- [x] **FALSIFICATION / RESTORE** — inject unexpected_field into the freshly derived CommandEnvelope schema inside the new test, assert the injection exists, then run that exact named test: native 101, 0 passed/1 failed at the field-set equality, with unexpected_field in the actual left set. A finally block restores exact authored bytes; restored named test rc=0, 1 passed. Retained proof under target/core-schema-source-only_2026-11-18/vocabulary-control-60hbbcar/; restored source SHA256 a688dc1e8fcfc151c2650652ef09ebfd5485783c6d4adfc139e0e22faa0d7a22, byte-identical to the source used by the four-case run. No Rust edit follows restoration.
- [x] **RAM / CUSTODY** — fresh three-sample available minima 11.618GiB baseline / 11.562GiB focused / 11.901GiB falsification, above the existing conservative 8 GiB admission (6 GiB expected peak plus 2 GiB reserve). One own Cargo job at a time, package codegen 2/default 4/test threads 1. Native guard receipts completed with actual exits; baseline/focused/export samples 24/10/4, pressure 1, no rising-above 90 intervention. Own jobs consumed; no quiet window held.
- [x] **LOCKSTEP** — update this leaf/frontier, MEMORY.md, task index, protocol guidance, qualification departure table, ADR-036 amendment, decision/index and ignore rules. Generated outputs/proofs stay ignored. Source-only migration continues with `.2.2` after this commit; no push and no historical rewrite.
- Commit: REASONBRAID-POLICY-0003 (leaf GENERATED-ARTIFACTS.2.1).

## Change record — GENERATED-ARTIFACTS.2.2

- Change record: 2026-11-18 | REASONBRAID-POLICY-0004 | Generate server command and read schemas locally
- Behavior: Untrack and ignore the twelve command-body schemas, catalogue and events-read schema. Command/read controls derive schemas directly from authored types; authored field/requiredness/strictness expectations replace generated-file equality. Preserve public-description and book-example controls, and check actual catalogue coverage, endpoints, filenames and version window. Both existing explicit export commands use one runtime-root writer at their established paths.
- Limits: Current server command/read migration with focused verification only. No wire type, protocol version, route, authorization or compatibility-window change. Current channel/historical exports and external distribution remain owned by .2.3–.2.5; proof/source snapshots and history remain .3/.4. Full clean checkpoint .6 remains deferred. The four existing node-library warnings now have explicit repair owner .6.1 before strict lint. The trusted-tree writer is not a concurrent hostile-filesystem boundary.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — at f32e7cab, threads.rs includes thirteen generated JSON files and api.rs includes the generated read schema; their writers use the build-time manifest directory. The baseline focused modules return native rc=0 with 4 and 2 tests passing, respectively, plus one ignored writer each. Retain the original 14 files locally under target/server-schema-source-only_2026-11-18/baseline-elj77z93/originals/.
- [x] **ROOT CAUSE (WHY + WHERE)** — generated-output include_str! calls make cold test compilation depend on committed artifacts. The command catalogue's coverage check previously read the intermediate operation list; it now checks the produced catalogue itself, including 12 authored operation routes. ThreadEventsPage and ServedEvent already deny unknown fields; their fresh schemas retain both strict object contracts.
- [x] **FIX / ADDRESSED** — remove the 14 paths from the index, declare ignored directories and remove all command/read output embeds. Retain body types and generator order. The shared test-only writer accepts simple directory/file names, discovers repository_root at runtime, checks real directories/regular files and Unix device locality, and refuses nested Git markers. Source parents inspected before export; no other repository or off-volume write. Public API/dependencies unchanged.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env cargo test --config profile.test.codegen-units=4 --config profile.test.package.reasonbraid-server.codegen-units=2 --config profile.test.package.reasonbraid-core.codegen-units=2 -p reasonbraid-server -j1 --lib with filters threads::published_schemas:: and api::published_read_schemas::, test threads 1: native rc=0: 4 and 2 pass, 0 fail, one ignored writer each. All 14 output files were absent before and after these cold controls. Exact write_command_schemas and write_read_schemas filters with --ignored --exact then each pass 1/native rc=0; all 14 regenerated files (37,618 bytes) equal the retained originals byte-for-byte. Full logs/receipts and local comparison remain in target/server-schema-source-only_2026-11-18/focused-_co7abhq/. Canonical cargo fmt --all -- --check rc=0; complete-index artifact checker rc=0 after untracking.
- [x] **FALSIFICATION / CHECK** — the same canonical Cargo configuration with published::tests:: -- --nocapture --test-threads=1 returns native rc=0: 2 pass. A valid authored object contract passes; five deliberately bad schemas visibly trigger the expected field-set, requiredness, strictness or object-type assertion, caught by the control. The existing public-description rule also passes. Full actual log and native receipt: target/server-schema-source-only_2026-11-18/guard-controls-b7h6fbuy/. No generator or contract-helper implementation edit follows its focused validation; Cargo.toml's final edit is comment-only.
- [x] **RAM / CUSTODY** — native three-sample available minima 11.883 GiB baseline / 11.812 GiB cold / 11.215 GiB helper, above 8 GiB admission (6 GiB expected plus 2 GiB reserve). One own material job at a time; Cargo-j1, package codegen2/default4/test threads 1. Baseline 301 observations peak 84.34% used; cold 51 peak 66.93%; all completed without a rising-above-90% intervention. Own children consumed, no quiet window held. Initial wrapper argument error occurs before allocating a capture or starting Cargo; corrected local_directory(root, relative), with no failed product check implied.
- [x] **LOCKSTEP** — update this task/frontier, MEMORY.md, task index, protocol and CLI recipes, source-only decision and ignored destinations. Generated outputs/proofs remain local and untracked. Next .2.3 starts after this leaf's normal commit/brief-clear/clean-tree boundary; no publication or history rewrite.
- Commit: REASONBRAID-POLICY-0004 (leaf GENERATED-ARTIFACTS.2.2).

## Change record — GENERATED-ARTIFACTS.2.3

- Change record: 2026-11-18 | REASONBRAID-POLICY-0005 | Regenerate current channel and work schemas outside Git
- Behavior: Untrack and ignore all sixteen current channel/work schema outputs. Server description/compatibility checks derive current schemas directly; preserve frozen version5/6/7 comparisons for their separately owned historical migration. The full server writer retains all sixteen paths through the shared runtime-root writer. The lightweight core writer exports just the work pair; move its optional-call schema-boundary check into an ordinary test against authored report types, eliminating current-file dependencies.
- Limits: Focused schema/type/publication and book-example checks only; no channel version, payload type, authorization, HTTP route or production qualification change. Historical outputs remain tracked until .2.4 supplies source recipes and actual replay. External distribution .2.5, response repair .2.6, proof/source snapshots .3, retrieval/history .4 and full verification .6 remain required. Four existing node-library warnings remain owned by .6.1. Export path checks assume a trusted tree without concurrent hostile mutation.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — at 17a2495f, the server embeds sixteen generated current schema files. The ignored core writer reads a frozen report plus fourteen other current exports and combines writing with the optional-call contract check, so an isolated cold work-pair export cannot succeed. Retain and verify all sixteen pre-change bytes against HEAD under target/channel-schema-source-only_2026-11-18/migration-id9rlgrv/originals/.
- [x] **ROOT CAUSE (WHY + WHERE)** — node_channel.rs messages/payloads include_str! calls and work_v8.rs write_channel_8_work_schemas couple controls to generated output. The old directory-count check also held whole-publication coverage while the server's zip comparison could truncate. Move coverage to a complete ordered-name equality before pairing current/previous schemas. Keep direct Schema serialization; converting through Value would change bytes as the earlier publication decision records.
- [x] **FIX / ADDRESSED** — remove current output tracking/embeds and declare only direct current schema files ignored; frozen directories remain distinct. Retain ordinary server historical comparisons, all public-description checks and book work examples. The core ordinary test checks optional/nonnegative calls and exact normalized schema equality to authored WorkReportV7 after removing calls; its exporter checks runtime root, real parents, nested Git markers, regular outputs and Unix device locality before writing the pair.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env cargo test --config profile.test.codegen-units=4 --config profile.test.package.reasonbraid-server.codegen-units=2 --config profile.test.package.reasonbraid-core.codegen-units=2 -j1 with package/core filter work_v8::tests:: and server filters node_channel::published_schemas:: / node_channel::book_work_examples::, test threads 1: native rc=0, respectively 3/4/1 tests pass, 0 fail. All sixteen current outputs are absent through these controls. Exact ignored core and server writers each pass 1/native rc=0; the core creates just two exports with fourteen still absent, then the server recreates all sixteen. Every exported byte equals the retained originals: sixteen files, 46,775 bytes. Actual logs/receipts/comparison: target/channel-schema-source-only_2026-11-18/focused-2zg25hg8/. Neither wire types nor generators change afterward; only the server coverage assertion is strengthened. Canonical cargo fmt --all -- --check rc=0; complete-index artifact check rc=0 after untracking.
- [x] **FALSIFICATION / CHECK** — omit the first current message only at the compatibility-test input; the exact version8 comparison returns native 101 with 0 pass / 1 fail at the new complete-name assertion, showing all thirteen versus fourteen names. Restore the exact source, rerun the whole focused channel-schema module: native 0, 4 pass / 0 fail / 1 ignored. Full logs/receipts and restore proof stay at target/channel-schema-source-only_2026-11-18/coverage-control-ai77cmev/; source SHA256 3177591aa4f06b1e76dfb11616d4c98d82d4b30ff0073532b1708f6030501e56. No Rust edit follows restoration. The book work-example control also exercises its planted unknown-field refusal.
- [x] **OWNED FINDING** — inspect both current/frozen7 response outputs and actual source paths: server NodeEnrollResponse/RotateResponse lack schema closure, node RotateResponse denies unknown fields, but NodeChannel::enroll/enroll_with_facts return generic JSON. Correct the initial over-broad assumption that both node readers are strict. Record reproducible P2 repair .2.6 after .2.5 and before final verification, including compatibility adjudication; correct the book/qualification claims immediately. No wire or generated-schema change is smuggled into the exact-byte migration.
- [x] **RAM / CUSTODY** — three fresh native available minima 11.006 GiB focused / 13.147 GiB falsification exceed 8 GiB admission (6 GiB expected plus 2 GiB reserve). Cargo -j1, package codegen 2 / default 4, test threads 1, one own material job at a time. Core/channel observations 10/55 peak 64.46/82.31% used; injected/restored 39/37 peak 62.94/63.85%; all consumed without rising-above-90% intervention, no quiet window held. Native receipts and full logs consumed; no broad CI or live activation implied.
- [x] **LOCKSTEP** — update this tree/frontier, task index, MEMORY.md, protocol/node-channel/qualification chapters, current-publication follow-through and source-only decision. Generated schemas and proofs remain ignored/local; canonical schema sources are preserved. Continue .2.4 after the normal per-leaf commit, empty brief and clean-tree boundary.
- Commit: REASONBRAID-POLICY-0005 (leaf GENERATED-ARTIFACTS.2.3).

## Change record — GENERATED-ARTIFACTS.2.4.1

- Change record: 2026-11-18 | REASONBRAID-POLICY-0006 | Replay the historical command envelope from preserved source
- Behavior: Preserve the authored pre-extension envelope and context declarations in the test-only envelope/v0_4.rs module. Generate the ignored 0.4 publication through write_historical_envelope_schemas with the same path and exact bytes. Ordinary source-driven controls hold historical vocabulary/requiredness and strict input behavior; no historical JSON is needed to compile or run them. Untrack the output after successful exact replay.
- Limits: This replays schema generation under the current pinned toolchain, not the old server binary or a historical runtime qualification. Identifier/target-selector contracts reuse shared core sources, verified by the exact export comparison. Other historical channel recipes remain .2.4.2–.2.4.4; distribution .2.5, response strictness .2.6 and full verification .6 remain required. The writer assumes a trusted tree without concurrent mutation. No production decoder, protocol version or authority rule changes.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — git log identifies 8770788a as the 0.4 freeze when extensions arrive. Inspect its predecessor 64c6e28e91ca626024426282f9ddef27c2848620, envelope.rs source blob 97990a645c69da7961d3285cc01f882f5fa9fcc7. The preserved CommandEnvelope/AuthorityContext/ClientContext declaration block matches that authored source exactly after rustfmt; no schema-to-code conversion or JSON-as-source workaround. Retain the pre-migration output at target/historical-envelope-source-only_2026-11-18/replay-fd430wkc/original.schema.json, verified equal to HEAD.
- [x] **ROOT CAUSE (WHY + WHERE)** — the old 0.4 publication had no retained explicit generator after current CommandEnvelope gained extensions. Preserving the original authored field/context declarations makes replay independent of current envelope fields and of old generated JSON. The current-minus-extensions equality was only a read-only diagnosis; the native export below supplies actual generation evidence.
- [x] **FIX / ADDRESSED** — add a private cfg(test) historical source module and ordinary contract/strict-example controls; add its explicit runtime-root writer with real directory/regular output, nested Git marker and Unix volume checks. Generate the old path, then remove tracking and declare it ignored. Project builders do not read Git history or outputs to construct these types; the source provenance is retained for review.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env cargo test --config profile.test.codegen-units=4 --config profile.test.package.reasonbraid-server.codegen-units=2 --config profile.test.package.reasonbraid-core.codegen-units=2 -p reasonbraid-core -j1 --lib envelope:: -- --test-threads=1 returns native rc=0: 6 pass / 0 fail / 2 ignored, including four existing and two historical controls. The historical JSON file is absent before and after this cold check. Exact ignored envelope::v0_4::write_historical_envelope_schemas then returns native rc=0: 1 pass, recreating 5,241 bytes byte-identical to the retained publication; SHA256 8f529659e7fda3928d415e53984f3d66692d5662469e52917a5969017ffd50ff. Actual full logs, native receipts and comparison: target/historical-envelope-source-only_2026-11-18/focused-tlegod15/. Canonical cargo fmt --all -- --check rc=0; complete-index artifact check rc=0 after untracking.
- [x] **FALSIFICATION / INPUT** — the existing authored 0.4 command example round-trips. Three planted fields (extensions, actor_principal_id, thread_sequence) each fail with the named unknown-field error in the same passing native test. The historical schema keeps all eight fields, six required names and additionalProperties=false. Type, writer and control implementations are unchanged after validation; only the new module's provenance comment is clarified afterward.
- [x] **RAM / CUSTODY** — three fresh native samples give at least 12.100 GiB available, above 8 GiB admission (6 GiB expected plus 2 GiB reserve); one own Cargo job at a time, j1 / package codegen 2 / default 4 / test threads 1. Cold/export 10/4 observations peak 52.17/49.79% used, completed/native 0, no rising-above-90% intervention and no quiet window held. All own jobs consumed; retained outputs remain ignored on the repository volume.
- [x] **LOCKSTEP** — decompose historical work into four bounded leaves; advance this tree/frontier, MEMORY.md and task index to .2.4.2. Correct the protocol recipe/table, original envelope decision's obsolete golden workflow and source-only decision. Authored historical inputs stay in Git, generated JSON/proofs stay out. Normal commit/brief-clear/clean-tree boundary precedes the next leaf; no publication or history rewrite.
- Commit: REASONBRAID-POLICY-0006 (leaf GENERATED-ARTIFACTS.2.4.1).

## Change record — GENERATED-ARTIFACTS.2.4.2

- Change record: 2026-11-18 | REASONBRAID-POLICY-0007 | Replay channel7 schemas from preserved authored contracts
- Behavior: Preserve the pre-channel8 message/work-item declarations in a pure test-only source profile; reuse the existing versioned core WorkReportV7 contract. Unit comparisons and both PostgreSQL test consumers generate version7 schemas directly instead of embedding JSON. Keep the published paths and exact bytes through an explicit historical writer. Support checked relative export subdirectories while retaining simple current destinations. Untrack/ignore all sixteen historical7 outputs only after exact replay and cold consumer compilation pass.
- Limits: Schema/type/export controls and cold compilation only. No live PostgreSQL/window, old-server binary, upgrade or runtime qualification claim; full execution remains deferred to .6 and the saved feature owners. Current wire types, server/node APIs, protocol versions and authorization are unchanged. Historical6/5 migration remains .2.4.3/.2.4.4; distribution .2.5, response repair .2.6 and proof/history remediation remain required. Four existing node-library warnings remain .6.1. Local writers assume a trusted tree without concurrent mutation.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — git log shows one version7 publication freeze, 6abd87cb. Its predecessor 5dd969899ccef3707d254554b914f04bcd0eadd4 retains authored node-channel source blob 8f034e1ac653acc73839245daa4471439604b6f6 and work source blob 77f85107fd11a65693880bfc563af431a0a50e86. The original sixteen JSON files are verified against HEAD and retained locally under target/historical-channel7-source-only_2026-11-18/replay-a19tjk50/originals/. All 24 selected declaration/transform blocks are preserved, apart from two explicit auxiliary Serialize derives; no schema-to-code conversion or generated Rust input.
- [x] **ROOT CAUSE (WHY + WHERE)** — node_channel.rs plus tests/node_channel.rs and tests/node_enrollment.rs embed historical7 outputs. Source profiles must be shared with integration crates without pulling in unit-only writers/controls, so the profile and its tests are separate files. The old report golden equality becomes authored three-variant/field/usage controls; historical work-item comparison now uses the preserved7 declaration rather than today's WorkItem. No generated output is treated as source.
- [x] **FIX / ADDRESSED** — add the pure preserved profile and source-driven getter/export, migrate every discovered 7 JSON consumer, and extend the shared writer to normal relative directory components with a simple filename. Keep volume, symlink and nested-repository checks. First native profile run exposes unread PollRequest fields; auxiliary test-only serializers on poll/enrollment requests allow clean cross-target reuse without warning suppression or publication changes. Final builds emit only the four previously owned node warnings. Exact replay still matches every original byte.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env cargo test --config profile.test.codegen-units=4 --config profile.test.package.reasonbraid-server.codegen-units=2 --config profile.test.package.reasonbraid-core.codegen-units=2 -p reasonbraid-server -j1 with --test node_channel --test node_enrollment --no-run returns native rc=0 and produces both executables with all sixteen 7 files absent. This is compilation, not skipped/passing live tests. Final --lib filters node_channel::schema_history::v7_tests:: and node_channel::published_schemas:: return native rc=0: 2/4 pass, 0 fail, one ignored writer each. Exact ignored historical7/current 8 writers each pass 1/native 0; sixteen 7 exports total 47,203 bytes and equal originals byte-for-byte, while all sixteen current 8 files stay unchanged. Full final logs/receipts/comparison: target/historical-channel7-source-only_2026-11-18/final-cold-0j045t8m/. Canonical cargo fmt --all -- --check rc=0; complete-index artifact checker rc=0 after untracking. No Rust implementation edit follows final validation.
- [x] **FALSIFICATION / CHECK** — focused published::tests:: -- --nocapture --test-threads=1 returns native 0, 3 pass: eight invalid directory/filename inputs visibly panic before filesystem traversal, five malformed schema contracts still fail their expected assertions, valid contract/description controls pass. Historical7 report controls refuse planted calls in both result and failure usage; keep all three strict variants and the three legacy usage dimensions. Actual full initial logs/receipts: target/historical-channel7-source-only_2026-11-18/focused-ouhiosbm/. After safely removing only verified generated files and their empty 7 directory, the exact historical writer recreates the directory and all sixteen exact outputs, native 0 / 1 pass; full log/receipt at target/historical-channel7-source-only_2026-11-18/missing-directory-mrxdrvfc/.
- [x] **RAM / CUSTODY** — native three-sample available minima 10.832 GiB initial / 11.012 GiB final-cold / 11.591 GiB missing-directory, above 8 GiB admission (6 GiB expected plus 2 GiB reserve). Cargo -j1 / package codegen 2 / default 4 / test threads 1; one own material job at a time. Final consumer/source runs 61/49 observations peak 61.02/76.89% used; completed/native 0 with no rising-above-90% intervention. All own jobs consumed, no quiet window held; captures/outputs remain ignored on the repository volume. Normal source-path/volume/Git-boundary checks precede publication writes.
- [x] **LOCKSTEP** — advance this tree/frontier, MEMORY.md and task index to .2.4.3; update protocol/node-channel recipes and source-only/publication decisions. Source/profile/control files are authored inputs; outputs/proofs remain ignored. Historical0.4/7 generation is current-toolchain replay, with remaining history and qualification work explicit. Normal commit/empty brief/clean-tree boundary precedes channel6; no push or history rewrite.
- Commit: REASONBRAID-POLICY-0007 (leaf GENERATED-ARTIFACTS.2.4.2).

## Change record — GENERATED-ARTIFACTS.2.4.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0008 | Regenerate historical channel6 from archived sources
- Behavior: Reuse preserved historical message/field models after comparing their primary 6/7 declarations; retain the two original authored description differences and the existing legacy core report contract. Source-driven compatibility checks replace all sixteen 6 output embeds. The explicit historical writer recreates an absent versioned directory and all 16 exact files. Untrack/ignore outputs after native replay; keep source recipes and original wording provenance.
- Limits: Current-toolchain schema generation and focused data/compatibility controls only, without old-server binary, live PostgreSQL/window or runtime qualification. The old work-item description is historical text, not current dispatch behavior. Legacy compatibility fields are read but deliberately unpublished. Channel5 remains .2.4.4, distribution/response repair .2.5/.2.6, and proof/history/full verification remain required. No production wire, API, version-window or authority change. Four existing node-library warnings remain .6.1.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — source revision 069617244f6b061ac752c586ded77ca3fb71ff61 precedes 6cad3ccf's version6 freeze. Compare twenty message/nested declarations against archived 7: only NodeEnrollRequest's version description changes. Original blobs e1ffc306ffae39b8ab1b6d8cdd9ddcd13e49df3b (server node_channel.rs) and a3ac2181aa26cee6446fbea7fb87f6b44a6cee72 (core work.rs) retain the two exact comment strings used by the recipe. Sixteen original outputs verified against HEAD stay local at target/historical-channel6-source-only_2026-11-18/replay-bho83300/originals/.
- [x] **ROOT CAUSE (WHY + WHERE)** — frozen_version_6 and the legacy work comparisons embed generated JSON. The archived 7 field models are the same primary source vocabulary; only enrollment-version and work duplicate descriptions need their historical 6 text, while WorkReport remains the legacy source type. Compose schemas directly without converting generated JSON into source or changing serializer ordering.
- [x] **FIX / ADDRESSED** — add the historical 6 generator and focused legacy-reader/publication control, switch consumers to fresh schemas and preserve all existing version5/6/7/8 comparisons. First native source check returns 101 at the new test's incorrect expectation that accepted legacy fields are published. Inspect work.rs serde(skip_serializing)/schemars(skip): all four were intentionally accepted/ignored and never published, also recorded by the existing book. Correct the test to assert publication absence while preserving legacy acceptance and version7 rejection. No product workaround or changed output. Initial full log/receipt retained at target/historical-channel6-source-only_2026-11-18/focused-k_8q0d6j/source/.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env cargo test --config profile.test.codegen-units=4 --config profile.test.package.reasonbraid-server.codegen-units=2 --config profile.test.package.reasonbraid-core.codegen-units=2 -p reasonbraid-server -j1 --lib with filters node_channel::schema_history::v6_tests:: and node_channel::published_schemas::, test threads 1: native rc=0: 1/4 tests pass, 0 fail, one ignored writer each. The entire 6 output directory is absent through these cold controls. Exact ignored node_channel::schema_history::v6_tests::write_historical_channel_6_schemas returns native rc=0: 1 pass, creating the directory and all 16 exports; every byte equals the retained originals, 46,544 bytes total. Full logs/receipts/comparison: target/historical-channel6-source-only_2026-11-18/corrected-eruajant/. Canonical cargo fmt --all -- --check rc=0; complete-index artifact checker rc=0 after untracking. No Rust implementation edit follows final native validation.
- [x] **FALSIFICATION / INPUT** — legacy payload with all four unpublished compatibility fields is accepted by WorkReport and refused by WorkReportV7; a planted work_failed discriminator is refused by the legacy report. The source schema retains two variants and excludes all four fields and counted calls. Existing version comparisons still require exact additive 6 changes, unchanged 7 envelopes/work fields after the known description correction, and current 8/7 parity. The initial false test expectation is resolved against producer attributes, not by weakening a receiver or changing a publication.
- [x] **RAM / CUSTODY** — three fresh native available minima 11.411 GiB initial / 10.852 GiB corrected exceed 8 GiB admission (6 GiB expected plus 2 GiB reserve). Cargo -j1 / package codegen 2 / default 4/test threads 1, one own material job at a time. Corrected source 48 observations peak 71.23% used; compatibility/export 4 each peak 54.78/54.82%; completed/native 0 with no rising-above-90% intervention. All own jobs consumed; outputs/proofs stay ignored on this volume, no quiet window held.
- [x] **LOCKSTEP** — advance this tree/frontier, MEMORY.md and task index to .2.4.4; update protocol/node-channel recipes and source-only/publication decisions. Correct old blanket claims that every response carries a version and is strict; the already-owned enrollment/rotation exceptions remain .2.6 and wire shapes stay unchanged. Record the known historical 6 wording as historical, not current behavior. Normal commit/brief-clear/clean-tree boundary precedes channel5; no publication/history rewrite.
- Commit: REASONBRAID-POLICY-0008 (leaf GENERATED-ARTIFACTS.2.4.3).


## Change record — GENERATED-ARTIFACTS.2.4.4

- Change record: 2026-11-19 | REASONBRAID-POLICY-0009 | Regenerate historical channel5 from authored sources
- Behavior: Preserve the original pre-extension enrollment declaration and reuse archived message fields with a recipe removing only channel6's extension/range additions. Historical comparisons generate their inputs from sources. Recreate the entire absent channel5 directory and all fourteen original message exports exactly before removing Git tracking. Channel5 had no published work-payload pair; none is manufactured.
- Limits: Current-toolchain schema/type/export controls only; no old-server binary, live PostgreSQL/window, upgrade or runtime qualification. Current wire types, versions, APIs and authority are unchanged. Cold distribution integration .2.5, response repair .2.6 and proof/history/full verification remain required. Four existing node-library warnings remain .6.1. Local exporters assume a trusted tree without concurrent mutation.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — pre-freeze source revision 8770788a005b58a6b0bcebc635b99bc0e95a0ca5 (before c19d60df), node-channel source blob bfaeef889f0618b38c519d03d07240c1c496ae37, retains the required key_secret enrollment declaration and original descriptions. Read the primary5/6 source diff: other message fields change only by extensions/served range, with the auxiliary ReplayCommand FromRow derive irrelevant to schema shape. Original fourteen exports are verified against HEAD and retained locally at target/historical-channel5-source-only_2026-11-19/replay-qbnglbdo/originals/.
- [x] **ROOT CAUSE (WHY + WHERE)** — frozen_version_5 embeds generated JSON and incorrectly says nothing regenerates previous versions. Preserve authored enrollment source with an explicit auxiliary Serialize derive for test-only reuse; compose remaining schemas from archived source models and remove the later additions/unused definitions directly, retaining Schema serialization order. No generated JSON/code becomes a recipe input.
- [x] **FIX / ADDRESSED** — add the pure v5 profile and separate control/writer, replace all fourteen file embeds and document all historical recipes. Preserve the existing ADR-036 comparison and exact source-derived compatibility boundaries. Ignore/untrack exports only after the missing-directory replay succeeds.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env cargo test --config profile.test.codegen-units=4 --config profile.test.package.reasonbraid-server.codegen-units=2 --config profile.test.package.reasonbraid-core.codegen-units=2 -p reasonbraid-server -j1 --lib with filters node_channel::schema_history::v5_tests:: and node_channel::published_schemas::, test threads1: native rc=0, 1/4 pass, 0 fail, one ignored writer each. The entire5 export directory remains absent throughout both cold checks. Exact ignored node_channel::schema_history::v5_tests::write_historical_channel_5_schemas returns native rc=0, 1 pass, recreating all fourteen exports byte-identical to originals (23,723 bytes). Full logs/receipts/comparison: target/historical-channel5-source-only_2026-11-19/focused-cb_6qd65/. Canonical cargo fmt --all -- --check rc=0 and complete-index artifact check rc=0 after untracking. No Rust implementation edit follows native validation.
- [x] **FALSIFICATION / INPUT** — original enrollment fixture accepts its legacy secret and defaults all four optional facts to null. Missing key_secret fails with the named missing-field error; planted channel_version and extensions each fail with the named unknown-field error. The generated enrollment has exactly nine authored fields, five required names and additionalProperties=false. Existing compatibility controls retain the precise5-to6 changes and unchanged6/7/8 envelope/payload boundaries.
- [x] **RAM / CUSTODY** — three fresh native samples give at least11.504 GiB available, exceeding8 GiB admission (6 GiB expected plus2 GiB reserve). One own material job at a time, Cargo-j1/default codegen4/core+server2/test threads1. Source/compatibility/export60/22/4 observations peak70.53/64.17/49.69% used; all complete/native0, no rising-above90 intervention or quiet window held. Every own job is consumed; outputs/proofs remain ignored on this volume.
- [x] **LOCKSTEP** — close historical migration2.4, advance tree/frontier, MEMORY.md and task index to2.5; update protocol/node-channel and source-only/publication decisions with accurate historical recipes/limits. All historical generated schemas now stay out of Git, while authored contracts remain. Normal commit/brief-clear/clean-tree boundary precedes distribution integration; no push/history rewrite.
- Commit: REASONBRAID-POLICY-0009 (leaf GENERATED-ARTIFACTS.2.4.4).


## Change record — GENERATED-ARTIFACTS.2.5

- Change record: 2026-11-19 | REASONBRAID-POLICY-0010 | Export and distribute schemas without versioning generated files
- Behavior: Add make schemas as the single serial locked recipe for all current/historical contracts and the operation catalogue. The Rust check job runs it after its existing checks and uploads only the two generated schema directories as reasonbraid-schemas, with missing output treated as an error. Keep every exporter independently callable. Document acquisition, exact-revision selection and the separate clean pre-push export requirement.
- Limits: Native local cold-output generation and parsed workflow contract only. No actual Linux generation/upload/download or complete clean workspace checkpoint is claimed; .6 must run both full checkpoint and make schemas on the same clean revision and consume the real remote artifact after coordinated publication. Existing warmed Cargo stores are retained: cold means all schema inputs/destinations absent, not an empty dependency/build cache. The four node warnings remain .6.1; response repair .2.6 and proof/history remediation remain required. No wire/version/API/authority change.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — generated contracts are no longer in fresh checkouts, and the existing CI workflow exports no schema artifact. Read all eight writer paths and their consumers; source-driven core/server historical/current controls no longer require JSON inputs. Preserve all79 local exports under target/schema-distribution_2026-11-19/cold-fnia1_to/originals/ after same-volume/link/ignored/untracked checks, then remove only those verified generated files and their empty directories.
- [x] **ROOT CAUSE (WHY + WHERE)** — previously checked-in outputs supplied external clients and masked the need for an explicit export/distribution path. Individual ignored writers remain useful, but neither Make nor CI invokes the complete set. Use their exact test paths, rather than a broad ignored-test selection, with serial Cargo/test execution and conservative codegen. Keep artifact upload outside Git and after successful generation.
- [x] **FIX / ADDRESSED** — add the Make recipe/help, CI export and required output-only artifact, and current instructions. All existing workflow commands/permissions/credentials/job conditions remain unchanged. README navigation names the export guide without extending its quick-start command inventory or raising its caps. Full checkpoint integration stays unchanged; the separate export is explicitly required by COMMIT.md and .6.
- [x] **NO REGRESSION / FOCUSED CHECK** — native make schemas rc=0, executing eight cargo test --locked -j1 exact ignored writers, each test result: ok, 1 passed / 0 failed / 0 ignored. Both schema directories were absent at launch; all79 files are recreated byte-identical to preserved exports, 217,111 bytes. Full log/native receipt/comparison: target/schema-distribution_2026-11-19/cold-fnia1_to/. No export command changes after validation, only comments/documentation. Generated outputs remain ignored/untracked; complete-index artifact check rc=0 after staging.
- [x] **WORKFLOW / INPUT** — Ruby's installed read-only YAML parser loads the real workflow: export precedes upload, exact output paths/name/action/error policy match the intended contract. Removing only the two intended steps yields the complete parsed HEAD workflow unchanged. The first Python parser attempt was unavailable (no yaml module); it establishes no YAML result and installs nothing. Canonical README-STABILITY rc=0: 60/60 lines, 2346/2400 bytes, 36 routes governed and closure passes. git diff --check rc=0. Actual remote qualification remains pending.
- [x] **RAM / CUSTODY** — three fresh native samples give at least11.181 GiB available, above8 GiB admission (6 GiB expected plus2 GiB reserve). One own material job, Cargo-j1/default codegen4/core+server2/test threads1. Thirteen native observations peak55.88% used; completed/native0 without rising-above90 intervention or quiet window. Every own job is consumed; all captures/exports remain ignored on this repository volume.
- [x] **LOCKSTEP** — advance tree/frontier, MEMORY.md and task index to3; its generated guest-action premise manifest includes crates/reasonbraid-node/src/channel.rs, so migrate that workflow before2.6 edits the reader. Update canonical commit/CI instructions, source-only decision/ADR follow-through, protocol and building chapters, plus README navigation. Broad/remote verification remains .6, with source-only proof/history repairs before any publication. Normal commit/empty-brief/clean-tree boundary precedes proof/source-snapshot migration; no push/history rewrite.
- Commit: REASONBRAID-POLICY-0010 (leaf GENERATED-ARTIFACTS.2.5).


## Change record — GENERATED-ARTIFACTS.3.1.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0011 | Derive guest-action source reviews without committed hash inventories
- Behavior: Replace the generated guest-action premise input with authored review-unit/leaf/reason metadata. A committed marker resolves its introducing Git revision; comparisons derive source inputs, fingerprints and profile/scope/root/qualification literals from that authored revision without executing old code. A new marker requires its new staged owning change record and binds exactly the index, compared with actual working files. Missing/shallow provenance, marker reuse, changed review meaning and unreviewed source drift refuse. Export diagnostic JSON only to ignored target/source-reviews/.
- Limits: Static review/data controls only. No new runtime qualification, protected selection, physical custody, admission or authority. The two mailbox JSON maps also supply Rust compiled source-custody contracts; their distinct static/build migration remains3.1.2/3.1.3, retaining all fixed/file/hash/namespace guards. Other captures/proofs remain3.2, response repair2.6 and history/full/remote work remain required. Full local history is a prerequisite; unavailable sources fail rather than substituting current bytes.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — at142c58c1 the guest gate consumes a tracked generated map of518 source hashes; both mailbox static gates consume their separate generated maps (107/50 files), and node sources/files.rs embeds the latter two as runtime contracts. Native pre-change gates return0. Originals verified against HEAD remain under target/source-review-migration_2026-11-19/baseline-1h0ntm4n/. Decompose the three-record repair before code changes; do not delete compiled runtime contracts without their producer/consumer migration.
- [x] **ROOT CAUSE (WHY + WHERE)** — generated hash inventories were treated as review inputs. Preserve the explicit review decision as authored metadata and recover canonical source bytes from Git instead. Freeze metadata declarations from archived literal AST data and compare both review instruments themselves: using current declarations for both sides would let profile/scope/root/owner edits silently inherit an old review. Keep the helper in .githooks, outside the workers' scripts search namespace, so this bounded guest repair does not require renewing mailbox outputs.
- [x] **FIX / ADDRESSED** — add the authored review policy and Git-source helper, migrate the guest gate, retain existing import/source/profile checks and expose a diagnostic-only export. Disable Git replacement objects for source lookup, refuse shallow/missing inputs, require exactly one immutable marker introduction and exact owning-section linkage for new staged records. Source blobs must be bounded regular files; submodule objects are never traversed. The policy itself must match the index. Ignore/untrack the old guest JSON after exact replay, retaining the original locally; normal commit integrity runs with that file absent.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_source_reviews.py and --run test_guest_action_premises.py return native rc=0: unittest13/9 tests, OK, total22. Full final logs/native results: target/source-review-migration_2026-11-19/test_source_reviews.py.release.log, test_guest_action_premises.py.release.log and release-controls.json. Original7 guest controls remain; the new eighth control proves archived literal metadata is read without executing appended code and catches planted version/scope/profile/variant/root/owner changes. The ninth control also rejects edits to either review instrument, binding the selector code itself to the archived source so it cannot redefine both comparison sides. The later fixture-only call formatting repair reruns all13 Git controls, native0, and STORAGE-LOCALITY passes with no exception; source-controls-locality-form.log, storage-locality.log and locality-form-results.json retain the actual results. Gate implementations are unchanged after final22 validation.
- [x] **FALSIFICATION / PROVENANCE** — real project-owned Git fixtures cover new indexed and committed reviews, staged/unstaged source drift, added/transitive/removed sources, missing staged or wrong-leaf review records, reused staged/committed markers, edited committed meaning, unstaged policy, shallow history, a missing historical blob, source symlinks and exact directory inventories. Initial12-case run returns native1 because a new test wrongly expects OSError for a removed transitive module. The walker reports source-set/hash drift instead; commit that module's own review, remove it and assert the actual refusal. Corrected12 all pass. A subsequent concrete color.ui=always control returns native1 because ANSI output breaks staged-record matching; force color off/no pager and disable external/textconv diff for this machine parser. Final13 all pass; original full red log is color-control-red.log in the same evidence root. Initial full log retained at target/source-review-migration_2026-11-19/source-review-controls.log.
- [x] **REGENERATION / CUSTODY** — final --export returns native0 and reproduces the entire original518-source inventory byte-for-byte, including all metadata; final mailbox checker returns native0 with preparation107/consumer50 unchanged. Full logs/statuses: target/source-review-migration_2026-11-19/release-export.log, release-export-native.json and final-mailbox.log/final-export-results.json. Original guest JSON is physically absent for the normal staged/native gate. The first normal commit is refused by the locality scanner's per-line false positive on an explicit multiline dir=; retain the full commit.log, use the equivalent supported call shape and own the general scanner repair under6.2. No material/Rust/VM/provider jobs, quiet window or off-volume stores; all own subprocesses are consumed, and generated reports/fixtures stay ignored on this volume.
- [x] **LOCKSTEP** — advance this tree/frontier, MEMORY.md and task index to3.1.2; update the adapter chapter and original source-premise decision, register the new authored-baseline decision, and correct the index's stale initial-core-only migration summary against the completed current/historical export leaves. Metadata is authored review input; hashes/namespaces remain derived. Mandatory complete-index/source/commit gates run on the exact staged unit; normal brief-clear/clean-tree boundary precedes mailbox migration. No publication/history rewrite.
- Commit: REASONBRAID-POLICY-0011 (leaf GENERATED-ARTIFACTS.3.1.1).


## Change record — GENERATED-ARTIFACTS.3.1.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0012 | Derive both mailbox static reviews from authored sources
- Behavior: Give preparation and source-main static alarms separate authored review markers, sharing this scoped review unit. Recover their entrypoint/scope/bounds/cache-exclusion/instrument declarations from the reviewed source as literal data. Derive both source closures and the complete scripts search namespace through the existing bounded import walker and Git source view. Neither static gate reads generated JSON; --export writes diagnostic inventories under ignored target/source-reviews/.
- Limits: Static data/review checks only, with no Rust/runtime, source custody, paid operation, selection or authority change. The original two JSON maps remain unchanged because Rust still embeds them; source-only build migration and their untracking are next under3.1.3. This is an explicit unfinished producer/consumer repair, not an exemption or source-publication permission. Guest review11 remains unchanged. Proof captures3.2, response repair2.6, history/full/remote verification and owned warning/locality debts remain required.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — check_mailbox_worker_sources.py reads two generated JSON records even though its finite source/namespace recipe already exists. Neither static checker belongs to either runtime import closure, so changing these checkers preserves all original runtime source bytes. The pre-change maps have107/50 sources and317 namespace entries; both original files remain byte-verified under target/source-review-migration_2026-11-19/baseline-1h0ntm4n/ and at their existing compiled-input paths.
- [x] **ROOT CAUSE (WHY + WHERE)** — generated snapshots combine derived fingerprints with static review configuration. Preserve configuration in authored source/marker metadata and derive fingerprints from the introducing Git revision. Keep separate fixed entrypoints/scopes and complete namespace comparison. Compare all three review instrument bodies too, so edited selectors cannot redefine both sides. Express the existing1MiB/256KiB bounds as literal integers and cache exclusions as a tuple for safe archived literal recovery, without raising limits or executing old code.
- [x] **FIX / ADDRESSED** — migrate both static gate paths to the shared immutable-review resolver, retain the existing flat-import, same-volume/source and closed-record controls, and add a diagnostic-only exporter. The authored policy now selects guest11 plus preparation/source-main12; the unchanged guest review metadata and instrument bodies remain intact. Keep both runtime JSON inputs unchanged until3.1.3 can replace their compile-time consumers safely.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_mailbox_worker_sources.py returns native rc=0: unittest9 tests, OK, including all7 original controls. New controls recover literal contracts without executing appended code, retain exact bounds, distinguish frozen/current scope and limit values, preserve distinct preparation/consumer closures with the entire namespace (including a non-imported extension candidate), and refuse a caller-selected profile. Full log/native result: target/mailbox-source-review_2026-11-19/focused-mndwkdik/controls.log and native.json. No implementation edits follow this validation.
- [x] **REGENERATION / DATA** — canonical check_mailbox_worker_sources.py --export returns native0. Both complete reports equal their original JSON bytes: preparation107 sources/995,899 source bytes/30,401 encoded bytes; consumer50/370,527/21,463;317 namespace entries in each. The tracked compiled inputs stay exactly unchanged. Full export log/native result/comparison: target/mailbox-source-review_2026-11-19/focused-mndwkdik/export.log, export-native.json and comparison.json. Outputs stay ignored; no new snapshots are staged. With both mailbox JSON inputs temporarily absent, the actual staged guest and mailbox gates each return native0; cold-results.json and both checker cold logs in the same evidence directory retain the result. Restore and verify both exact original compiled inputs in finally before proceeding. Complete-index artifact check returns0; no unstaged authored changes remain.
- [x] **LOCKSTEP / CUSTODY** — advance tree/frontier, MEMORY.md and task index to3.1.3; update both mailbox chapter sections and the authored-baseline decision. Correct the chapter's stale994,591 preparation-byte count against the exact current995,899-byte inventory, retaining its historical native scope/limits. No material/Rust/VM/provider jobs or quiet window; all own subprocesses are consumed and local evidence stays on this volume. Normal commit/empty brief/clean-tree boundary precedes the build-consumer repair. No push/history rewrite.
- Commit: REASONBRAID-POLICY-0012 (leaf GENERATED-ARTIFACTS.3.1.2).


## Change record — GENERATED-ARTIFACTS.3.1.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0013 | Generate reviewed mailbox custody contracts during the node build
- Behavior: Replace the two compile-time snapshot paths with build outputs derived from authored reviewed sources; preserve fixed runtime constructors and physical custody predicates.
- Limits: Cold output generation and focused native custody controls only; existing dependency/compiler caches remain. No runtime admission, VM/provider, full checkpoint or remote qualification. Parsed Ruby YAML confirms all four Rust checkouts request full history; actual remote execution remains .6. History remediation and remaining output classification are still required; node warning repair remains .6.1.
- Documentation: current
- Review scope: node build.rs and the two include destinations; Python generator and its fixed selector instruments. Both existing mailbox inventories must reproduce exactly. Renew the guest static review because its owned node build/input sources change, with no runtime grant. Retain original snapshots locally; remove tracking only after cold compilation and actual focused custody/falsifier tests pass.
- [x] **REPRODUCE / ISSUE** — sources/files.rs embeds both tracked generated .doctrine JSON maps; build.rs previously declares migrations only, so deleting outputs would fail cold compilation. Verify each original byte against HEAD before moving it into ignored target/mailbox-source-review_2026-11-19/focused-rp0txmjj/originals/ and leaving both old paths absent for compilation.
- [x] **ROOT CAUSE (WHY + WHERE)** — generated source fingerprints were treated as authored compile inputs. Use the existing immutable Git review and bounded import walker, compare actual files and all selector instruments, then encode the reviewed contract. Merely snapshotting the current checkout would bless unreviewed changes. The new generator and build.rs join the reviewed instruments, and a task-owned static review covers the changed node build/include paths without conferring runtime authority.
- [x] **FIX / ADDRESSED** — build.rs enters the canonical Python environment and generates both fixed OUT_DIR contracts. Keep every existing Rust parser/constructor/file/hash/namespace/cut predicate unchanged. Outputs stay beneath ignored target, reject links/volume or nested-repository escapes, and replace entries without following existing file links. Cargo observes sources, namespace, policy, instruments and actual Git/worktree/common metadata. Require full Git history in every Rust workflow checkout because ordinary shallow jobs cannot resolve authored reviews. Ignore/untrack the two old snapshot paths.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_generate_mailbox_sources.py: native0, unittest5 OK; --run test_mailbox_worker_sources.py: native0, unittest9 OK. Canonical cargo test --locked with profile.test.codegen-units=4, node/core codegen2, package reasonbraid-node -j1 --lib node::mailbox::host::startup::sources::files::tests:: -- --test-threads=1 --nocapture: native0, 5 passed, 0 failed/ignored, 336 filtered. Both old JSON paths remain absent throughout; actual preparation/source-main read-only/CLOEXEC custody, expired cuts, record substitution and replacement/link/mode/namespace/descriptor falsifiers pass. Native log/command/status: target/mailbox-source-review_2026-11-19/focused-rp0txmjj/rust-custody.log and rust-native.json.
- [x] **FALSIFICATION / REGENERATION** — real Git fixtures demonstrate new indexed and committed review builds, distinct cold outputs, staged/unstaged source drift, untracked/tracked namespace drift, selector/generator edits and a new explicit owning review. Drift leaves prior outputs unchanged and no cold output is created when review resolution refuses; unstaged policy refuses. Output traversal/link/nested-Git cases refuse. Actual canonical generator returns native0 and reproduces both complete original inventories byte-for-byte; generate.log and generate-native.json retain the direct result. Existing provenance controls own the underlying shallow/missing-blob logic.
- [x] **RAM / CUSTODY** — native direct sysctl reports24GiB; three fresh vm_stat samples admit at least9,889,693,696 bytes available, above8GiB expected6+reserve2. One own material job, Cargo-j1/codegen4/node+core2/test threads1. Five trend samples peak64.093% used; native0, no intervention or quiet window. A subprocess sysctl attempt was refused by this environment and proves no RAM value; reuse the actual direct result with fresh vm_stat samples. All own jobs are consumed; generated maps/logs/fixtures remain ignored on this volume.
- [x] **LOCKSTEP** — close3.1, advance tree/index and MEMORY.md to3.2; update messages/building chapters and the authored-baseline decision. Static alarms, cold build and focused actual custody pass without generated JSON inputs. Full/remote qualification remains6 after response/proof/history repair. Review complete staged diff and index-artifact gate, then normal commit/empty brief/clean-tree boundary before the next slice. No push/history rewrite.
- Commit: REASONBRAID-POLICY-0013 (leaf GENERATED-ARTIFACTS.3.1.3).


## Change record — GENERATED-ARTIFACTS.3.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0014 | Regenerate the frozen profiles proof input bank from authored sources
- Behavior: Recover historical authored build inputs through their stable work unit, regenerate the47 schema inputs with reviewed source profiles, and emit the original consumed bank into ignored target storage. Preserve the executed worker proof driver unchanged.
- Limits: Exact inventory reconstruction and focused source/refusal controls only; no new historical native PostgreSQL execution, runtime admission, complete checkpoint or remote qualification. Frozen driver unchanged; prior runtime results stay historical. Remaining census/patch/expectation/baseline repairs are .3.2.2–.3.2.5; warning repair .6.1 and history/full verification remain required.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — complete GitSources comparison finds all506 bank records equal the authored implementation05caca30. Its set equals all crates/migrations entries plus ten explicit build/runner inputs;459 are authored and47 are generated schema outputs. Current source-derived core/command/read/frozen0.4/5/6 exports match all47 fingerprints. A Git-only hash copier would depend on old generated blobs and fail after filtering, so regenerate these schema domains instead. Preserve/verify original bank against HEAD and all47 existing exports locally before removing only their generated copies.
- [x] **ROOT CAUSE (WHY + WHERE)** — the frozen worker proof driver consumes fixed_v2_inputs.json under target; its published recipe copies a tracked generated fingerprint bank. Resolve the historical implementation by unique authored work unit, derive459 inputs from its source tree and combine47 freshly exported contracts mapped to their original paths. No historical /schema/ blob is read; the fixture deliberately makes that read impossible. Preserve the authored8557-byte executed driver unchanged.
- [x] **FIX / ADDRESSED** — add the source recipe with immutable introducing-revision build-source comparison, exact schema-domain extents, bounded regular JSON outputs, stable historical work-unit lookup and fresh same-volume target destination. New staged recipe requires its owning record. Missing/extra schemas, moved/added indexed or working sources, ambiguous provenance, existing output, path traversal, linked parents and nested repositories refuse. main runs make schemas itself, then rechecks build sources before writing. Ignore/untrack the old bank and document the separate historical-checkout/schema mapping.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_profiles_worker_inputs.py returns native0, unittest5 OK. Actual canonical pg_preparation_profiles_inputs.py target/profiles-input-migration-vmhusmm6/fixed_v2_inputs.json returns native0 with old bank physically absent and all47 relevant schema outputs absent at launch. Its make schemas runs all8 exact locked serial writer tests, each1 passed/0 failed/0 ignored. The reconstructed506-input bank is byte-identical:85531 bytes, SHA256 d2303a9f9776bd0b339e23d9517bc856099482b76e03a9e74083daf83ae8e635. Full log/status: target/profiles-input-migration-vmhusmm6/regenerate.log and native.json; originals remain local. Four existing node-library warnings remain .6.1. Final indexed-only refusal tightening reruns all5 controls (native0, unittest OK); a canonical direct check_recipe_sources plus complete bank reconstruction passes and remains byte-identical. Schema writers and bank encoding are unchanged by that guard refinement.
- [x] **FALSIFICATION / CUSTODY** — controls prove generated historical blobs are excluded, profile6 maps to then-current names, exact output ordering/fingerprints survive, missing/extra/invalid/linked exports refuse, unique source revision is required, and real Git staged/committed recipe baselines refuse staged/unstaged changes and additions. Native admission samples give at least11,302,158,336 available bytes on the previously measured24GiB host, exceeding8GiB expected6+reserve2. One own serial material job; five trend samples peak61.905% used, native0/no intervention/no quiet window. Generated bank/schemas/fixtures/logs stay ignored on this volume. All own jobs consumed.
- [x] **LOCKSTEP** — decompose remaining classification by producer family, advance this tree/index and MEMORY.md to3.2.2, update the frozen producer README, canonical preparation qualification record and building chapter. Preserve original native claims as historical and distinguish new inventory reconstruction from unexecuted historical PG replay. Review complete staged diff, run index artifact check and normal hooks; clear brief and verify clean before continuing. No push/history rewrite.
- Commit: REASONBRAID-POLICY-0014 (leaf GENERATED-ARTIFACTS.3.2.1).


## Change record — GENERATED-ARTIFACTS.3.2.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0015 | Reconstruct administrative census populations from authored source
- Behavior: Replace the generated administrative writer report with a source recipe resolving R0738 by work unit. Derive the closed operation vocabulary, public source/writer pairs, route keys and route/writer pairs through the existing API-local parser. Keep authored guard, qualification, ownership, settlement and exclusion judgements in their canonical decision record, with explicit separation from mechanical output.
- Limits: Bounded lexical potential reach; external services use terminal-name matching without Rust callable binding. Separate populations establish no operation-to-writer dataflow, guard/liveness result or new native/runtime qualification. The old mixed editorial JSON encoding is retired rather than promised as exact re-export. Other report, patch and expectation migrations remain owned; no published history rewrite or full checkpoint.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — rg of the exact report name finds only canonical documentation references, with no named runtime/code reader. The report mixes generated17-kind/15-writer/16-route sets and140 registered-route count with authored review judgements already preserved in the canonical decision. Read every report row and compare its guard/qualification/owner fields with the family, settlement, exclusion and classifier sections; clarify node Shared modes explicitly without changing a historical judgement.
- [x] **ROOT CAUSE (WHY + WHERE)** — documentation retrieval depended on a stored mixed source-census output rather than a recipe. Recover operation KINDS from its exact balanced impl, selecting no neighboring outcome vocabulary. Select unambiguous public transaction writers in own AdministrativeOperation source modules; reuse the existing parser's registered routes and API-local call graph. Keep the manual review in its canonical source instead of renaming report rows as another generated view.
- [x] **FIX / ADDRESSED** — add the source recipe and focused controls, preserve all canonical review conclusions, update live book/decision/producer instructions and ignore/untrack the report. Output is an exclusive fresh repository-derived same-volume target file through the existing guarded destination helper. Ambiguous/missing implementation, duplicate writers/routes, absent declared API children, malformed/duplicate/nonliteral vocabulary and selected writers without caller witnesses refuse. The historical source is resolved from unique REASONBRAID-REPAIR-0738, not a generated report blob or a fixed commit hash.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_admin_writer_populations.py: native0, unittest4 OK, including exact fixture sets/delegation and comment/literal/noncall refusals, duplicate writer/missing child and malformed vocabulary controls. Actual canonical admin_writer_populations.py returns native0 with old report physically absent. Its17 ordered kinds,15 exact writer/source pairs,16 route keys and every route/writer pair equal the preserved original projections, and its registered-route count is140. Full command/status/comparison: target/admin-populations-migration-u8avjdqb/native.json and regenerate.log; original bytes are verified against HEAD and preserved locally before deletion. The final recipe is unchanged after validation.
- [x] **LOCKSTEP / CUSTODY** — advance tree/index and MEMORY.md to3.2.2.2; update the authority chapter, canonical administrative review and producer README. All authored review semantics survive without pretending a lexical recipe supplies them. No memory-intensive, native product/PG/VM/provider job or quiet window; all own subprocesses consumed and generated reports/fixtures remain ignored on this volume. Full checkpoint/remote/history work remains .6/.4. Normal staged-diff/artifact/hook/brief-clear boundary precedes the next report migration.
- Commit: REASONBRAID-POLICY-0015 (leaf GENERATED-ARTIFACTS.3.2.2.1).


## Change record — GENERATED-ARTIFACTS.3.2.2.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0016 | Re-execute authored admission predicates without a stored census report
- Behavior: Resolve original R0739 and corrected R0740 by work unit, copy their exact own predicate/lexer sources into a fresh ignored local workspace and invoke both --json interfaces against the same authored API revision. Regenerate both complete row populations, every before/after difference, population totals and two explicit eleven-source fingerprint sets. Preserve canonical root-cause/qualification review and retire the generated report.
- Limits: Source-predicate reconstruction only; no original red-patch, product, PostgreSQL, callable-binding or runtime qualification. The old editorial/auxiliary witness JSON encoding is retired, not promised as exact re-export; named witnesses, original native results and limits remain in canonical documentation and authored source history. Historical patch migration .3.2.3 remains required, along with other outputs/history/full verification. No publication or history rewrite.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — rg of the exact report name finds canonical decision and producer README references, with no named runtime/code reader. The generated report stores140 rows for each predicate,24 differences and explicit source fingerprints. Git source reads confirm the exact original14171B and corrected19425B predicate versions are available at R0739/R0740; all11 original and all11 corrected source fingerprints equal those archived projections before any edits. No historical report blob is a recipe input.
- [x] **ROOT CAUSE (WHY + WHERE)** — the report's values depend on running two different authored predicates on one source revision, not repeatedly running today's parser. Reuse their published --json interfaces from protected project-local copies, including the corrected predicate's exact lexer dependency. Keep source/work-unit resolution, complete row comparison and explicit input selection in the authored recipe. Preserve reporting priority/lexical and source-bank scope limits rather than inferring runtime authority.
- [x] **FIX / ADDRESSED** — add the recipe with unique work-unit lookup, bounded complete closed/typed rows, duplicate/changed route refusal, unchanged same-source handler/verb checks, fresh target output, local temporary tool copies, consumed native statuses and forwarded full child stderr. Git replacement objects are disabled for the historical CLI reads too. Preserve all review metadata in canonical records, replace live retrieval commands and ignore/untrack the report. Derived first-lost-edge/editorial encoding is not relabeled as source data.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_admission_predicate_comparison.py: native0, unittest4 OK. Controls cover complete rows, separate gate/closure changes, order independence, duplicate/missing routes, changed same-source handler/verb facts, exact bool/int/closed fields and missing/ambiguous revision refusal. Actual canonical admission_predicate_comparison.py returns native0 with old report physically absent, consuming both exact historical CLI exits0. Every original/corrected row and every before/after pair equals the preserved original projection; both eleven-input maps and the full population dictionary equal exactly:140 routes/73 declared non-GET/24 changes/4 label changes, with all six label populations intact. Full command/status/comparison: target/admission-comparison-migration-yexcqt42/native.json and regenerate.log. Original bytes are verified against HEAD and retained locally. No implementation edit follows this validation.
- [x] **LOCKSTEP / CUSTODY** — close3.2.2, advance tree/index and MEMORY.md to3.2.3; update the authority chapter, original route-gate decision and producer README. The actual source reconstruction is distinguished from unexecuted historical red/native replay; authored witnesses/limits remain. No memory-intensive job, quiet window or native product/PG/VM/provider work. Both own historical CLI children are consumed; temporary copies retire after completion, and reports/logs remain ignored on this volume. Full checkpoint remains .6 after implementation/history preparation. Normal staged-diff/artifact/hooks/brief-clear boundary precedes patch migration.
- Commit: REASONBRAID-POLICY-0016 (leaf GENERATED-ARTIFACTS.3.2.2.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0017 | Regenerate and replay the original admission baseline from authored test source
- Behavior: Recover the original R0739 test file and twelve selected authored helper/test methods preserved unchanged at R0740. Compose the original source image and derive raw/published diffs through standalone native Git, with no patch blob or Git index. Verify six check/apply/reverse/reapply operations and exact before/after bytes. Optional --replay consumes original21/OK and expanded32/20-failures/one-error Python outcomes in an ignored source image.
- Limits: Source reconstruction, standalone mechanics and the selected native Python controls only. No product/PostgreSQL, worker/provider or runtime admission qualification. Only the admission patch is migrated; the other22 patches remain owned by3.2.3.2–3.2.3.6. Historical production/PG results are not repeated or promoted. No publication or history rewrite.
- Documentation: current
- [x] **REPRODUCE / ISSUE** — the tracked5045-byte diff is generated recovery/test output. A source-only prototype selects unchanged authored class members from R0740 and reconstructs the complete published diff byte-for-byte, including native headers and the two documented blank-context space normalizations. The full raw5047-byte identity also reproduces. The stored patch serves only as an independent verification oracle before its bytes are verified against HEAD, preserved under target/admission-baseline-migration-omgiz4mg/original.patch and removed from the old path. No named Python consumer references the archive; live retrieval is in canonical docs.
- [x] **ROOT CAUSE (WHY + WHERE)** — old replay instructions fetch a generated patch from Git although its actual authored methods remain in source history. Preserve the experiment as a fixed source-member selection, not copied patch encoding. Recover source through stable R0739/R0740 work units, render a native --no-index diff from private source images and keep all outputs in ignored target storage. Disable parent Git discovery/global configuration for standalone mechanics; no temporary Git repository/index or generated VC data is created.
- [x] **FIX / ADDRESSED** — add the source recipe, shared bounded source/diff/mechanics helpers and focused controls; ignore/untrack the archive and update book/decision/producer instructions. Preserve raw/published fingerprints, commands, exact-source checks and full native stdout/stderr with scoped qualification in an exclusive JSON receipt. New unexpected native refusals keep raw child status before validation and qualified=false. Required flat Python imports plus the explicitly reviewed literal file-loader root are copied from authored sources; no dynamic-loader completeness claim is made.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_admission_baseline_recipe.py: native0, unittest5 OK. Controls cover exact authored selection/missing/duplicate/decorated refusal, native diff and six standalone mechanics, no Git markers, unsafe path/no-change refusal, transitive imports/explicit file roots/package refusal, typed native verdicts/named red class and failed-child receipt durability. Actual canonical admission_baseline_recipe.py target/admission-baseline-release-swaqt66u/baseline.patch --replay returns native0 with archive physically absent. Published5045B SHA256951bccc824831b3d407accaa4d428886b13022628e6d0f242021b799cd8d9f95 equals the complete original; raw5047B SHA256427402f03b6bc5ff872dcf912874c3766c91c8d8e5c914d527b505114d8f044f equals the documented original raw diff. All six Git operations return0 with exact original/expanded bytes. Full commands/native outcome: target/admission-baseline-release-swaqt66u/native.json and baseline.json; full logs/source images are linked there.
- [x] **NATIVE REPLAY / FALSIFICATION** — original source consumes native0,21 tests/OK/zero failures/errors. Expanded source consumes native1,32 tests/exact20 named assertion failures and one original literal-module error; every failure/error belongs to AdmissionMentionTests and the error names the intended module-registration control. These are actual parsed native results, not counts inferred from a parent status. The first new replay returns parent1 and correctly refuses after one failed import: frozen shared-registry's _binding_module loads census_get_route_binding.py outside ordinary AST imports. Full original failure: target/admission-baseline-migration-omgiz4mg/source-images-tef8_z4j/baseline.stderr.log. Add that reviewed literal root (its normal import reaches census_route_documentation), and preserve raw child receipts before verification; the new adversarial control rejects synthetic native7/count1 and retains its status. Final source replay and five controls pass without further implementation edits.
- [x] **LOCKSTEP / CUSTODY** — split all23 patches by actual producer family, advance tree/index and MEMORY.md to3.2.6, update the authority chapter, route-gate decision and producer README with exact generation/replay scope. Own the measured recipe-only code/control classification gap under3.2.6/P1 next; current source slices retain explicit ownership and fresh checks, with no retroactive enforcement claim. Production sources are untouched by standalone source-image mechanics. No memory-intensive/native product/PG/VM/provider job or quiet window; all own children are consumed and generated sources/patches/receipts/logs remain ignored on this volume. Remaining source-only/history/full work remains required. Normal staged review/artifact/hook/brief-clear boundary precedes the next patch family.
- Commit: REASONBRAID-POLICY-0017 (leaf GENERATED-ARTIFACTS.3.2.3.1).


## Change record — GENERATED-ARTIFACTS.3.2.6

- Change record: 2026-11-19 | REASONBRAID-POLICY-0018 | Apply ownership and affected controls to Python source recipes
- Behavior: The indexed code-path policy recognizes Python sources anywhere in this repository. SCRIPT-CONTROLS includes staged Python paths and discovers tracked Python import subjects outside its existing script/hook roots. Complete-basename matching, staged test self-selection and the existing shell/native scope remain.
- Limits: Selection follows subjects named/imported by controls, not a transitive dependency graph. No retroactive enforcement, historical audit or runtime qualification claim. Instrument controls required by the normal hook remain enabled; full checkpoint stays deferred to .6.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — canonical project_env check_script_controls.py --run test_script_control_selection.py returns native1, five tests/eight failures, retained at target/script-controls-failures/failure-q7qrvqb7. The actual admission recipe-only path selects no control; tracked recipe import names are absent; the actual indexed TASK-ACCEPTANCE regex returns native grep1 for Python outside standard roots. Selector path filtering and root-limited discovery cause the gap; code_paths omits the Python suffix. Existing slices had explicit ownership and fresh checks.
- [x] **FIX / ADDRESSED** — add the Python suffix to the shared indexed ownership/acceptance seam; broaden staged Python selection and Git-derived Python name discovery. Git ls-files pathspec does not descend into submodules. Preserve complete names and existing helper roots; add actual recipe/index-policy regression controls and a selector self-test case. No maintained test-to-source map or cache eligibility expansion.
- [x] **NO REGRESSION / FOCUSED CHECK** — after staging the changed code-path seam, canonical project_env check_script_controls.py --run test_script_control_selection.py returns native0, unittest5 OK; the selector --self-test returns native0. Controls cover the actual recipe/module and tracked import discovery, dotted names/suffix refusals, unrelated documentation, unchanged shell/native scope, staged test self-selection, the actual indexed code policy and propagation of selected-control success/failure. The earlier red gate's full original diagnostic/native status remains ignored locally. Normal commit hooks additionally check the affected existing banks and instrument self-tests.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.2; COMMIT, doctrine reference/seam documentation and building chapter describe the current selection boundary and its limits. No memory-intensive job, quiet window, native product, PostgreSQL, VM or provider work. All focused children are consumed; outputs remain ignored on this volume. Complete staged diff/artifact/hook/brief-clear boundary precedes the next family.
- Commit: REASONBRAID-POLICY-0018 (leaf GENERATED-ARTIFACTS.3.2.6).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0019 | Regenerate the accepted-thread-spelling baseline from authored source
- Behavior: Resolve authored R0730 by work unit, reverse exactly five canonical-spelling uses, derive the original unified diff and check six standalone apply/reverse/reapply operations with complete source identities. Untrack/ignore the generated identity patch; preserve the source transformation, controls and historical runtime record.
- Limits: Source reconstruction and standalone mechanics only. No new Rust compilation, PostgreSQL replay or runtime qualification. Historical build/schema provisioning and a separately owned native replay are needed for a fresh product result. No publication/history rewrite; the other21 patches retain their owned migrations.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — canonical project_env source prototype reads the authored R0730 core and reconstructs all1997 published bytes exactly using only five guarded spelling-site reversals and a standard unified diff. The stored generated patch is a redundant recovery artifact. No Python consumer references it; live retrieval instructions name the archive. Both full checked/negative source hashes equal the historical independent pins before any tracking removal.
- [x] **FIX / ADDRESSED** — split all nine recruitment producers before implementation; add recruitment_identity_recipe.py and three meaningful controls, keep generated destinations ignored and update the canonical implementation decision, producer README and recruitment chapter. The recipe refuses ambiguous/missing source sites and reused/unsafe or colliding patch/receipt destinations. Standalone mechanics create no Git repository/index and never mutate production sources.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_identity_recipe.py consumes native0, unittest3 OK. Controls cover unchanged source outside the selected spelling sites, missing/duplicate-site refusal, actual native mechanics/source identity, exclusive/distinct receipt/diff outputs, path refusal and no Git markers. Actual canonical recipe with archive physically absent consumes native0: generated1997B exactly equals the HEAD-verified preserved original (SHA256 f5981f7c7819ce6bd08b277967bf822aa45e46eeac050983125ee697973d77e8). Checked13620B SHA256 bd81d00f569a1239e47f6cebd9a51ea598bd2282cdcd2ddd90741612e6092a7a and negative13582B SHA256 a521c70bbc2e5a3b1b47995e8cd6974b03e34d4b6da89533aad9206ee1f77944 reproduce exactly; all six native Git exits0. Full command/native result and local recipe receipt: target/recruitment-identity-migration-u3h_q5fa/verified-native.json and verified.json. The final controls and fresh export repeat after adding the colliding-destination refusal; no implementation edit follows them.
- [x] **LOCKSTEP / CUSTODY** — advance tree/index and MEMORY to3.2.3.2.2, keep remaining producer/input/history/full-verification owners intact and update affected book/retrieval prose. Historical179/86 PG results remain historical, not inferred from source equality. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Original bytes, source images, generated patch and logs remain ignored on this volume. Normal staged review/artifact/hooks/brief-clear boundary precedes close-guard migration.
- Commit: REASONBRAID-POLICY-0019 (leaf GENERATED-ARTIFACTS.3.2.3.2.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0020 | Reconstruct the original close-guard experiment from authored fixture source
- Behavior: Recover the shared close case/observer from R0724 authored fixture code; restore the original two observer predicates, parameter types, timeout outcome and comments through exact guarded transformations. Register the canonical transaction fixture in the original DOC-0279 profiles source and derive the complete original diff. Untrack/ignore the generated close patch.
- Limits: Source reconstruction and standalone Git mechanics only. No new Rust compilation, PostgreSQL or runtime qualification; historical native results remain historical. Remaining20 patches, expectation/baseline classification, source strictness/history repair and full checkpoint retain their owners. No publication or history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — read original R0723 patch, exact DOC-0279 source and R0724 authored fixture. A source comparison identifies the later generic observer/exclusion and response wait-graph changes; copying the repaired fixture would change the experiment. Recover shared authored bodies with unique source boundaries and explicit old-predicate transformations. The first source prototype generates the correct raw9926B diff; applying the admission recipe's blank-context normalization incorrectly removes two spaces. Independent native cmp of raw output and the original returns0, so preserve this producer's original unnormalized format. Prototype receipt/log: target/close-guard-prototype-d7f8am39/.
- [x] **FIX / ADDRESSED** — add recruitment_close_guard_recipe.py and four controls; retain no patch/blob input or renamed generated source. The recovered experiment comes from authored source plus a bounded transformation recipe, not an encoded diff. Keep raw/generated source images and exclusive receipts under ignored target storage. Repair the live producer README/table, original close decision and recruitment chapter with a working source-only command and honest native replay boundary.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_close_guard_recipe.py consumes native0, unittest4 OK. Controls cover the actual authored source, both original observer predicates/two desired controls/job-consumption ordering, missing/duplicate/moved transformation/boundary refusals, unique profiles registration and unchanged source, existing/colliding output refusal before history access. Actual canonical CLI with archive physically absent consumes native0:9926B SHA25679786a4b98d07ea420073504071af1e9f8140e534bd71f16b8b4c8055268fc1f equals the complete HEAD-verified preserved original. Original profiles762450B SHA25628fd215bcb6bda93df9e47a334d18e1a39e4c8fdbdd1a05a924c08748e5a167b and expanded771641B SHA25646a035b7409813bad8163e1983d5a71b3bf0de516418bce4bb989dfd10fa30b2 are exact after each standalone state. Recovered authored experiment8944B SHA256556f57ad563099535e31ac78b9ac8541d86c51d156c1af4787584365e928469a. All six native Git exits0. Full actual command/status/receipt: target/close-guard-migration-90dcom2l/native.json and close.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.2.3; affected book and canonical retrieval docs are current. The original107/2 desired-order failure PG result is retained without a new runtime claim. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Outputs/original bytes remain ignored on the repository volume; mandatory staged review/artifact/hooks/brief-clear boundary precedes the next producer.
- Commit: REASONBRAID-POLICY-0020 (leaf GENERATED-ARTIFACTS.3.2.3.2.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0021 | Preserve original revocation observer sources and regenerate their diff
- Behavior: Compose R0724 shared authored fixture setup/assertions/five tests with three original hand-written observer sections, then append the recovered experiment to R0721 profiles and derive the original diff. Preserve the unique replaced statements as readable Python source constants; untrack/ignore the generated recovery patch.
- Limits: Source reconstruction/standalone mechanics only; no new Rust compilation, PostgreSQL or runtime qualification. Original110 passes/two desired failures remain historical. Other19 patch producers, remaining artifact classification/history repair and full checkpoint stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare the original test additions with authored R0724 recruitment_guards source: shared setup/assertions/five controls survive; the original INSERT observer, writer-wait/completion section and final desired-order assertion were replaced during repair. Preserve that unique hand-written source rather than delete authored work or substitute a newer experiment. Extract only those readable source seams from the original diff into recruitment_revocation_inputs.py; derive all shared source from R0724. This is source recovery, not a renamed patch, result map or encoded proof archive.
- [x] **FIX / ADDRESSED** — add source inputs, a bounded three-seam composition recipe and three meaningful controls. Resolve stable R0721/R0724 work units, fail on missing/duplicate transformation boundaries, derive the diff through standalone Git and retain source identities/status/logs in ignored storage. No generated patch blob is read, and production sources/index are untouched. Repair producer table/README, original revocation decision and recruitment chapter.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_revocation_recipe.py consumes native0, unittest3 OK. Controls cover the actual authored fixture, all three original source seams/five controls, original wait/assertion order and preserved no-local-authority assertion; missing/duplicate/changed seam refusal; exact original-prefix append and repeated/incomplete source refusal. Actual canonical recipe with old archive physically absent consumes native0:10467B SHA25623e0858ec3e7221fd7de115415702807713d610e2e238baa50ee08f8b4834a60 equals the complete HEAD-verified original. Original profiles762450B SHA25628fd215bcb6bda93df9e47a334d18e1a39e4c8fdbdd1a05a924c08748e5a167b; recovered authored experiment9832B SHA256b5a3c9aca748dca391003936b479a4accf02309b04694abe1d8257787ebf7302; expanded772283B SHA25653f325e5832f59041dca97a18d1b59b0a1f6eca4e38eb6e6f547455788a819a6. All six native Git exits0 with exact original/expanded byte identities after each state. Full command/status/receipt: target/revocation-migration-6l50v7e9/native.json and revocation.json. No implementation edits follow these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.2.4, with affected book/canonical retrieval current. Preserve historical qualification width and explicitly require separately owned historical build/schema provisioning for new PG replay. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Source images, original/output diff, receipts and logs remain ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes the next producer.
- Commit: REASONBRAID-POLICY-0021 (leaf GENERATED-ARTIFACTS.3.2.3.2.3).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.4

- Change record: 2026-11-19 | REASONBRAID-POLICY-0022 | Regenerate the open admission-source experiment and verify complete source trees
- Behavior: Restore original labels and remove later selected/provisional-admission qualifiers from authored R0730 fixture source; register its original five-test module in R0724 profiles. Generate the exact raw/published multi-file diffs and verify file creation/deletion, complete extents and bytes at all six standalone Git states. Untrack/ignore the generated admission patch.
- Limits: Source/mechanical verification only. No Rust compilation, PostgreSQL or runtime qualification; original127 passes/two desired failures remain historical. Other18 patch producers, remaining artifact classification/history repair and full checkpoint stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare the288-line original temporary module with authored309-line R0730 admission coordination source. Original bodies survive; only labels/module introduction and later selected-source/provisional-admission assertions differ. Recover via exact guarded transformations rather than retaining a generated diff. Public patch creation also needs a new source file, so one-file byte checks alone cannot establish complete reverse identity.
- [x] **FIX / ADDRESSED** — add source recipe and extend historical_patch_support with separate multi-file diff/mechanics functions. Native --no-index directory diff verifies exact changed targets; every check/apply/reverse/reapply compares all regular files and bytes, retaining stdout/stderr/native statuses under target. Refuse unsafe source paths, unchanged diffs, wrong complete identities and reused/colliding destinations. Existing one-file interfaces stay unchanged. Repair producer table/README, original admission decision and recruitment chapter.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_admission_recipe.py consumes native0, unittest4 OK; affected existing test_admission_baseline_recipe.py consumes native0, unittest5 OK. Controls exercise actual authored-source reconstruction/five tests, original desired guard assertion, later-qualifier removal, missing/ambiguous seams/repeated registration refusal, native multi-file add/delete/modify/unchanged extents, unsafe paths/no-change/wrong-identity refusal and no Git markers. Initial new control mistakenly expected writer_wait.is_some rather than the authored query assertion; native1/four tests/one failure is retained at target/script-controls-failures/failure-xw_z0var. Correct only that expectation; final four plus existing five pass. Actual canonical CLI with archive physically absent consumes native0: published12331B SHA2567b231c7109cadd6524dea6ee61d0f85aefa7fd52baff8869245c18509392a1be equals the HEAD-verified complete original; raw12333B SHA2560fa8f8effc57bf42eeb08c15b41c7fd1b3038ce334f22684df78f5030d8d52dd. All six native Git exits0, with original762519B profiles, expanded762600B profiles and11262B authored baseline module identities preserved at each expected state; reversal removes the new module. Full command/native/source fingerprints: target/admission-source-migration-gxr9crdf/native.json and admission.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.2.5, affected book/canonical retrieval current; historical runtime scope preserved and fresh historical build/schema setup remains separately required. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Original/output diffs, source images and receipts/logs remain ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes the clock producer.
- Commit: REASONBRAID-POLICY-0022 (leaf GENERATED-ARTIFACTS.3.2.3.2.4).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.5

- Change record: 2026-11-19 | REASONBRAID-POLICY-0023 | Regenerate the directory-consent clock baseline from authored source
- Behavior: Reverse five introduction/visibility/trace changes in R0730 authored fixture source to recover the original six-test clock experiment, register it in R0725 profiles and derive the exact raw/published diffs. A shared source fixture driver handles bounded module registration, exclusive outputs, historical source reads and complete standalone mechanics. Untrack/ignore the generated clock patch.
- Limits: Source/mechanical verification only. No Rust compilation, PostgreSQL or runtime qualification; original128 passes/two desired-clock failures remain historical. Other17 patches, remaining artifact/history repair and full checkpoint retain their owners. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare authored R0730 clock coordination source with the original316-line module. Only the introduction, visibility of past_expiry/finite_pair/set_expiry and trace label differ. Five exact guarded reversals recover the experiment without a patch input; the finite-consent/clock predicates and SQL fixture exception are unchanged.
- [x] **FIX / ADDRESSED** — add recruitment_clock_recipe.py and a shared recruitment_fixture_recipe.py driver over the verified multi-file primitives. Both programmatic and CLI paths use the same authored configuration. The driver accepts only one plain Rust module name, requires unique registration, refuses reused/colliding destinations before history access and preserves source/diff identities and native mechanics in ignored target storage. Repair producer table/README, original clock decision and recruitment chapter.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_clock_recipe.py consumes native0, unittest4 OK after final configuration deduplication. Controls cover actual authored-source reconstruction/six tests, lifetime-only exception/recruitment=false/local-offer assertion, missing/duplicate/moved source-site refusals, safe/unique module registration, actual shared-driver/native six-state execution, receipt identity/no Git markers and output reuse/collision refusal before historical reads. Actual canonical CLI with archive physically absent consumes native0: published13088B SHA256bc050f7636e17a1a9cf0398c2a20ee61ead9e2b3e3b0d2aadc2861ec97507c06 equals the complete HEAD-verified original; raw13090B SHA2564b3d1e0a7ca623505ba1b65869f42e2586a6bd9e54007b1f34fbee3b521c411a. All six native Git exits0 with exact original762519B profiles, expanded762612B profiles and11961B baseline module identities at each expected state, including module deletion/recreation. Full command/native/source fingerprints: target/clock-source-migration-yxtn4_vm/native.json and clock.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.2.6, affected book/canonical retrieval current; original runtime scope and separate historical build/schema provisioning remain explicit. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Original/output diffs, source images, receipts and logs remain ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes the direction producer.
- Commit: REASONBRAID-POLICY-0023 (leaf GENERATED-ARTIFACTS.3.2.3.2.5).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.6

- Change record: 2026-11-19 | REASONBRAID-POLICY-0024 | Regenerate the selected foreign-offer direction baseline
- Behavior: Recover the original five-test public direction experiment from R0730 source, restoring trigger names, query-prefix assertion, trace label and only the two held earlier-open admission counts. Register it in R0726 profiles, generate the original raw/published diffs and verify all six complete source-tree states. Untrack/ignore the generated direction patch.
- Limits: Source/mechanical verification only; no Rust compilation, PostgreSQL or runtime qualification. Original127 passes/two desired-wait failures remain historical. Other16 patches, artifact classification/history repair and full checkpoint stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare the original422-line module with R0730 authored source: all five tests survive, with named trigger/query/trace/admission changes. The first new transformation wrongly assumes only two zero-admission strings exist in the full fixture; actual native controls return1 with two failures/one error (target/script-controls-failures/failure-niuztnrz). A source census finds three zero-admission assertions: WriterFirst is unchanged, while Live/OpenFirst were changed by repair. Scope only those two exact branch prefixes and preserve WriterFirst, rather than weaken the count guard.
- [x] **FIX / ADDRESSED** — add recruitment_direction_recipe.py over the unchanged shared fixture driver. Count exact original transformation extents and bound each held-open branch separately. Preserve canonical AgentRoleId and recruitment=false fixtures, all desired assertions and original writer-first semantics. Add three controls, remove tracking/ignore the generated archive and repair book/producer/canonical retrieval instructions.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_direction_recipe.py consumes native0, unittest3 OK. Controls cover actual authored422-line/five-test reconstruction, trigger extent, two visible admissions/one unchanged zero admission, canonical role ID/recruitment=false/foreign-offer assertion, changed/duplicate/missing seam refusal and shared mechanics failure preserving qualified=false plus error receipt. Actual canonical CLI with archive physically absent consumes native0: published17046B SHA2562fc5da776cc86e029aca08c3a009bb994f0588bddd6ddb6940944ea56483b5de equals the complete HEAD-verified original; raw17048B SHA2567c2934a7df4a333eae1a7339cebae91aa715553d5cdb53e6880f9ca580ee900e. All six native Git exits0 with exact original762519B profiles, expanded762620B profiles and15793B support module identities at each expected state, including file deletion/recreation. Full command/native/source fingerprints: target/direction-source-migration-fao2y9hz/native.json and direction.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.2.7; affected book/canonical retrieval current. Original public-writer runtime scope and separate historical build/schema provisioning remain explicit. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Source images, original/output diffs, receipts and logs remain ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes role retirement.
- Commit: REASONBRAID-POLICY-0024 (leaf GENERATED-ARTIFACTS.3.2.3.2.6).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.7

- Change record: 2026-11-19 | REASONBRAID-POLICY-0025 | Regenerate the trusted-service open role-retirement baseline
- Behavior: Recover the original four-test role-retirement experiment from authored R0730 fixture source through seven guarded reversals, register it in R0727 profiles and derive exact raw/published diffs. Preserve trusted grant issuance, original module setup/grant identity and visible held-phase invitation assertion. Untrack/ignore the generated recovery patch.
- Limits: Source/mechanical verification only; no Rust compilation, PostgreSQL or runtime qualification. Original126 passes/two desired failures remain historical. Other15 patch producers, remaining artifact/history repair and full checkpoint stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare original501-line temporary module with authored R0730 open-role coordination source. Seven source changes account for the original introduction, direct canonical module loader, private issue_for_foreign_role, grant ID, two labels and held-phase invitation assertion. Recover those source changes explicitly rather than copy the later repaired fixture or retain a generated diff. The trusted public create_grant call and four tests are shared authored source.
- [x] **FIX / ADDRESSED** — add recruitment_open_retirement_recipe.py over the unchanged shared source fixture driver and two meaningful controls; exact unique transformation guards refuse missing/ambiguous source. Remove tracking/ignore the generated archive and update producer table/README, original retirement decision and recruitment chapter. Canonical durability now points to authored source recipe rather than a tracked output.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_open_retirement_recipe.py consumes native0, unittest2 OK. Controls cover actual501-line/four-test reconstruction, trusted create_grant/ThreadInvite/grant identity, original visible held admission, surviving A grant and direct module loader; missing/duplicate/changed source-site refusal. Actual canonical CLI with archive physically absent consumes native0: published20057B SHA256987f4a75155771c70215a3735c0116a8306cf09348defb7064528d6a4ca5f448 equals the complete HEAD-verified original; raw20059B SHA25645d1b2447c80cdcac6640ddf026fb87f7b45e0148bdd112985352308fe96babf. All six native Git exits0 with exact original762519B profiles, expanded762632B profiles and18695B support module identities at each expected state, including module deletion/recreation. Full command/native/source fingerprints: target/open-retirement-migration-ivnarult/native.json and retirement.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.2.8, affected book/canonical retrieval current. Historical public-service qualification width and separate historical build/schema provisioning remain explicit. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Source images, original/output diffs, receipts and logs remain ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes actor-cap recovery.
- Commit: REASONBRAID-POLICY-0025 (leaf GENERATED-ARTIFACTS.3.2.3.2.7).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.8

- Change record: 2026-11-19 | REASONBRAID-POLICY-0026 | Recover the original global actor-cap fixture and appended registration
- Behavior: Recover shared original test source from R0732, remove later refusal helpers/readbacks and an additional concurrency control, restore the original wait predicate and hand-written order-independent outcome assertions, and append registration to R0730 profiles in its original position. Extend the shared fixture driver with explicit append placement while retaining its existing default. Untrack/ignore the generated actor-cap diff.
- Limits: Source/mechanical verification only; no Rust compilation, PostgreSQL or runtime qualification. Original181 passes/one desired race failure remain historical. Other14 patches, artifact classification/history repair and full checkpoint stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare original313-line module with authored R0732 source. The repaired suite adds structured refusal helpers/readbacks, actor-lock-specific observations/outcome order and a fourth independent-concurrency test. Recover shared source and preserve the original hand-written result seam in readable recipe source, not an encoded diff or observed result map. Original profiles registration is appended after the boundary module; prepending changes the published diff.
- [x] **FIX / ADDRESSED** — add recruitment_actor_cap_recipe.py and explicit driver placement with complete-source/unknown-placement refusal. Retain safe module names/unique registration and existing default behavior. Add three controls, untrack/ignore the archive and replace old stored-patch/PG instructions with the source-only command in producer README, original actor-cap decision and book.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_actor_cap_recipe.py consumes native0, unittest3 OK; affected test_recruitment_clock_recipe.py/native0/unittest4 and test_recruitment_direction_recipe.py/native0/unittest3 also pass. Controls cover actual313-line/three-test recovery, trusted issuance, order-independent last slot/original blocker predicate, preserved distinct-actor positive, later-control/helper removal, missing/duplicate seam refusal and exact append-prefix/complete-source/placement refusals. First new duplicate-site control appends its mutation inside the deliberately removed later control and correctly does not affect selected source; native1/one failed expectation is retained at target/script-controls-failures/failure-nup5wh8k. Move that test mutation into retained source; final three pass. Actual canonical CLI with archive physically absent consumes native0: raw/published12319B SHA256994c3cde5a9e4369a564eb61d1c812f0cb1c1c13a7da11ed3a9e11d3bc6f7058 equals the complete HEAD-verified original, with no blank-context normalization. All six native Git exits0 with exact original763044B profiles, expanded763127B profiles and11213B support module identities at each expected state, including module deletion/recreation. Full command/native/source fingerprints: target/actor-cap-migration-wd5oxpfa/native.json and actor.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.2.9; affected book/canonical retrieval current. Historical trusted issuance/runtime width and separate historical build/schema setup remain explicit. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Original/output diff, source images, receipts and logs remain ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes close-principal retirement.
- Commit: REASONBRAID-POLICY-0026 (leaf GENERATED-ARTIFACTS.3.2.3.2.8).


## Change record — GENERATED-ARTIFACTS.3.2.3.2.9

- Change record: 2026-11-19 | REASONBRAID-POLICY-0027 | Recover the final recruitment baseline from authored close-retirement source
- Behavior: Restore original introduction/reason and remove R0734's later scope-refusal helper to recover all five original close-principal retirement cases and blocker assertions. Append original registration to DOC0280 profiles and generate exact raw/published diffs. Untrack/ignore the generated close-retirement archive and close recruitment migration3.2.3.2 after its nine owned producers.
- Limits: Source/mechanical verification only; no Rust compilation, PostgreSQL or runtime qualification. Original186 passes/two desired failures remain historical. Other13 patches, remaining artifact/history repair and full checkpoint stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare original557-line module with authored R0734 fixture source. All five original cases and blocker assertions survive unchanged; only introduction/reason and the later142-line scope-refusal helper differ. Recover those three source changes against DOC0280 rather than keep a generated patch or substitute added repair coverage.
- [x] **FIX / ADDRESSED** — add recruitment_close_retirement_recipe.py over the unchanged shared driver with appended registration and original blank-context normalization. Preserve unique exact selection boundaries and all original desired/positive controls. Remove tracking/ignore the last recruitment archive and repair stored-patch/PG instructions in producer table/README, original close-retirement decision and book.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_recruitment_close_retirement_recipe.py consumes native0, unittest2 OK. Controls cover actual557-line/five-case reconstruction, trusted issuance helper/original reason/explicit blocker assertions, absence of later scope-refusal helper, and missing/duplicate/moved source-site refusal. Actual canonical CLI with archive physically absent consumes native0: published20854B SHA256883c71a063a43023d9ad618ca0fb53c2a3cbf5be017a8be0cdca5958944f9e51 equals the complete HEAD-verified original; raw20855B SHA256e01ad8ede6e13a3885fd24f688531bdc62dcd30eed9e3221801c369cf510588d. All six native Git exits0 with exact original763127B profiles, expanded763250B profiles and19425B support module identities at each expected state, including deletion/recreation. Full command/native/source fingerprints: target/close-retirement-migration-1bioa5a0/native.json and retirement.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — close3.2.3.2 after each of its nine producer-specific cold exact reconstructions and focused controls passed in its own normal commit. Advance tree/index and MEMORY to3.2.3.3, which must split administrative closures before edits. Affected book/canonical retrieval current; historical runtime width and separate historical build/schema setup remain explicit. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Original/output diffs, source images, receipts and logs remain ignored on this volume. Full checkpoint remains separately owned by .6 after implementation/history repair. Mandatory staged review/artifact/hooks/brief-clear boundary precedes the administrative family.
- Commit: REASONBRAID-POLICY-0027 (leaf GENERATED-ARTIFACTS.3.2.3.2.9).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0028 | Recover the original foreign-administrator retirement baseline
- Behavior: Recover four R0737 controls from authored R0738 fixture source, restoring the Exclusive holder and removing later self-retirement/reason tests. Extend the source driver with a validated explicit Rust test-suite path while preserving its profiles default; generate the original R0736 retirement-suite diff. Untrack/ignore the generated role patch and correct stale general stored-patch retrieval prose.
- Limits: Source/mechanical verification only; no Rust compilation, PostgreSQL or runtime qualification. Original10 passes/two desired failures remain historical. Other12 patches, remaining artifact/history repair and full checkpoint stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — inventory13 remaining patches and their current Python consumers, then split all ten administrative producer/consumer closures before edits. Compare original640-line role fixture with authored R0738 source: only introduction, two holder modes and the later two tests differ. This producer registers in retirement.rs, so the profiles-only driver cannot represent its exact source closure. Also reproduce the producer README's stale general retrieve-each-patch instruction after recruitment tracking removal; a fresh-clone reader cannot retrieve those local outputs by that workflow. Own/fix it in this slice.
- [x] **FIX / ADDRESSED** — add admin_role_recipe.py, explicit canonical repository-relative .rs test-source selection and generic fixture CLI labeling. Preserve existing default registration/receipt semantics and safe module names; refuse absolute/traversal/noncanonical/backslash/non-Rust source paths. Remove tracking/ignore the archive; repair source-only/native boundaries in producer README/general paragraph, original role decision and authority chapter. No Python consumer reads this particular archive.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical project_env check_script_controls.py --run test_admin_role_recipe.py consumes native0, unittest3 OK; affected test_recruitment_clock_recipe.py/native0/unittest4, test_recruitment_direction_recipe.py/native0/unittest3 and test_recruitment_actor_cap_recipe.py/native0/unittest3 pass. Controls cover actual640-line/four-test reconstruction, trusted TenantAdmin issuance, exact Exclusive holder modes/later-test absence, missing/duplicate source-site refusal, actual retirement-suite keys/appended registration and nonportable-path refusals. Final canonical CLI after generic label update and with old archive physically absent consumes native0: raw/published24086B SHA25648bcbb4919861afde75c782b39ebdcd17289805bfe447dceb1ca0d1fbe369063 equals the complete HEAD-verified original without blank-context normalization. All six native Git exits0 with exact original33185B retirement source, expanded33276B source and22583B fixture identities at each expected state, including module deletion/recreation. Full final command/native/source fingerprints: target/admin-role-migration-wtuk0jr7/verified-native.json and verified.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — administrative parent active with ten explicit closure owners; tree/index and MEMORY advance to3.2.3.3.2. Affected book/canonical retrieval current. Historical privileged-premise/runtime width and separate historical build/schema setup remain explicit. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Source images, original/output diffs, receipts and logs remain ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes settlement recovery.
- Commit: REASONBRAID-POLICY-0028 (leaf GENERATED-ARTIFACTS.3.2.3.3.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0029 | Preserve original settlement source and regenerate the pre-repair experiment
- Behavior: Compose shared R0743 setup/first five tests with two preserved original hand-written observer/assertion seams. Restore old keys, fresh-admission expectations and test names, then append509 lines to the exact R0740 support file and derive the original diff. Untrack/ignore the generated settlement patch; correct the historical record's stale repair-pending header against its existing R0743 resolution.
- Limits: Original pre-repair source/mechanical verification only. No Rust compilation, PostgreSQL or current cleanup qualification; original16 passes/three desired failures remain historical. R0743 uses a separately owner-accepted authority contract; it is not substituted for the old experiment. Other11 patches, remaining artifact/history repair and full checkpoint stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — R0743 preserves the old administrative-file prefix but moves the matched settlement controls to support/retirement_cleanup.rs; source search locates it after an initial old-file lookup finds no SettlementOrder. Compare the original509-line addition with the first five repaired controls. The accepted contract intentionally replaces old caller-coordination/fresh-admission assertions, keys and observer flow. Preserve those unique authored source seams instead of relabeling the generated diff or presenting the new contract as the historical producer. Original record still says production repair pending despite qualified R0743; update that factual header and follow-up link within this slice.
- [x] **FIX / ADDRESSED** — add admin_settlement_inputs.py with only the two original readable hand-written seams, and admin_settlement_recipe.py deriving shared setup/tests from R0743 and untouched base from R0740. Exact source-boundary/site guards recover original names, key selection/trigger, writer observer/trace and assertions; later causal-proof/recovery tests are excluded. Keep the complete base prefix and standalone six-state identities. Remove tracking/ignore the archive and repair canonical/book/producer source-only instructions and historical/current qualification boundaries. No active Python consumer reads this archive.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical project_env check_script_controls.py --run test_admin_settlement_recipe.py consumes native0, unittest3 OK. Controls cover actual509-line/five-test reconstruction, old keys/fresh three-admission/foreign-order assertions, both original seams, no causal namespace/proof/later controls, changed/missing shared sites and exact append-prefix/repeat/incomplete refusals. First new implementation assumes commas in the source trace; actual controls return1/one error, retained at target/script-controls-failures/failure-v82hq1vb. Direct source inspection finds space-separated fields, correct the exact trace transform/control, then all three pass. Actual canonical CLI with archive physically absent consumes native0: raw/published19750B SHA256bef24dae4159d29fd41eb2aec7482676103a4b828dbdb0b3866b26192fc86a16 equals the complete HEAD-verified original without context normalization. All six native Git exits0 with exact original26952B support file, appended18817B authored experiment and expanded45769B file identities at every expected state. Full command/native/source/seam fingerprints: target/settlement-migration-9l3l0wvx/native.json and settlement.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.3.3; affected authority chapter/canonical retrieval current and the original authority question explicitly distinguished from the existing accepted repair. No memory-intensive job/quiet window, PG, VM or provider work; all own children consumed. Original/output diff, source images, receipts and logs remain ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes revocation/breaker recovery.
- Commit: REASONBRAID-POLICY-0029 (leaf GENERATED-ARTIFACTS.3.2.3.3.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0030 | Recombine the original revocation and breaker experiment from authored source
- Behavior: Recover all sixteen R0744 cases from the shared R0745/R0746 authored fixtures at R0746, retaining only replaced original holder-discovery statements as readable Rust source input. Register against the exact R0743 suite, regenerate the original diff, and untrack/ignore it. Correct the historical record's stale repair-pending type against its existing R0745/R0746 follow-ups.
- Limits: Source/mechanical recovery only; no Rust compilation, PostgreSQL or new production qualification. Original34 passes/eight intended failures stay historical; later repairs remain distinct. Other10 patches and artifact/history repair stay owned; no publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare the original594-line/four-verb source with the later split fixtures. Both retain setup/requests/readbacks/assertions and eight cases each; stronger refusal checks, explicit-backend holders and later same-tenant/audit cases distinguish repairs. The old holder-discovery statements are unique authored input and must be preserved without retaining the generated archive. No active Python consumer reads this patch.
- [x] **FIX / ADDRESSED** — admin_revoke_breaker_recipe.py recombines both families, original trigger/trace names, reset setup, original weak refusal assertion, verb-specific effects and sixteen original names. admin_revoke_breaker_inputs.py retains only original queue-holder source. Shared fixture driver accepts distinct additional authored fixtures and records each fingerprint; default single-fixture transforms remain unchanged. Exact extraction-site/boundary guards reject missing/ambiguous sources. Remove tracking/ignore output and update canonical/producer/book usage and native limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_revoke_breaker_recipe.py consumes0, three tests OK: full594-line/16-case population, both families/orders, original observer/refusal/hold, absence of later controls, missing/changed companion sites and original suite/new-module extent. First implementation uses nonunique whole-file boundaries; two errors retained at target/script-controls-failures/failure-xd4vw6ww, then reset setup still sees later controls (failure-zrloexqe). Bound both original populations before extraction and require unique full function boundaries; final three pass. Affected admin-role3, recruitment-clock4, direction3 and actor-cap3 controls each consume0/OK after the shared driver change. Actual canonical CLI with old archive physically absent consumes0: all23594 raw/published bytes SHA256ed73a06551aba01a9b395efe575d26ca053df86ad9ac8d4cc22ca171da787202 equal the HEAD-verified original, no normalization. All six native Git operations consume0 with exact71815B original/71908B expanded suite and22079B new fixture, including deletion/recreation. Both authored source identities and full command/native/source results: target/revoke-breaker-migration-fvfi4j0b/native.json and baseline.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to3.2.3.3.4. Current contracts and historical results remain distinct in the authority book/canonical/producer instructions. No memory-intensive job, PG, VM or provider work; all own children consumed. Diffs/source images/receipts/logs stay ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes the broad-node consumer closure.
- Commit: REASONBRAID-POLICY-0030 (leaf GENERATED-ARTIFACTS.3.2.3.3.3).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.4.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0031 | Recover the original combined seven-kind node test program
- Behavior: Compose shared authored R0748 helpers/run logic with original authored combined dispatch, fixture budgets/setup, domain SQL and cross-family assertions. Enumerate seven verbs/four orders and regenerate exact raw/published R0747 diffs against R0746. Split the parent into source, prune readers, adjudication reader and final archive-removal leaves before edits.
- Limits: Source/mechanical recovery only; no Rust compilation, PostgreSQL or new production qualification. The archive is retained unchanged only until three current readers migrate under the immediately following leaves. Original60 passes/14 race failures remain historical. Other artifact/history repair stays owned; no publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — R0748 retains common helpers/run logic but narrows the original seven-kind program to token issuance. Later per-verb fixture promotions replace combined request dispatch, stored setup and cross-family mutation assertions. Preserve only those original hand-written program sections, not a diff, measured output or whole generated source snapshot. Two prune setup variants and adjudication_baseline still retrieve this source from the archive; they have explicit sequential owners before removal.
- [x] **FIX / ADDRESSED** — admin_node_inputs.py preserves the five original readable source sections. admin_node_recipe.py recovers shared R0748 sites with exact guards and composes the1056-line/28-case original program, exposes original_controls(root) for consumer migration, and uses standalone source/extent mechanics. Parent active; .4.2 prune, .4.3 adjudication and .4.4 removal pending. Canonical/producer/book source command and limits current.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_node_recipe.py consumes0/three tests OK: all seven verbs by four orders, preserved original inputs/writer wait/guard classification, later-control absence, changed shared source/control refusals, suite-prefix/new-module extent. First implementation tries a nonunique epoch assertion; native1/two errors retained at target/script-controls-failures/failure-rpl88h30. Tool inspection finds both refusal and applied branches; scope the reversal to the adjacent applied-domain check, then three pass. Actual canonical CLI with archive physically moved aside consumes0: full40715B source SHA2560281a88048176dc67cd45cf881997cde1483ebe2e5caa6be9e03521202a7cd74 equals original; raw42615B SHA256261985f47543231808dc5f80aeea51c78a6b0541e2d2bd4db4878c2089e5d509 and published42614B SHA2568913820bcd82f5e82d75adfd8b7d3fe639ca825796cd349813b99b9511f52ac4 exact, one blank-context space removed. Six native Git exits0 verify71979B original/72070B expanded suite plus40715B module at each state, including absence after reversal. Complete command/native/source results target/broad-node-migration-xlsr_2ul/native.json and baseline.json. Restore only the byte-exact existing archive for the immediately owned consumers; it has no staged change. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .4.2. Historical fixture/provider/journal limits remain explicit. No memory-intensive job, PG, VM or provider work; all own children consumed. Source images/diffs/receipts/logs stay ignored on this volume. Mandatory staged review/artifact/hooks/brief-clear boundary precedes prune consumer migration.
- Commit: REASONBRAID-POLICY-0031 (leaf GENERATED-ARTIFACTS.3.2.3.3.4.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.4.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0032 | Migrate both prune source consumers and their receipt contract
- Behavior: Both prune setup variants regenerate original broad source instead of reading its patch. Add a current --source-only preparation mode with fresh ignored workspaces, source mechanics, pure prune projection and consumed rustfmt. Preserve exact formatted original controls. The restored verifier consumes the truthful six-state original-source receipt, separately from four narrowed-candidate operations. Pin eleven explicit own Python source inputs; full initializer producer banks include them.
- Limits: Source/projection/formatting only; no Rust compilation, PostgreSQL, production source mutation or historical full-proof replay. Exact named-base guards and old full-run prerequisites remain. The narrowed-patch workflow stays owned by .3.2.3.3.9 and historical retrieval/build restoration by .4.1. Broad archive remains unchanged until adjudication .4.3 and removal .4.4. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — both initializers extract R0747 source from the tracked diff. Their restored verifier additionally assumes four old archive operations. Adjudication's lexer guard equates the complete current projection file to its old revision, so a pure import refactor needs a compatibility change. Own those interface dependencies in this leaf before edits. The old prune baseline header still says repair pending despite its existing subsequent qualification; correct that label without changing historical results.
- [x] **FIX / ADDRESSED** — admin_node_projection.py reconstructs original source, checks the complete module identity against actual six-state mechanics, pins the explicit own source closure and refuses changed inputs, then prepares a pure projection/formatting receipt. Failure retains qualified=false and an error. Both initializers use it and expose --source-only with fresh repository-relative destinations; their legacy output branch keeps its strict original-base prerequisites. Refactor prune_baseline_projection.project without top-level reads/writes; preserve multiline string values. Adjudication reads its exact frozen historical lexer directly from Git, so current prune structure is independent. Extract/test the restored source receipt contract and update full initializer producer banks. Book/canonical/current instructions distinguish source-only success from unavailable full native replay.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical check_script_controls --run test_prune_source_preparation.py consumes0/five tests OK: actual pure prune population/seventeen helpers/stored premise and changed required site, both entry-point contracts, actual adjacent adjudication four-case projection with frozen lexer, source/qualification/six-step failure falsifiers, existing-path preservation and unqualified failure receipt. First negative control mutates a retained field the historical selector does not validate; native1/one failed test retained at target/script-controls-failures/failure-w1foemji. Inspect actual required removals, target the explicitly guarded attempt field, retain the original selector contract, then controls pass. Actual final canonical CLI for each setup with broad archive physically absent consumes0, each rustfmt0 and all six Git exits0. Each complete24646B formatted module SHA2565562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f equals the independently retrieved original narrow-patch module, all11 own Python inputs fingerprinted, no crates diff. Full actual commands/results and per-entry receipts: target/prune-consumer-release-292obcry/native.json, prune_baseline_setup.json and prune_baseline_setup_from_git.json. Earlier successful cold attempt is target/prune-consumer-migration-x0gzguih; final follows receipt/producer-bank changes. No implementation edit follows final checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .4.3. Both archive-free prune readers are complete; adjudication remains the only broad-archive reader. Restore the exact existing broad archive for that immediate next owner. Source images/diffs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes adjudication migration.
- Commit: REASONBRAID-POLICY-0032 (leaf GENERATED-ARTIFACTS.3.2.3.3.4.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.4.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0033 | Migrate adjudication's original-source reader and sealer
- Behavior: adjudication_baseline regenerates broad source and exposes --source-only preparation through its actual four-case projector and frozen lexer. Full preparation validates the six-state source receipt, pins the explicit own source closure, and the sealer validates/pins that receipt before native launch. Invalid/no-argument CLI input returns usage2 without a traceback.
- Limits: Source/projection/formatting only; no Rust compilation, PostgreSQL, production mutation or historical full-proof replay. Full native stages retain exact named-base/old-custody prerequisites; historical build/schema restoration .4.1 and narrowed-patch workflow .3.2.3.3.10 remain owned. Broad archive remains unchanged only until immediate removal .4.4. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — the last reader extracts original R0747 code by applying the broad archive, and its historical-producer bank requires that path. The sealer binds prepared provenance but lacks a regenerated-source receipt contract. Canonical no-argument baseline invocation consumes1 with IndexError at sys.argv[1]; log/own P2 within this leaf before fixing its CLI dispatch. The current baseline header also needs its later caller-work pointer while retaining original observations.
- [x] **FIX / ADDRESSED** — replace old archive/legacy-copy extraction with admin_node_projection.reconstruct_original, preserve the1056-line original count, validate complete source identity/six native successes and save original_source_regeneration.json. Add the explicit own source bank to full preparation, and bind the new receipt/source closure in adjudication_seal. Add --source-only using the actual original projector; explicit argument dispatch refuses malformed/no-argument calls without running native stages. Current book/canonical/instrument instructions expose source-only preparation and distinguish it from unavailable historical full replay.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_adjudication_source_preparation.py consumes0/three tests OK: actual four original orders/seventeen common helpers/open failed_known premise and original fields, real projector/entry dispatch, malformed usage and sealer's source/qualification/six-state failure controls. Actual canonical source-only CLI with broad archive physically absent consumes0; full23758B formatted module SHA256f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c equals the complete independently retrieved original narrow-patch module. Rustfmt0 and all six native Git operations0;11 own Python source inputs fingerprinted; no crates diff. Actual fixed no-argument CLI consumes2 with usage and no Traceback, closing the owned P2. Full actual commands/results and source receipt: target/adjudication-consumer-release-mph1afu3/native.json and source.json. Earlier cold success remains target/adjudication-consumer-migration-n7urx21e; final follows staged-review restoration of the original1056-line invariant and another focused3/OK. No implementation edit follows final checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .4.4. All three broad-archive readers now regenerate source and exact projections; restore only the byte-exact existing archive for its immediate removal owner. Source images/diffs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes archive removal.
- Commit: REASONBRAID-POLICY-0033 (leaf GENERATED-ARTIFACTS.3.2.3.3.4.3).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.4.4

- Change record: 2026-11-19 | REASONBRAID-POLICY-0034 | Retire the broad-node generated archive after its consumer closure
- Behavior: Untrack/delete and ignore the generated R0747 broad-node diff after source recovery and all three consumers migrate. Remove obsolete restore commands and current-retention wording. Close parent .3.2.3.3.4 and advance to narrowed node revocation .5.
- Limits: Source/mechanical/projection/formatting qualification only; no Rust compilation, PostgreSQL, production mutation, historical full-proof replay or publication/history rewrite. Nine other patch outputs and remaining artifact/history repair stay owned. Historical native results are unchanged and not recreated.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — the broad diff remained tracked solely while its original-source recovery and three readers were repaired. All source/consumer leaves now pass without it; current README still offers reverse commands for the retired path and claims raw output remains retained without a fresh custody replay. Replace those with the current recipe and explicit historical observations.
- [x] **FIX / ADDRESSED** — preserve a HEAD-verified local original only under ignored target storage, remove the tracked archive and declare its retired destination in .gitignore. Current canonical/producer/book usage describes source regeneration and all three migrated readers, with old native custody framed historically. Mark .4.4/parent .4 done; tree/index/MEMORY advance together.
- [x] **NO REGRESSION / FOCUSED CHECK** — with the archive permanently absent, actual canonical admin_node_recipe CLI consumes0 and reproduces all42614 published bytes SHA2568913820bcd82f5e82d75adfd8b7d3fe639ca825796cd349813b99b9511f52ac4, plus raw42615B SHA256261985f47543231808dc5f80aeea51c78a6b0541e2d2bd4db4878c2089e5d509. Both prune setup --source-only CLIs and adjudication --source-only CLI each consume0; each complete formatted module equals its independently retrieved original: prune24646B/SHA2565562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f, adjudication23758B/SHA256f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c. Each receipt is qualified within its declared source-only scope; every six-step Git reconstruction returns0, all three rustfmt runs return0, and no crates diff appears. Complete four-command/native results and per-entry receipts: target/broad-node-removal-91o2tnsm/native.json, baseline.json, prune_legacy.json, prune_git.json and adjudication.json. No implementation code changes in this leaf; previous focused Python controls remain green at their commits.
- [x] **LOCKSTEP / CUSTODY** — all three Python readers no longer name/read the broad patch; its absence is exercised through their actual entry points. Original/output diffs, source images, receipts and logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes the next producer.
- Commit: REASONBRAID-POLICY-0034 (leaf GENERATED-ARTIFACTS.3.2.3.3.4.4).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.5

- Change record: 2026-11-19 | REASONBRAID-POLICY-0035 | Regenerate the narrower original node-revocation experiment
- Behavior: Recover the original four R0749 controls from authored source, excluding later JSON/Serialize observations and three guard-mode cases. Register against DOC0282, regenerate the diff and untrack/ignore the archive. Current canonical/producer/book instructions use the recipe and distinguish original source-only recovery from the repaired ordinary suite.
- Limits: Source/mechanics only; no Rust compilation, PostgreSQL or new production qualification. Original54 passes/two desired failures and repaired seven-case qualification remain historical and distinct. Eight other patches and remaining artifact/history repair stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — the R0749 authored fixture preserves the complete original four-case source except two Serialize derives and a structured JSON log, followed by three later guard-mode controls. Diff comparison identifies those exact seams. No active Python consumer reads the archived producer; its current canonical workflow retrieves a generated historical patch blob and must switch to source regeneration.
- [x] **FIX / ADDRESSED** — admin_node_revoke_recipe.py selects the exact original prefix, reverses only the two derive changes and excludes the unique later JSON block with guarded boundaries. Keep all original592 lines/four orders/assertions, then generate against the exact DOC0282 administrative suite with complete standalone source/extent mechanics. Remove tracking/ignore the patch; replace old Git-show/blob instructions and maintain historical/current qualification boundaries.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_node_revoke_recipe.py consumes0/two tests OK: actual592-line/four-order population, original writer-wait/certificate/Exclusive assertions, absence of later JSON/Serialize/mode controls, changed/missing recovery-site refusals. Actual canonical CLI with archive physically absent consumes0: all23842 published bytes SHA256384a4c3de2313164df11e31effe4c36451d4412df1fb0f48534f611050c0b493 equal the HEAD-verified original; raw23843B SHA256e4a7008374e176ee109d430c909f7902273a6ac710da54904a88ef21c07925d2 has one extra blank context space. All six native Git exits0 verify72077B original/72164B expanded suite and22425B original module at every expected state, including deletion/recreation. Complete actual command/native/source identities: target/node-revoke-migration-w9s9sjb7/native.json and baseline.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.6. Current writer/runtime qualification remains unchanged. Source images/original and output diffs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes quarantine recovery.
- Commit: REASONBRAID-POLICY-0035 (leaf GENERATED-ARTIFACTS.3.2.3.3.5).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.6

- Change record: 2026-11-19 | REASONBRAID-POLICY-0036 | Regenerate the original quarantine experiment and historical header format
- Behavior: Recover the exact613-line/four-case R0750 authored prefix, keeping original structured observations and excluding only later Shared-holder controls. Generate against DOC0284; restore the publisher's omission of the new-module index header through a guarded formatter. Untrack/ignore the generated archive; current canonical/producer/book instructions use the recipe.
- Limits: Source/mechanics only; no Rust compilation, PostgreSQL or new production qualification. Original61 passes/two desired failures and subsequent repaired qualification remain historical and distinct. Seven other patches and remaining artifact/history repair stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — direct source comparison finds the complete original23276B prefix unchanged, including Arc import/Serialize/JSON readbacks. No active Python reader uses the old archive. First cold native recipe and all six mechanics consume0, but independent exact comparison consumes1:24719B differs from the old24694B despite exact payload. Full retained native/false-exact result target/quarantine-migration-a4mxcjr_/native.json. Tool diff isolates one25B new-file index line; historical main index is retained and new-module index omitted. Own P1 within this leaf before fixing it; do not relabel mechanical success as exact reproduction.
- [x] **FIX / ADDRESSED** — admin_quarantine_recipe.py selects the unique later-control boundary and preserves original prefix bytes. Shared driver optionally applies a named authored patch formatter before output/mechanics; default unchanged. The recipe formatter accepts exactly one known module/new-file header and one native eight-digit index, removes only that index, and refuses missing/ambiguous/malformed sites. The receipt records the formatter. Payload/whole-source checks remain mandatory. Remove tracking/ignore output, replace old blob retrieval and preserve bounded stored-work/provider and historical/native limits in current docs.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_quarantine_recipe.py consumes0/three tests OK:613 lines/four orders/exact authored prefix, Arc and original structured observations/writer-wait, later-control absence, missing/duplicate boundary refusal, exact selective header removal with main index/payload preserved and malformed/duplicate header refusals. Affected default-driver test_admin_node_revoke_recipe.py consumes0/two tests OK. Final actual canonical CLI with archive absent consumes0: all24694 published bytes SHA2563b162659814a5ab86cff523a1d73397da7ca93692e469c47807c64c4701a5f3e equal the HEAD-verified original; historical raw24695B SHA256e5231b427e2dcf9f15874d9a717bce684d0aa3583dfc5e4696aaab7e43671dc8 has one extra blank context space. All six native Git exits0 verify72164B original/72249B expanded suite and23276B module including deletion/recreation. Actual default node-revoke CLI also consumes0, formatter None, original23842B published fingerprint unchanged and six Git exits0. Full final commands/results and receipts: target/quarantine-release-t3vmn5jy/native.json, baseline.json and default-node.json. The25B mismatch is resolved. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.7. Current quarantine writer/runtime qualification is unchanged. All source images/original and output diffs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes plain-replay closure.
- Commit: REASONBRAID-POLICY-0036 (leaf GENERATED-ARTIFACTS.3.2.3.3.6).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.7

- Change record: 2026-11-19 | REASONBRAID-POLICY-0037 | Regenerate plain-replay source and migrate the preservation checker
- Behavior: Recover the exact643-line/four-case R0753 authored prefix and register against DOC0287. The source-preservation checker regenerates controls instead of retrieving an old patch blob; retain its narrow predicates/eight faults and add explicit --from-git comparison of DOC0288/R0753. No arguments retains the current-checkout checkpoint scope. Untrack/ignore the generated archive; update canonical/book/current usage.
- Limits: Historical own-source preservation/mechanics only; no Rust compilation, PostgreSQL, production mutation or new runtime qualification. Named-pair success qualifies no later production code. Original68 passes/two desired failures and repaired/adjacent runtime results remain historical. Six other patches and remaining artifact/history repair stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — authored R0753 retains all24287 original source bytes before later Shared-holder cases; no transformations of original predicates/readbacks are needed. plain_replay_source_identity reads the generated archive through Git and reconstructs original controls, then checks a deliberately narrow R0753 source contract. Merely deleting the file leaves that blob dependency; replace it with the recipe and preserve the exact selected historical source pair without accepting later sibling drift.
- [x] **FIX / ADDRESSED** — admin_plain_replay_recipe.py selects the unique later-control boundary and uses standalone full source/extent mechanics. Refactor the checker to read authored source through named units, regenerate the original module/registration, bind those identities to actual six-state reconstruction, and reuse its unchanged preservation predicates/eight copied faults. --from-git checks the actual DOC0288/R0753 pair from current refs; no arguments still checks the current checkout against its original. Fresh repository-relative outputs refuse overwrite, and failures retain input/reconstruction pins with qualified=false. Remove tracking/ignore the archive; replace current blob retrieval and stale broad-archive references, retaining historical/current runtime boundaries.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_plain_replay_recipe.py consumes0/five tests OK:643 lines/24287B/four orders/exact prefix/structured observations, later-control absence and boundary refusals, actual historical source-pair preservation with all eight fault labels refused, explicit CLI dispatch/bad usage, failed-source receipt despite successful mechanics and no overwrite. Actual canonical recipe CLI with archive absent consumes0: all25774 published bytes SHA2561ec35117968461b76dd037e6753bdaf55ea56d969f95a3c2d10c50aea59986c5 equal the HEAD-verified original; raw25775B SHA256d44a46249c0305fee71f55384c93e273fa93a9ed4916afa80c5c567400cda21d has one additional context space. All six native Git exits0 verify72249B original/72338B expanded suite and24287B module including deletion/recreation. Actual source-checker --from-git CLI with archive absent also consumes0, qualifies the selected historical source pair, refuses all8 copied faults, preserves4946B body SHA2561b9804fe68d41a84222179eec5e20d10c1ee84a2feb61e4891cf3aa41d42b584 and24287B prefix SHA25647837a32bfe441b1c1ebdfc15a23c4f1c9dd1437ce033b7092989ce036f058fa. No crates diff. Full actual commands/results and receipts: target/plain-replay-migration-o7vz4yqf/native.json, baseline.json and identity.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.8. No maintained Python reader names/reads the retired plain-replay archive. All original/output diffs/source images/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes duplicate-replay closure.
- Commit: REASONBRAID-POLICY-0037 (leaf GENERATED-ARTIFACTS.3.2.3.3.7).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.8

- Change record: 2026-11-19 | REASONBRAID-POLICY-0038 | Regenerate possible-duplicate replay and migrate its source checker
- Behavior: Recover all723 original DOC0293 lines from authored R0756, restoring exactly three historical request borrows before later Shared-holder controls. Register against DOC0292. The preservation checker regenerates original controls and adds explicit named DOC0293/R0756 comparison while retaining its narrow predicates, eight faults and three-borrow promotion rule. Untrack/ignore the diff and update current book/canonical usage.
- Limits: Historical own-source preservation/mechanics only; no Rust compilation, PostgreSQL, production mutation or new runtime qualification. Original redundant borrows intentionally remain in the recovered experiment; ordinary promoted controls remain unchanged. Named-pair success qualifies no later retry/sibling code. Original75 passes/two desired failures and repaired/adjacent results remain historical. Five other patches and remaining artifact/history repair stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — compare all27391 original bytes with authored R0756's first four cases: only three redundant request borrows differ; later Shared-holder helpers/controls follow the original prefix. The source checker already declares that exact27391-to27388 promotion rule but retrieves its original through a generated Git patch blob. Restore those original sites in the recipe, preserve the declared comparison, and remove the blob dependency without accepting later source drift.
- [x] **FIX / ADDRESSED** — admin_duplicate_replay_recipe.py guards the unique later helper and exact one/two request sites, restores only three borrows and uses complete source/extent mechanics. The checker reads authored source by named units, regenerates the module/registration, binds both to actual six-state identities and preserves its unchanged body/sibling/API/export/promotion assertions and eight copied faults. Explicit --from-git verifies the actual DOC0293/R0756 pair; no arguments retains current-checkout checkpoint semantics. Fresh ignored receipts preserve failed input/reconstruction pins, refuse overwrite and keep qualified=false on source failure. Remove tracking/ignore the archive and replace current blob workflow with scoped source commands.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_duplicate_replay_recipe.py consumes0/five tests OK:723 lines/27391B full golden fingerprint/four orders/structured observations/reservation fields, exactly three restored borrows and27388B promoted prefix, missing/duplicate boundary or changed-site refusals, actual source-pair checks/eight faults, explicit CLI/bad arguments, source-failure receipt despite successful mechanics and no overwrite. Actual canonical recipe CLI with archive absent consumes0: all28981 published bytes SHA256893e1f2e1933e3e7f9746708f795e5c92addee1d8f42da203658f00f383c47a3 equal the HEAD-verified original; raw28982B SHA2567061b08ea6268fd905cc0635f09c578f38992da111a4e7da43ec5d5329e5196f has one additional context space. All six native Git exits0 verify72338B original/72435B expanded suite and27391B module, including deletion/recreation. Actual checker --from-git CLI with archive absent consumes0/refuses8 faults and preserves8717B body SHA256c77ac937d8a736fd24589e03f137fcc4446d4caa5c0ba65da41ee31dea5d3ebf,27391B original SHA256abc65b60c4f81264f4a34a0c26a4e690090a392d4fd86e30a75535e94f3c6d19 and27388B promoted SHA256a753fe2cc67c85f0b1a98d35da663c2472d087340a0ecd25a49cb24a4044b1e8, exactly3 borrows. No crates diff. Complete actual commands/results/receipts: target/duplicate-replay-migration-lrqpppez/native.json, baseline.json and identity.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.9, whose actual producer/consumer dependencies must be split before edits. No maintained Python reader names/reads the retired duplicate archive. All original/output diffs/source images/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes prune closure.
- Commit: REASONBRAID-POLICY-0038 (leaf GENERATED-ARTIFACTS.3.2.3.3.8).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.9.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0039 | Recover the original prune source and publisher framing
- Behavior: Split the five-consumer prune closure into six leaves before edits. Recover the original660-line/four-case R0757 prefix against DOC0298 and reproduce the original difflib header shape. Keep the old archive unchanged until all five consumers migrate; current book/canonical instructions use source regeneration.
- Limits: Source/mechanics only; no Rust compilation, PostgreSQL, production mutation or new runtime qualification. Original82 passes/two desired failures and repaired/adjacent results remain historical. Five tracked patches and remaining consumer/artifact/history repair stay owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — the complete24646-byte original module is an unchanged prefix of authored R0757 before later Shared-holder controls. Its publisher used Python difflib, omitting both native index lines and hunk function-context suffixes; source payload and one historical blank-context normalization remain exact. Existing consumers still read/write the narrow archive; .9.2 through .9.6 own their migration and removal. Both setup writers and adjacent manifest writer have P1 source-path-output defects scheduled before removal.
- [x] **FIX / ADDRESSED** — admin_prune_recipe.py guards the unique source boundary and known two-file/index/hunk framing, then uses six complete source/extent states. Preserve original structured readbacks, retention/deletion assertions and all four orders. Keep the archive for consumer continuity; document current fresh ignored output usage and historical native prerequisites.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_prune_recipe.py consumes0/three tests OK:660-line golden source identity, four original orders/structured observations/retained row and delivered deletion assertions, changed/ambiguous boundary refusals, framing-only payload preservation and unknown index/hunk refusal. First control incorrectly assumed the fixture contained the independent reader's cutoff check; retained failure-tmbi6a0p and corrected the control to the actual fixture assertions. Actual canonical recipe CLI with archive physically absent consumes0: all26036 published bytes SHA256b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760 equal the HEAD-verified original; raw26037B SHA256cd9904527c08e9bf4df39c60b3cdaa7cdf7c468da395b398c3ad7a3147b92bb9 retains one extra context space. All six native Git exits0 verify complete original/expanded suite and24646B module SHA2565562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f, including deletion/recreation. Complete commands/results/receipts: target/prune-recipe-migration-abfdo9n_/native.json and baseline.json. Restore the existing archive byte-exact after this cold check. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.9.2. All source images/output diffs/receipts/logs remain ignored on this volume; the existing archive is unchanged. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes checker migration.
- Commit: REASONBRAID-POLICY-0039 (leaf GENERATED-ARTIFACTS.3.2.3.3.9.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.9.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0040 | Reconstruct prune preservation controls and migrate their signoff consumer
- Behavior: Replace the checker's generated Git-blob dependency with the authored prune recipe and explicit named DOC0300/R0757 pair. Preserve its exact check predicates/eight faults and narrow no-argument checkpoint mode. Keep JSON stdout and migrate the downstream signoff reader to the qualified six-state source receipt. Current book/canonical usage explains source boundaries and historical prerequisites.
- Limits: Own historical source preservation/mechanics only; no Rust compilation, PostgreSQL, production mutation, full historical native signoff or later-source qualification. The original four-operation/native signoff remains historical. Archive retained unchanged until remaining writers/preparation/freeze migrate under .9.3 through .9.6. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — the checker retrieves its original controls through a stored generated blob. Its actual named base acc737 is DOC0300, the cleanup after DOC0299. The downstream signoff parses JSON stdout and expects four old Git operations; migrate that receipt consumer within this leaf rather than breaking custody. First focused control wrongly conflates the canonical8081-byte whole function with the checker's narrower suffix; failure-pvy551xl retains the refusal. Direct named-source tools prove the8081-byte function fingerprint exactly matches the canonical record after excluding two trailing newlines, while its preserved7653-byte suffix and all following sibling bytes are identical across the repair. Preserve the original predicate boundary; document both extents.
- [x] **FIX / ADDRESSED** — resolve authored units instead of historical patch blobs, regenerate original module/registration, bind them to successful complete six-state source identities and retain every original check predicate byte-for-byte. --from-git checks the named original/repaired sources today; no arguments keeps current-checkout checkpoint semantics. Fresh ignored receipts retain input/reconstruction pins and qualified=false on source failure. Keep JSON stdout, eight copied faults,24646 original/promoted bytes and zero borrow elisions. Signoff requires qualified source/reconstruction, six zero actual exits and exact original module identity; all other native/input prerequisites remain strict.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_prune_recipe.py consumes0/seven tests OK: original source/framing controls, actual source pair and7653/8081 boundaries, eight faults, CLI dispatch/usage refusal, failed-source receipt despite successful mechanics/no overwrite, actual regenerated signoff receipt plus five damaged custody refusals. Actual canonical checker --from-git with archive physically absent consumes0; JSON stdout equals its saved receipt; all six Git exits0 and reconstructed26036 patch bytes equal the HEAD-verified archive. It preserves7653B suffix SHA2569da559adbb4df759fc552781f305ac9c6a780ad6e876f5e5bc7dcccfbd01459b and24646B original/promoted controls SHA2565562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f, refuses8 faults and elides0 borrows. Complete actual commands/results/receipts: target/prune-identity-release-k2vehbgc/native.json and identity.json. Independent old/new function extraction confirms check predicates unchanged. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.9.3. The checker no longer names/reads the generated archive; the old tracked archive remains byte-exact for other consumers. Source/output/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes setup writer migration.
- Commit: REASONBRAID-POLICY-0040 (leaf GENERATED-ARTIFACTS.3.2.3.3.9.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.9.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0041 | Keep both prune setup writers in ignored storage and exercise their actual outputs
- Behavior: Share the actual historical difflib/expectation writer between both setup variants and their current source-only modes. Route patch, raw diff and generated map to fresh target-only paths; fingerprint the explicit source closure and predecessor expectation input. Qualify the outer receipt only after source/projection/formatting, exact candidate identity and complete generated-output mechanics. Current book/canonical instructions describe nested custody and ignored output paths.
- Limits: Source/projection/formatting/output mechanics only; no Rust compilation, PostgreSQL, production mutation or fresh full historical replay. Full legacy initializers retain named-base, old bank/native/schema and other historical-input prerequisites. Existing tracked expectation inputs remain read-only until .3.2.4 classification. Archive unchanged until .9.4/.9.5 readers migrate and .9.6 removes it. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — both setup variants duplicate an actual writer that opens the generated narrow patch and result map beneath docs/tasks/artifacts. Earlier source-only mode exercises only projection/formatting and cannot verify the remaining writer defect. P1 owned in .9.3 before edits. Candidate consumers use bank archive paths, so routing those paths to target preserves their interface without modifying production source or old evidence.
- [x] **FIX / ADDRESSED** — prune_baseline_outputs.py keeps the original difflib payload/blank normalization and eighty passing predecessor names plus four authored outcomes, writing only fresh ignored patch/raw/map files. Both historical main branches call this writer and publish its target archive path; their producer banks include the explicit source/input closure. Both current --source-only modes invoke the same writer after real broad-source reconstruction, projection and rustfmt, assert complete candidate identity against authored R0757, then run six complete output states. An outer qualified=false receipt retains partial-stage custody on failure and qualifies only after output mechanics and unchanged-input checks.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_prune_source_preparation.py consumes0/seven tests OK: both actual entry points produce exact source/patch/84-name map, six output states, relative target files and no overwrite; writer refuses source paths, stale outputs and wrong predecessor population; writer failure remains unqualified after actual successful projection; existing projection/lexer/restoration controls still pass. Actual two canonical setup --source-only CLIs with old archive physically absent consume0 each: all26036 bytes SHA256b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760 equal the HEAD-verified original and both generated maps equal the original84 names (82 ok/two FAILED). Both rustfmt exits0, broad-source six native exits0 and actual output six native exits0. Both24646B modules SHA2565562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f remain exact; no crates diff. Complete actual commands/results/receipts: target/prune-writer-migration-znujmeof/native.json, legacy.json and git.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.9.4. The old tracked archive and expectation inputs are unchanged; all new outputs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes repair preparer migration.
- Commit: REASONBRAID-POLICY-0041 (leaf GENERATED-ARTIFACTS.3.2.3.3.9.3).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.9.4

- Change record: 2026-11-19 | REASONBRAID-POLICY-0042 | Regenerate the prune repair preparer's archive and expose scoped current preparation
- Behavior: Replace the specific prune Git-blob retrieval with fresh authored-source reconstruction and guarded target archive materialization. Add an exclusive --source-only mode that produces a fresh ignored source receipt/JSON stdout without old native inputs. Fingerprint the explicit archive-source closure and add it to full-bank producers. Current book/canonical instructions distinguish current-format preparation from immutable historical banks.
- Limits: Original own-source/archive mechanics only; no Rust compilation, PostgreSQL, production mutation, new native bank, old raw evidence recreation or full historical replay. Full preparation retains original source delta, nineteen other historical producers,87 expected outcomes and the exact852837-byte raw log; those historical retrieval/build prerequisites remain .3.2.5/.4.1. Old bank metadata is never overwritten to claim compatibility. Archive remains unchanged until adjacent freeze .9.5 and removal .9.6. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — prune_repair_prepare directly retrieves the original generated prune patch through BASE:path and stores that source-directory path in its bank. It also needs other historical producers and raw native evidence, so exercising the whole bank on current later source would conflate source recovery with unavailable historical replay. Preserve those guards and isolate the actual archive reconstruction as the current focused mode.
- [x] **FIX / ADDRESSED** — prune_archive_source.py regenerates original controls/registration through the existing complete recipe, verifies published identity and unchanged explicit source inputs, and preserves unqualified failure receipts. Its materializer requires qualified six-state reconstruction, matching producer/source/archive identities and regular same-volume files; fresh outputs use exclusive creation, existing bytes must match and are never overwritten. The full preparer excludes the original prune name before reading other historical blobs, uses this helper for a stable ignored repair-source archive and records its source closure. --source-only invokes the same reconstruction without calling build; argparse refuses simultaneous --check-existing. Retain historical banks/results and all other native prerequisites.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_prune_archive_source.py consumes0/four tests OK: actual consumer/source regeneration and exact archive materialization/idempotent reuse, changed existing-byte preservation, four copied custody faults plus linked source/destination/source-path/altered-byte refusals, unqualified reconstruction failure/fresh-receipt guard, actual CLI dispatch bypasses full build and conflicting modes refuse2. Actual canonical preparer --source-only with old archive physically absent consumes0; JSON stdout equals the saved source receipt. The actual materializer creates and re-verifies all26036 bytes SHA256b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760 equal to the HEAD-verified original; all six native Git exits0. Complete actual commands/results/receipts: target/prune-repair-source-migration-mqpqpzsf/native.json and source.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.9.5.1. The full preparer no longer reads the specific prune patch blob; other historical retrieval remains explicitly owned. Follow-on interface inspection finds another prune read in adjacent_prepare's generic archive loop and a verifier source-path manifest assumption; .9.5.1/.9.5.2 now own and schedule those repairs before archive removal. Old tracked archive/expectation inputs are unchanged; all new outputs/receipts/logs stay ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes adjacent-freeze migration.
- Commit: REASONBRAID-POLICY-0042 (leaf GENERATED-ARTIFACTS.3.2.3.3.9.4).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.9.5.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0043 | Regenerate adjacent preparation's prune archive without weakening its historical bank
- Behavior: Exclude the specific prune name from the generic historical Git-blob loop before retrieval. Replace that entry with a freshly reconstructed guarded target archive and explicit archive-source fingerprints while retaining20 archive records. Add current --source-only preparation with fresh ignored JSON custody. Current book/canonical instructions distinguish this source-only result from the historical full bank.
- Limits: Original own-source/archive mechanics only; no Rust compilation, PostgreSQL, production mutation, fresh native input bank or full historical replay. Full mode retains source519, nineteen other archives, focused signoff and prior220 source/name/raw requirements. Those historical retrieval/build prerequisites remain .3.2.5/.4.1; freezer/manifest verifier .9.5.2 follows before archive removal. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — actual interface inspection finds prune_adjacent_prepare's generic twenty-archive loop retrieves the prune generated blob even though its name was absent from the initial five-consumer search. The full adjacent bank depends on earlier native/raw metadata and cannot honestly be recreated by source mechanics alone. Own P1 and split .9.5 before edits; replace only the specific blob while preserving full qualification prerequisites.
- [x] **FIX / ADDRESSED** — archive_inputs first requires unique original20 membership with exactly one prune name, reads only the nineteen other historical entries, regenerates/materializes prune through the shared source helper and replaces its metadata entry with an ignored target path. Full source bank records the explicit archive/source identities; all prior input/raw/name checks remain unchanged. --source-only calls the same reconstruction without invoking full-bank preparation. Old source/native banks remain immutable; the following freezer/verifier leaf consumes the new format.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_prune_archive_source.py consumes0/six tests OK: prior real source/materialization/custody/failure/CLI controls plus controlled metadata transport proving exactly19 historical reads and zero prune-blob reads, real native prune reconstruction/materialization within that control,20 resulting entries/exact archive/source pins, duplicate/missing-prune membership refusals and source CLI bypass of full-bank preparation. The nineteen transport entries are synthetic controls, not a historical replay. Actual canonical adjacent preparer --source-only with old archive physically absent consumes0; JSON stdout equals its saved receipt, all26036 archive bytes SHA256b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760 equal the HEAD-verified original and all six native Git exits0. Complete actual commands/results/receipts: target/prune-adjacent-source-migration-_p7xrst0/native.json and source.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.9.5.2. The adjacent preparer no longer reads the specific prune blob; other historical inputs remain explicitly owned. Old tracked archive/expectation inputs stay unchanged; all new outputs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes freezer/verifier migration.
- Commit: REASONBRAID-POLICY-0043 (leaf GENERATED-ARTIFACTS.3.2.3.3.9.5.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.9.5.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0044 | Bind adjacent archive custody and keep the manifest writer/verifier in target storage
- Behavior: Full freeze verifies regenerated archive/source custody from the new prepared source bank, writes the actual manifest beneath target and records its relative path/fingerprint. The verifier follows that current bank entry and retains exact bytes/suite checks. Add source-only archive/plan reproduction with an outer failure receipt. Close adjacent closure .9.5; current book/canonical instructions preserve native qualification boundaries.
- Limits: Archive-source and original-plan reproduction only; no fresh listing, runtime bank qualification, Rust compilation, PostgreSQL or full historical replay. The23635-byte retained plan and its historical metadata remain read-only inputs until .3.2.4 classification; referenced raw logs are not read by source-only mode. Full source519/history20/population260/actual native closure/eight reader faults stay strict. Other historical retrieval/build prerequisites remain .3.2.5/.4.1; old banks remain immutable. Old prune patch stays unchanged until .9.6 removal. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — adjacent freeze embeds the old source-directory prune key and opens its generated manifest beneath docs; the verifier independently hardcodes that manifest path. Moving the writer alone would break custody. Both defects and the prepared-bank interface are owned by .9.5 before edits. Preserve native metadata/result gates rather than inferring a new run from copied original-plan declarations.
- [x] **FIX / ADDRESSED** — bind_archive checks prepared source pins, freshly reconstructs/materializes the archive and requires exact bank/history entry identity. The shared actual manifest writer refuses source paths/stale files and requires11 unique suites/260 passing planned names with matching summaries. Full freeze keeps every actual metadata/process/reader guard and records target manifest path/pin plus explicit source recipes. verify_manifest follows the bank path and requires regular same-volume target storage, exact bytes and complete suite equality. --source-only uses the same actual writer after source reconstruction, checks explicit source/plan inputs before/after, records partial custody on failure and never freezes a native bank.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_prune_adjacent_outputs.py consumes0/five tests OK: actual source/plan preparation and exact original manifest, archive binding plus source-pin/archive-identity faults, existing receipt/output/source-path refusals and four malformed plans, bank-path verifier plus changed suite/linked/source-path/old metadata/changed-byte refusals, unqualified writer failure after successful source reconstruction and explicit source CLI bypass of full freeze. Actual canonical freezer --source-only with old archive physically absent consumes0; JSON stdout equals its saved receipt, all26036 archive bytes equal the HEAD-verified original, all six native Git exits0, and all23635 manifest bytes SHA256a381194d12edd6d92612c78b171ea7e954ae9d61919724b1781431215f66ad84 equal the retained original plan. Actual current manifest reader accepts that bank path/plan. Source plan and old archive remain unchanged. Complete actual commands/results/receipts: target/prune-freeze-migration-xq6hzjdj/native.json and source.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.9.6. All named prune preparation/identity/setup/freezer consumers now regenerate the specific archive; the manifest verifier uses target custody. Other generic historical restoration remains explicitly owned. Old tracked archive/plan inputs are unchanged; all new outputs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes permanent archive removal.
- Commit: REASONBRAID-POLICY-0044 (leaf GENERATED-ARTIFACTS.3.2.3.3.9.5.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.9.6

- Change record: 2026-11-19 | REASONBRAID-POLICY-0045 | Remove the generated prune archive after its scoped consumer migration
- Behavior: Remove tracking/ignore the generated narrow prune patch after original-source recovery, both setup writers, identity/signoff, repair preparation and adjacent preparation/freezer/verifier migrations. All seven maintained scoped CLI entry points work with the old path permanently absent. Close prune .9 and advance to adjudication .10; current book/canonical usage points to regenerated target outputs. Keep bounded resume/index pointers focused on the next work.
- Limits: Source/projection/formatting/archive and original-plan mechanics only; no Rust compilation, PostgreSQL, fresh native input bank, full historical replay or later-source runtime qualification. Other generic historical archive/schema/raw restoration remains .3.2.5/.4.1. Existing expectation/plan declarations await .3.2.4 classification. Four other tracked patches and source-history repair remain before publication. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — the generated26036-byte prune diff remains tracked only for its old consumers. All named prune consumers have now migrated under .9.1 through .9.5.2, preserving the original authored660-line module/registration, eight source faults and strict unavailable full-native prerequisites. Retain a HEAD-verified local original solely as ignored exact-comparison input; no unique authored work is removed.
- [x] **FIX / ADDRESSED** — remove the archive from the working tree/index and declare its legacy source path ignored. Keep the complete authored recipe, source interfaces, writer/reader custody contracts and command examples. Replace temporary-retention wording in current canonical/book instructions with permanent-absence behavior; do not rewrite historical outcomes or old bank metadata.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual seven canonical CLIs with old archive permanently absent all consume0: direct recipe, both setup --source-only variants, identity --from-git, repair preparation --source-only, adjacent preparation --source-only and adjacent freezer --source-only. Each reproduces all26036 bytes SHA256b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760 equal to the HEAD-verified original. All54 actual Git exits0 (two setup paths each verify six original and six output states; five other paths each six). Both rustfmt exits0, both setup84-name maps remain exact, identity refuses8 faults, and freezer's23635-byte plan remains exact. The archive stays absent after every command. Complete actual commands/results/receipts: target/prune-archive-removal-4kfipbuo/native.json and the seven labeled receipts/logs. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.10 pending actual dependency inspection/splitting. Four remaining tracked patches are adjudication, prune-window, fcntl reference and retry-clock. All regenerated outputs/receipts/logs stay ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes adjudication work.
- Commit: REASONBRAID-POLICY-0045 (leaf GENERATED-ARTIFACTS.3.2.3.3.9.6).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.10.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0046 | Recover the original adjudication prefix and historical Git index width
- Behavior: Split the actual baseline/sealer, repair capture/PG, replay and adjacent/reference archive closure into six leaves before code edits. Recover all629 original R0759 prefix lines against DOC0304 registration source, retaining original structured observations and desired race assertions. Reproduce original seven-character index headers through a guarded formatting callback. Current book/canonical usage exposes the direct recipe; retain the archive until consumers migrate.
- Limits: Source/archive mechanics only; no Rust compilation, PostgreSQL, production mutation or new full historical replay. Original89 passes/two desired failures and repaired94 results remain historical. Archive remains unchanged until .10.2 through .10.6 complete. Other historical retrieval/build restoration remains .3.2.5/.4.1; repair fixture's separate source-path expected-map writer/PG reader is P1 scheduled under .3.2.4 classification. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — all23758 original module bytes are an unchanged authored R0759 prefix before the unique Shared-holder helper. Named original c77b0cd2 is DOC0304; repair capture aa553522 is DOC0305. Original publisher uses seven-character Git indexes while the shared source driver deliberately emits eight; preserve payload and reduce only the known two native header pairs. Baseline writer still emits the patch under docs, repair/PG/replay use fixed source paths, and adjacent/reference loops verify every archive through Git; their specific migrations are owned before edits. The separate fixture94-name map still writes beneath docs and is scheduled with its reader under .3.2.4.
- [x] **FIX / ADDRESSED** — admin_adjudication_recipe.py guards the exact later helper boundary, recovers the original four orders and appends the baseline module registration against named DOC0304. historical_index_width accepts only the original main/new-module headers and exact eight-character native index shape, reducing only index abbreviations. Six complete standalone states verify all resulting source bytes/file extent, including deletion/recreation. Keep the old archive unchanged while consumers migrate and document current fresh ignored usage and native limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_admin_adjudication_recipe.py consumes0/three tests OK:629-line23758B full golden fingerprint/four orders/structured observations/open-attempt assertion, missing/ambiguous boundary refusals and header-width-only payload/context preservation with malformed/preformatted index refusals. Actual canonical recipe CLI with archive physically absent consumes0: all25267 published bytes SHA256b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0 equal the HEAD-verified original; raw25268B SHA25693a64589416d7fd159a218d1d087c45f686fcf6a3db9628465783e34d6f4a7c0 retains one extra blank context space. All six native Git exits0 verify complete original/expanded suite and23758B module SHA256f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c. Restore the existing archive byte-exact after this cold check. Complete actual commands/results/receipts: target/adjudication-recipe-migration-vk6rqtrw/native.json and baseline.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.10.2. Old archive/expectation inputs stay unchanged; all new source/output/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes baseline writer/sealer migration.
- Commit: REASONBRAID-POLICY-0046 (leaf GENERATED-ARTIFACTS.3.2.3.3.10.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.10.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0047 | Keep the actual adjudication writer and baseline/sealer archive readers in target custody
- Behavior: Share the actual native diff writer between full baseline preparation and its current source-only mode. Preserve source trees, native stdout/stderr/status, normalized raw and published patch only under fresh ignored storage. Every baseline run/qualification/restoration/final reader and sealer checks the bank archive path/fingerprint. Source-only mode retains source/projection/formatting, validates the complete candidate against authored R0759, derives the planned91 names and verifies six output states. Current book/canonical usage distinguishes layered custody and full-native prerequisites.
- Limits: Source/projection/formatting/archive mechanics only; no Rust compilation, PostgreSQL, production mutation, new native bank or full historical seal/replay. Full baseline/sealer retains named-base, old source/raw/schema/native prerequisites. Repair capture/PG archive and collector-equivalence migration remains .10.3; other consumers .10.4/.10.5 and archive removal .10.6 follow. Old archive/expectation inputs stay unchanged; old banks remain immutable. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — baseline prepare writes its native-generated patch beneath docs; later baseline reads/apply stages and sealer use the fixed source path. Existing source-only mode stops at projection/rustfmt and cannot exercise that writer. Own P1 under .10.2 before edits. The sealer assumes fixed before/after/raw paths, so migrate its custody alongside the writer rather than silently dropping source/provenance assertions.
- [x] **FIX / ADDRESSED** — adjudication_baseline_outputs.py guards fresh target outputs, isolates source trees, runs the actual public native diff with explicit seven-character indexes and captures status/stdout/stderr before asserting success. Preserve only the known header-prefix and blank-context formatting; retain native and executed raw representations. Central checked archive/source-image readers refuse linked/off-volume/source-directory paths and changed fingerprints. Both full preparation and --source-only invoke that writer; the current mode checks original23758-byte identity, planned87-plus-four expectations, six complete output states and unchanged explicit source/input closure, keeping failed outer receipts unqualified. Full sealer binds the writer's actual source images, archive entry, raw pins and native diff receipt while retaining the1056-line original broad-source contract and every prior native prerequisite. Restores apply the checked bank path.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_adjudication_source_preparation.py consumes0/six tests OK: pure original projection, actual source-only writer with23758-byte module/25267-byte archive golden identities, six output states and91 planned names/two desired failures; actual baseline/sealer archive guards and recorded before/after/module images; unchanged broad-source sealer identity/six-state faults; usage/overwrite/source-path/link/wrong-pin/population refusals; unqualified writer failure after successful projection; controlled native diff failure retains status2/stdout/stderr and creates no archive. Actual canonical baseline --source-only with old archive physically absent consumes0: all25267 bytes SHA256b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0 equal the HEAD-verified original, module23758B SHA256f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c exact. Actual diff exits1 (expected difference), rustfmt0, six original-source Git exits0 and six output Git exits0. Sealer's archive guard accepts the recorded target path; this is not a fresh full seal. Complete actual commands/results/receipts: target/adjudication-writer-migration-uahwjwdr/native.json and source.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.10.3. Baseline/sealer no longer names/reads the old archive source path; the tracked archive stays byte-exact for remaining consumers. All new outputs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes repair capture/worker migration.
- Commit: REASONBRAID-POLICY-0047 (leaf GENERATED-ARTIFACTS.3.2.3.3.10.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.3.10.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0048 | Regenerate repair capture's original archive without requiring old native banks
- Behavior: Split repair capture from worker/collector migration before edits. Replace the capture preparer's specific stored-archive dependency with authored-source reconstruction and stable ignored target custody. Add current --source-only preparation, keeping full original-source/native prerequisites. Record archive-source fingerprints and reconstruction separately; current book/canonical instructions distinguish source recovery from full historical capture.
- Limits: Source/archive mechanics only; no Rust compilation, PostgreSQL, production mutation, new runtime bank or full historical capture/replay. Full mode retains named predecessor/520 inputs, other21 archives, qualified original banks/native results and four copied replay operations. Those historical restoration prerequisites remain .3.2.5/.4.1; worker/collector archive/usage migration remains .10.3.2. Old archive/expectation inputs and native banks stay unchanged. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — repair preparation reads the specific archive beneath docs both directly and in its generic historical loop, then copies the original four-case module through that patch. It cannot be exercised as a full current bank without old named source and native baseline custody. Separate actual archive recovery from those prerequisites; preserve the original full capture/native boundary and schedule worker usage/collector changes in the next child.
- [x] **FIX / ADDRESSED** — adjudication_archive_source.py regenerates the complete original source/registration through the authored recipe, checks published identity and stable explicit source closure, and keeps failed receipts unqualified. Guarded materialization requires qualified six-state reconstruction, matching source/archive pins and regular same-volume target files; exact existing bytes may be verified but never overwritten. historical_inputs requires22 unique names with exactly one adjudication archive and excludes that name before either file or Git-blob reads, preserving21 others. Full capture inserts the regenerated target entry, keeps22 identities and binds its source fingerprints/receipt; every original native/input guard and copied replay remains. --source-only bypasses full-bank preparation.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls --run test_adjudication_archive_source.py consumes0/six tests OK: actual consumer/source reconstruction and exact materialization/idempotent reuse; changed existing-byte preservation; copied qualified/mechanics/source-pin/archive-pin faults, linked/source-path/changed-byte refusals; unqualified source failure/no overwrite; source CLI bypass/usage refusal; controlled21-entry metadata transport proving zero reads of the specific archive; duplicate/missing selected membership refusals before reads. The21 transport entries are synthetic controls, not a historical replay. Actual canonical capture --source-only with old archive physically absent consumes0; JSON stdout equals its saved receipt. Actual materializer creates and re-verifies all25267 bytes SHA256b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0 equal to the HEAD-verified original; all six native Git exits0. Complete actual commands/results/receipts: target/adjudication-capture-migration-ophkaj28/native.json and source.json. No implementation edit follows these checks.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.10.3.2. The capture preparer no longer reads the specific archive source path; the tracked archive stays byte-exact for remaining consumers. All new outputs/receipts/logs remain ignored on this volume. No memory-intensive job, PG, VM or provider work; all own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes worker/collector migration.
- Commit: REASONBRAID-POLICY-0048 (leaf GENERATED-ARTIFACTS.3.2.3.3.10.3.1).

## Change record — GENERATED-ARTIFACTS.3.2.3.3.10.3.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0049 | Check repair worker archive custody and preserve the exact collector bridge
- Behavior: Replace the worker's stored-archive read with checked bank target custody. Seal verifies qualified capture reconstruction, exact archive/source metadata and unchanged producers. Authenticate all four copied collector functions against the named DOC0305 source with exactly one declared archive-guard replacement. Add current source-only preflight and clean argparse dispatch.
- Limits: Archive/source and collector controls only; no Rust compilation, PG launch, full seal, native qualification or historical bank replay. Full mode retains the named predecessor, inherited source/native banks, source proof, 94-name map and all other native checks. Old banks/archive/expectation inputs remain unchanged. Retrieval/build restoration stays .3.2.5/.4.1. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — original no-argument invocation actually exits1 with IndexError before any PG command; original15358-byte worker SHA256 8e3e705d5665f5b6a135327cccf168b52f41f6ecf1f69730679493299f7cf7bc and native/log retained under target/adjudication-worker-migration-afjm7eu4/usage-before.json and usage-before.log. Read-only AST/source comparison shows only one current baseline collector difference: its checked archive guard. Preserve every other character of pin/save/verify/run instead of weakening equivalence to accept arbitrary collector edits.
- [x] **FIX / ADDRESSED** — worker reads the checked target entry; seal authenticates capture reconstruction and sources. The collector bridge compares exact named function text after one archive guard replacement. Source-only preflight exercises archive capture and collector checks without seal/PG; argparse rejects missing, unknown and conflicting modes with exit2. The initial commit hook required FIX and NO REGRESSION acceptance labels; corrected this record, with implementation unchanged.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_adjudication_worker_sources.py returns native0, unittest5 OK. Actual named collector comparison, unrelated baseline/worker text faults, missing legacy guard, archive/source metadata faults, unqualified reconstruction, existing receipt refusal, retained unqualified outer failure and source-mode/no-launch dispatch pass. A qualified inner archive does not qualify failed collector preflight.
- [x] **ACTUAL CLI / CUSTODY** — with the old archive physically absent, actual canonical worker --source-only returns0, matching saved JSON/stdout, exact25267-byte archive, all six Git states0 and four collector functions with one guard replacement. Missing/unknown/missing-output/conflicting invocations each actually return2 without Traceback. Logs and consumed native exits remain under target/adjudication-worker-migration-afjm7eu4/; native.json records all five invocations. Restore and byte-verify the original archive in finally.
- [x] **LOCKSTEP / CUSTODY** — tree/index and MEMORY advance to .3.2.3.3.10.4. Current book, repair guide and canonical method describe the worker command, bridge and limits. All outputs remain ignored on this volume; no heavy job/PG/VM/provider started and all own children consumed. Mandatory complete staged review/artifact/hooks/brief-clear boundary precedes copied replay migration.
- Commit: REASONBRAID-POLICY-0049 (leaf GENERATED-ARTIFACTS.3.2.3.3.10.3.2).

## Change record — GENERATED-ARTIFACTS.3.2.3.3.10.4

- Change record: 2026-11-19 | REASONBRAID-POLICY-0050 | Regenerate the adjudication archive for copied replay controls
- Behavior: Share the original positive/three-fault replay scenarios between current source-only and historical post-native modes. Current mode regenerates/authenticates original source and target archive without old banks; historical mode follows checked bank archive custody and retains every original native prerequisite. Record explicit unchanged current producer inputs separately from the immutable native bank.
- Limits: Source/Git copied controls only; no Rust compilation, PostgreSQL, new runtime qualification, full post-native join or historical-bank restoration. Default mode still needs original source/raw/tool/final/closure/restoration custody. Other21 archives and generated expectation inputs remain unchanged. Historical retrieval/build restoration stays .3.2.5/.4.1. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — replay controls read the generated archive at a fixed docs path twice, even though replay authentication already consumes the candidate bank. Move those reads to the guarded target entry, and separate current copied controls from unavailable full native custody; preserve every native precondition before the historical entry runs scenarios.
- [x] **FIX / ADDRESSED** — copied_replays shares unchanged case mutations, seed checks and exact MAIN/MODULE authentication. All Git operations retain real stdout/stderr/status with a bounded timeout and isolated Git configuration. Source-only mode reconstructs the archive, re-derives named source images and compares complete before/after pins, then runs the same scenarios. Both modes authenticate the explicit current source closure; fresh receipts refuse overwrite and outer failures remain unqualified.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_adjudication_replay_controls.py returns native0, unittest5 OK: actual seven replay operations (six0/one128), six reconstruction states0, all four outcomes, raw stream pins, receipt overwrite refusal, incorrect module binding before Git, missing/changed/linked source authentication, archive target/pin faults, retained failed outer receipt and separate CLI/historical dispatch. No implementation edit follows these checks.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical --source-only invocation with the HEAD-verified original patch physically absent returns0, JSON stdout equals the saved qualified receipt. Positive check/apply0; wrong selected order check/apply0 then changed_module; omitted module check/apply0 then missing_module; malformed check128 with unchanged seed and no apply. Complete actual command/status/streams and receipt remain at target/adjudication-replay-migration-up684e9z/native.json and controls.json. Restore and byte-verify the original25267-byte archive in finally; no old native bank read or PG launch.
- [x] **LOCKSTEP / CUSTODY** — tree/index/MEMORY advance to .3.2.3.3.10.5. Book, baseline guide and canonical method describe current command, checked historical archive and qualification limits. All new outputs remain ignored on this volume; own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes adjacent/reference migration.
- Commit: REASONBRAID-POLICY-0050 (leaf GENERATED-ARTIFACTS.3.2.3.3.10.4).

## Change record — GENERATED-ARTIFACTS.3.2.3.3.10.5

- Change record: 2026-11-19 | REASONBRAID-POLICY-0051 | Regenerate adjacent and reference adjudication archive custody
- Behavior: Replace the selected adjudication archive in both full preparers' generic historical loops with regenerated target custody, comparing its inherited identity without reading the old generated blob. Keep all other21 Git/local comparisons and existing native/source/reference prerequisites. Add current archive-only preparation with fresh receipts and explicit producer provenance.
- Limits: Source/archive custody only; no complete historical bank, native reconsumption, Rust/PG or reference build. Full modes still require exact named predecessors, original input/source/native banks/raw, other21 archives, copied collectors, expected suites and protected reference/custody. Old banks/expectation inputs remain unchanged. Historical retrieval/build restoration stays .3.2.5/.4.1. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — both preparers Git-show every historical entry. That assumes a generated archive remains in Git, and also fails when a prior migrated bank names its target path. Select exactly one adjudication entry by its stable basename before reads; compare regenerated bytes to its declared identity and verify the other21 entries separately.
- [x] **FIX / ADDRESSED** — adjudication_history_source.py requires22 entries/exactly one selected archive, authenticates a guarded target entry, preserves21 exact Git/local identities and replaces only selected metadata. Full preparers bind regenerated receipts plus the explicit helper/source closure in producer provenance; no old native/source/reference checks are removed. Their --source-only mode exercises the same reconstruction/materialization path without a full historical bank; it checks stable producer inputs and retains failed receipts unqualified.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_adjudication_history_source.py returns native0, unittest5 OK. Both actual consumers produce exact25267-byte targets/all six source states0; overwrite refusal, no full-bank CLI dispatch, missing flag exit2 and retained failure receipt pass. A controlled22-entry metadata transport makes exactly21 Git reads and never requests the selected generated blob; selected-pin/membership and changed local/Git other-archive faults refuse. Those21 controlled entries are synthetic transport controls, not historical replay.
- [x] **ACTUAL CLI / CUSTODY** — both actual canonical --source-only CLIs run with the HEAD-verified original archive physically absent and return0; each saved receipt matches JSON stdout, materialized bytes equal the original25267-byte archive and six Git operations return0. Commands, consumed native exits, full streams and receipts remain at target/adjudication-history-migration-717udijt/native.json, adjacent.json and reference.json. Restore and verify the original archive in finally. No old native bank read or PG/reference build.
- [x] **LOCKSTEP / CUSTODY** — tree/index/MEMORY advance to .3.2.3.3.10.6. Book, both preparer guides and canonical method describe current archive-only commands and unchanged full prerequisites. All new outputs are ignored on this volume; own children consumed. Mandatory staged review/artifact/hooks/brief-clear boundary precedes archive removal.
- Commit: REASONBRAID-POLICY-0051 (leaf GENERATED-ARTIFACTS.3.2.3.3.10.5).

## Change record — GENERATED-ARTIFACTS.3.2.3.3.10.6

- Change record: 2026-11-19 | REASONBRAID-POLICY-0052 | Remove the generated adjudication archive after consumer migration
- Behavior: Remove tracking of the25267-byte adjudication patch and declare its old source-tree path ignored. Retain authored recipes/control inputs and all native banks. Close adjudication and the ten-patch administrative family within their source/mechanics scope; advance to prune-window. Update the general producer guide and current book/canonical statements.
- Limits: Maintained scoped source/writer/custody/control entry points only; no Rust compilation, PG/reference build, full native seal/replay or qualification change. Generic historical catalogs, source/raw/schema/native-bank retrieval and old-HEAD recipe availability remain .3.2.5/.4.1. Other three patch families and expectation classification remain owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — the final administrative patch remains tracked despite exact authored-source regeneration and specific consumer migration. Authenticate its bytes against HEAD before removal, retain the original only in ignored target custody and remove its source-tree path permanently. No authored Rust or unique source data is removed.
- [x] **FIX / ADDRESSED** — remove admin_adjudication_retirement_baseline.patch and ignore its exact old path. All ten administrative archives now have authored reconstruction recipes and maintained scoped custody. Correct stale general unmigrated-administrative guidance; document the separate remaining prune-window/fcntl/retry families and full historical restoration boundary.
- [x] **NO REGRESSION / FOCUSED CHECK** — with permanent archive absence, all seven actual canonical CLIs return0: recipe, baseline writer, repair capture, repair worker, copied replay controls, adjacent preparer and reference preparer. Every generated archive equals the independently HEAD-verified25267-byte original SHA256b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0. All54 required Git successes, one expected malformed-hunk refusal128, one rustfmt0 and actual writer diff1 are consumed. Worker collector contract and replay outcomes remain qualified only within their declared source scope. Original qualified Python controls remain unchanged/green at preceding commits; no implementation changes here.
- [x] **HARNESS ROOT CAUSE / CUSTODY** — first verification harness wrongly parsed the baseline writer's status stdout as JSON; both commands already returned0 and retained valid receipts. Inspect actual main/run_cli and full stdout, validate the saved JSON separately, then continue the remaining five commands without overwriting/rerunning completed outputs. Actual commands/exits/streams and all receipts remain at target/adjudication-archive-removal-5lbpm25i/native.json, checks.json and per-entry outputs; harness-correction.json annotates observed outer1/JSONDecodeError and correction. No native failure or full replay result is invented.
- [x] **LOCKSTEP / CUSTODY** — task/index/MEMORY advance to .3.2.3.4. Current book/canonical/baseline/general guide reflect removal and historical limits. New outputs stay ignored on this volume; own children consumed. Review complete staged deletion against the verified original plus all authored changes, check complete index including forced additions, commit through normal hooks and clear/verify the brief before the next leaf.
- Commit: REASONBRAID-POLICY-0052 (leaf GENERATED-ARTIFACTS.3.2.3.3.10.6).

## Change record — GENERATED-ARTIFACTS.3.2.3.4.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0053 | Recover the original prune-window source from authored repair controls
- Behavior: Split prune-window migration into source, checkpoint, repair, publication and removal leaves before edits. Add an authored-source recipe preserving all seven original requests/recovery/assertions and both executed/published archive forms; retain the archive unchanged for its consumer closure.
- Limits: Source/archive mechanics only; no Rust compilation, PostgreSQL, full historical native replay or qualification change. Current six-state mechanics use the published form; historical executed/publication joins retain their separately owned prerequisites. Checkpoint/repair/publication consumer migration remains .4.2–.4.5; historical source/raw/schema/native-bank restoration remains .3.2.5/.4.1. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — original7530-byte patch stores a169-line temporary module and registration. Authored R0758 preserves its fixture/requests/assertions but adds a receipt/state helper, two BC/codec cases and observation-variable framing. Recover the original source through exact guarded seams rather than consuming generated patch bytes. The old checkpoint also has unchecked argv/dictionary dispatch; P2 explicitly owned for reproduction/fix in .4.2.
- [x] **FIX / ADDRESSED** — prune_window_recipe.py reads named R0758 own Git source, removes only the later helper/call and appended cases, restores the original header/inline JSON print and registers against DOC0301 using the unchanged shared driver. No new driver behavior. All seven request values/recovery/response assertions and complete JSON fields survive. Fresh ignored patch/receipt destinations refuse overwrite; raw and published hashes remain separate.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_window_recipe.py returns native0, unittest3 OK: exact169-line6643-byte source SHA25689ab3f43f783c4de6e6a1732ebf5be4892dfe7154a042d288fc90396b8f26fbc, seven original requests/recovery/assertions, later-control absence, five changed seams and duplicate boundary refusals, actual generation/six source states0, exact two-marker inverse and no overwrite. No implementation edit follows checks.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical recipe CLI with the HEAD-verified archive physically absent returns0; all7530 published bytes equal the original, SHA2561d746e72382097c116c12c39f94f0a2bcb8c18667b5f07875310387bdc57fefd. Raw7532 bytes SHA256beadd0875a29808718b1cb503a3c69c7ae02f6e44065639a418827c7a26a6615 preserve only context spaces at zero-based7/13. All six complete source/extent operations return0. Commands, consumed native exit, streams and receipt remain at target/prune-window-recipe-migration-vh_hosu8/native.json and cold.json. Restore and byte-verify the original archive in finally; no native bank or PG launch.
- [x] **LOCKSTEP / CUSTODY** — tree/index/MEMORY advance to .3.2.3.4.2. Current book, baseline guide and canonical method document source recipe, representations and full-replay limits. Outputs stay ignored on this volume; own children consumed. Mandatory complete staged review/artifact/hooks/brief-clear boundary precedes checkpoint migration.
- Commit: REASONBRAID-POLICY-0053 (leaf GENERATED-ARTIFACTS.3.2.3.4.1).

## Change record — GENERATED-ARTIFACTS.3.2.3.4.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0054 | Regenerate checkpoint archive custody and handle bad usage cleanly
- Behavior: Add checked executed/published reconstruction with six source states for each form. Full checkpoint seal regenerates/materializes its executed target archive and binds source/receipt provenance; restore checks and follows the bank target entry. Add current source-only preparation and clean command dispatch, preserving native/input prerequisites and existing replay custody.
- Limits: Source/archive mechanics only; no Rust compilation, PG launch, full seal, runtime qualification or historical native-bank replay. Full freeze/seal/restore retain519 original inputs, other20 archives and native/source custody. Historical final observer reconstructs frozen checkpoint text; that inverse/publication migration stays .4.4 before archive removal. Old banks remain unchanged. Other historical retrieval/build restoration stays .3.2.5/.4.1. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — actual no-argument checkpoint exits1 with IndexError before native work. Original6075-byte source SHA2566b0df81d3223198a90e9f7a597317af5ab1629b2547c00569ac6a923a0c7cb34, native/log and original source retained at target/prune-window-checkpoint-migration-h8lt9ew7/usage-before.json, usage-before.log and original_checkpoint.py. Seal/restore also consume the stored docs archive directly. Preserve both executed/published identities instead of silently conflating their two context-marker spaces.
- [x] **FIX / ADDRESSED** — prune_window_archive_source.py derives both forms, authenticates exact source image extents/pins and performs separate executed six-state mechanics after published success. Qualified receipts require unchanged explicit11-file source closure; guarded materialization checks both mechanics sets, representation, producer/archive pins and same-volume regular target custody, allowing exact reuse but no overwrite. Full seal binds executed target/reconstruction provenance; restore follows its checked bank path. Argparse rejects missing/unknown/conflicting modes. Review moved the original replay-existence guard before new regeneration writes; a focused control proves retained proof refuses without archive preparation.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_window_archive_source.py returns native0, unittest6 OK after the guard refinement: both forms/all12 source states, exact materialization/reuse, existing receipt refusal, damaged producers/pub/executed mechanics/archive pins, linked/source-path/changed-output refusals, invalid representation, retained failed executed preparation despite successful published mechanics, clean dispatch/no native seal and existing public replay refusal before any new receipt. Initial five controls also passed; rerun is justified by the guard change.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical final --source-only with old patch physically absent returns0; saved source-final.json matches JSON stdout and all12 Git states return0. Published7530/SHA2561d746e72382097c116c12c39f94f0a2bcb8c18667b5f07875310387bdc57fefd equals the HEAD-verified original; executed7532/SHA256beadd0875a29808718b1cb503a3c69c7ae02f6e44065639a418827c7a26a6615 is separately materialized and re-verified. Four actual invalid usages return2 without traceback. Final commands/native exits, full streams, both source revisions and materialization metadata remain under target/prune-window-checkpoint-migration-h8lt9ew7/native.json, source-final.json and materialized-final.json. Restore/verify the old archive in finally; no old bank or PG launch.
- [x] **LOCKSTEP / CUSTODY** — tree/index/MEMORY advance to .3.2.3.4.3. Current book/baseline/canonical method describe both forms, current command, native prerequisites and observer/publication owner. Outputs stay ignored on this volume; own children consumed. Mandatory complete staged review/artifact/hooks/brief-clear boundary precedes repair capture migration.
- [x] **DEFECT OWNERSHIP** — dependency read finds prune_window_repair_prepare.expected writes two derived expectation maps beneath docs and seal reads them there. Reproduction is the explicit expected dispatch after its absent-file prerequisites; source shows both writes and derivation from prior maps/297-name native corpus. P1 .3.2.4 owns producer/reader migration before publication, with oracle/input classification and unavailable historical native retrieval .4.1 preserved. This slice does not run that writer or alter those maps.
- Commit: REASONBRAID-POLICY-0054 (leaf GENERATED-ARTIFACTS.3.2.3.4.2).

## Change record — GENERATED-ARTIFACTS.3.2.3.4.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0055 | Regenerate repair archive/module capture and handle usage cleanly
- Behavior: Split repair preparation from its source checker before edits. Skip the specific generated archive before full preparation's other20 Git reads, regenerate its published target entry and matched original module, and re-verify that capture at seal. Add current source-only capture and clean argparse usage; preserve exact historical/native prerequisites and generated expectation inputs.
- Limits: Archive/module capture only; no full519-source bank, source inverse, Rust/PG result, full freeze/seal or historical native replay. Full mode keeps519 sources, other20 archives/21 total identities and native prerequisites. Source checker/replay is next .4.3.2; historical observer/publication .4.4, removal .4.5 and old-HEAD/raw/schema/native restoration .3.2.5/.4.1 remain owned. Expected-map writer/readers remain P1 .3.2.4, untouched/unexecuted here. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — actual no-argument preparer exits1 with IndexError before native work. Original6410-byte source SHA256f094277522a2bc91abe53b9e014bbd9eec886ef92d10023ae65f820fa3b8424c, consumed native/log and original source remain under target/prune-window-capture-migration-1c9vkpgb/usage-before.json, usage-before.log and original_prepare.py. Generic archive enumeration reads its own generated blob; matched_original_module.rs has no authored reconstruction in this preparer. Recover both from the qualified source recipe.
- [x] **FIX / ADDRESSED** — historical_inputs requires21 unique names/one selected archive and excludes it before blob reads. Full freeze regenerates published target custody and exact matched original module, adds its replacement identity and current12-file capture source bank. Seal authenticates source/reconstruction/archive/module custody and pins capture provenance. Shared helper exposes verified reconstruction/original module and guarded retain without changing existing archive semantics. Current --source-only runs the same capture/verification without old banks; argparse refuses malformed usage. Existing expected generation is unchanged and remains separately owned.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_window_capture.py returns native0, unittest6 OK; separate --run test_prune_window_archive_source.py returns native0, unittest6 OK for the changed shared helper. Actual source capture/preseal verification, archive/module/source-pin faults, qualified source-image requirement, changed module/no overwrite, retained failed capture despite successful reconstruction, controlled20-entry transport with zero selected-blob reads, wrong/duplicate membership before reads and clean no-native CLI dispatch pass. Controlled transport is synthetic, not historical replay. No implementation edit follows checks.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical --source-only with the HEAD-verified old archive physically absent returns0; saved source.json matches JSON stdout. Published7530-byte archive equals the original SHA2561d746e72382097c116c12c39f94f0a2bcb8c18667b5f07875310387bdc57fefd; matched6643-byte module SHA25689ab3f43f783c4de6e6a1732ebf5be4892dfe7154a042d288fc90396b8f26fbc is independently pinned. All12 executed/published source operations return0. Four actual invalid usages return2 without traceback. Complete commands/exits/streams and receipt remain under target/prune-window-capture-migration-1c9vkpgb/native.json and source.json. Restore and verify the original archive in finally; no native bank, expected-map write or PG launch.
- [x] **LOCKSTEP / CUSTODY** — tree/index/MEMORY advance to .3.2.3.4.3.2. Book, repair guide and canonical method describe capture/current usage and full historical limits. Outputs stay ignored on this volume; own children consumed. Mandatory complete staged review/artifact/hooks/brief-clear boundary precedes source checker migration.
- Commit: REASONBRAID-POLICY-0055 (leaf GENERATED-ARTIFACTS.3.2.3.4.3.1).

## Change record — GENERATED-ARTIFACTS.3.2.3.4.3.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0056 | Verify the named prune-window repair source pair from regenerated capture
- Behavior: Replace the source checker's stored patch/unprepared module dependency with checked regenerated capture. Add --from-git for the exact DOC0302/R0758 pair. Preserve the original predicate text/eight-fault body, verify complete copied source states through four Git operations, and retain fresh qualified/unqualified receipts plus real streams/statuses. Default mode remains strict to current source and requires current capture before writing proof.
- Limits: Source/Git inverse and copied controls only; no Rust compilation, PG outcome, full native seal or runtime qualification. Default mode requires current source-derived capture and exact current source, refusing incompatible historical banks. Old native files stay unchanged. Publication/frozen observer inverse .4.4, archive removal .4.5, expected-map migration .3.2.4 and historical raw/schema/native retrieval .3.2.5/.4.1 remain owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — replay directly reads the docs patch and Git blob, while main requires a separately prepared matched module and overwrites source_identity.json. Later current sources cannot be passed off as the fixed R0758 pair. Use named own-source Git views, regenerated capture and fresh receipt/copies; default full mode requires current capture metadata before new proof writes and preserves prior receipt bytes.
- [x] **FIX / ADDRESSED** — without_docs/check remain source-byte-exact to authored R0758; falsify moves the original eight-fault body unchanged. Named mode records DOC0302/R0758 revisions and exact source pins, authenticates main/module against capture, checks inverse/faults and runs four actual copied Git operations with complete two-state byte/file-extent checks. Each native result/stream is retained before assertion. Source fingerprints must remain unchanged. Failure cannot qualify from successful capture. Existing receipts/replay copies refuse overwrite; default absent/old capture refuses before creating a namespace.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_window_source_identity.py returns native0, unittest6 OK: actual named pair/eight faults/12 capture states/four replays; exact predicate and moved fault-body source comparison against R0758; retained unqualified inverse after successful capture; wrong expanded source refuses after two actual Git successes with logs retained; reused replay refuses; default missing capture creates no directory and prior source proof is byte-preserved without capture calls; named dispatch and missing-output exit2. No implementation edit follows checks.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical --from-git with old archive physically absent returns0; saved cold.json matches JSON stdout, all eight faults refuse,12 reconstruction and four copied replay operations return0. Matched module remains6643 bytes SHA25689ab3f43f783c4de6e6a1732ebf5be4892dfe7154a042d288fc90396b8f26fbc; regenerated7530-byte archive equals the independently HEAD-verified original. Actual commands/exits/streams/receipt and independent predicate comparison remain under target/prune-window-identity-migration-uxnmge9n/native.json, cold.json and comparison.json. Restore/verify the original archive in finally; no native bank or PG launch.
- [x] **LOCKSTEP / CUSTODY** — repair consumer parent .4.3 closes and tree/index/MEMORY advance to .3.2.3.4.4. Book, repair guide and canonical method describe named/current modes, preserved predicates and native limits. Outputs stay ignored on this volume; own children consumed. Mandatory complete staged review/artifact/hooks/brief-clear boundary precedes publication/observer migration.
- Commit: REASONBRAID-POLICY-0056 (leaf GENERATED-ARTIFACTS.3.2.3.4.3.2).

## Change record — GENERATED-ARTIFACTS.3.2.3.4.4.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0057 | Publish normalized archive bytes without staging or overwriting executed input
- Behavior: Split publication, frozen observer and final-reader leaves before edits. Share the actual publication writer between current archive-only and full-bank modes. Preserve executed/native bank bytes, write a fresh distinct published target and keep exact inverse/fault semantics plus six complete copied source states. Remove the obsolete staged-generated-file preflight.
- Limits: Archive/source mechanics only; no Rust/PG result, full native publication or final join. Full mode requires guarded target archive, qualified source reconstruction, frozen original/provenance inputs and fresh publication custody. Legacy source-path/native-bank restoration remains unavailable/unclaimed; frozen observer/final .4.4.2/.4.4.3 and broader retrieval .3.2.5/.4.1 remain owned. Old native files/expected maps stay unchanged. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — old publisher requires a staged generated patch and overwrites the consumed archive path before writing another bank. Both conflict with source-only/preserved native custody. An initial index-free whitespace probe unexpectedly returns3/raw and1/published, not historical staged2; explicit no-exit-code leaves3/1. Actual Git2.54.0 outputs identify only expected raw lines8/14. Official git-diff documents no-index implying exit-code and check being incompatible with exit-code (https://git-scm.com/docs/git-diff). Diagnose before adopting a protocol; reject the incompatible replacement and remove the obsolete index preflight instead. Probe commands/native exits/full streams remain under target/prune-window-publication-migration-_2uei6m1/; assertion failures are probe-harness failures, no product/native verdict.
- [x] **FIX / ADDRESSED** — publish authenticates the executed target, requires exactly context positions7/13, preserves source-exact inverse/four-fault body, writes a fresh separate published file and checks complete source extents/bytes at all six Git states. Actual streams/statuses are retained before assertions. Existing output/replay refuses before writes. Full mode checks frozen original/historical/provenance inputs, source reconstruction and bank source identities before creating fresh publication custody; actual/qualified native banks remain read-only and the publication bank is exclusive. Source-only mode exercises this same writer after12 source states, pins explicit12-file sources and keeps failure unqualified.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_window_publication.py returns native0, unittest7 OK: actual shared writer/executed preservation/exact published hash/four faults/12+6 Git states; inverse and moved fault-body source-byte equality to DOC0302; wrong representation/existing replay refusal before publication writes; wrong source bytes refuse after two real Git successes with logs retained and executed bytes unchanged; legacy docs archive refuses with two synthetic bank files byte-preserved; failed publication cannot qualify from successful source reconstruction; source/full CLI separation and missing-output exit2. No implementation edit follows checks.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical --source-only with old archive physically absent returns0; saved cold.json matches JSON stdout, all18 reconstruction/output Git exits0, four faults refuse and the complete index digest is unchanged. Published7530 bytes SHA2561d746e72382097c116c12c39f94f0a2bcb8c18667b5f07875310387bdc57fefd equal the independently HEAD-verified original; executed7532/SHA256beadd0875a29808718b1cb503a3c69c7ae02f6e44065639a418827c7a26a6615 remain unchanged at a separate path. Commands/native exits/streams/receipt: target/prune-window-publication-migration-_2uei6m1/native.json and cold.json. Restore/verify the old archive in finally. No native bank, Git staging or PG launch.
- [x] **LOCKSTEP / CUSTODY** — tree/index/MEMORY advance to .3.2.3.4.4.2. Book/baseline/canonical method distinguish archive-only current publication from historical native joins and explain why output staging/preflight is removed. Outputs stay ignored on this volume; own children consumed. Mandatory complete staged review/artifact/hooks/brief-clear boundary precedes frozen observer migration.
- Commit: REASONBRAID-POLICY-0057 (leaf GENERATED-ARTIFACTS.3.2.3.4.4.1).

## Change record — GENERATED-ARTIFACTS.3.2.3.4.4.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0058 | Recover frozen observer source versions without historical execution
- Behavior: Add source-only recovery from authored DOC0302 reader/checkpoint/correction sources. Extract exactly six literal transformations statically, derive both V1/V2 observer forms, enforce exact source roundtrips and unchanged reader state/admission prefix, and refuse five copied source faults. Guard default historical mutation with exact frozen V1 source before bank reads/writes.
- Limits: Frozen source/inverse only; no archive blob, raw/native-bank read, historical Python execution or native outcome. Old native banks/current reader/checkpoint source stay unchanged. Default full mode still needs exact original V1 source and every raw/tool/bank prerequisite; later source refuses. Final-reader source binding .4.4.3 and broader historical restoration .3.2.5/.4.1 remain owned. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — historical correction mutates reader/checkpoint through six declared literal strings, and final joins formerly reconstructed V1 from current file text. Checkpoint migration changes later text beyond that original correction. Recover the exact authored DOC0302 source set and its transforms instead; preserve the frozen historical contract independently of later implementation text. No native-bank fallback or outcome is inferred.
- [x] **FIX / ADDRESSED** — prune_window_observer_sources.py resolves the unique own DOC0302 unit, authenticates all three complete authored inputs, extracts six unique text literals through AST/literal_eval only, checks inverse/forward roundtrips for both observers and the exact pre-native reader prefix. Five copied faults cover frame, bank selection, duplicate/nontext bindings and complete source pins. Fresh ignored V1/V2 images/receipt require unchanged current six-file producer bank; failure remains unqualified. Qualifier --source-only calls that generator without legacy execution; default legacy mode checks exact frozen V1 source before native-bank reads or mutation and retains all original guards.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_window_observer_sources.py returns native0, unittest7 OK: all four exact source forms, six literals/five faults/prefix preservation; appended historical raise is never executed; missing/changed/ambiguous source contracts refuse; retained unqualified recovery/no overwrite; changed producer bank cannot qualify emitted images; actual default later-source refusal precedes native/runpy and namespace creation with current files unchanged; source CLI bypass/usage2. No implementation edit follows checks.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical --source-only with old archive physically absent returns0; cold.json equals JSON stdout, four image identities and five faults verify, current reader/checkpoint bytes remain unchanged. Reader V1/V2 are12492/12790 bytes; checkpoint V1/V2 are6000/6075 bytes. The V2 checkpoint SHA2566b0df81d3223198a90e9f7a597317af5ab1629b2547c00569ac6a923a0c7cb34 matches the independently retained pre-migration source. Full identities, command/native exit and streams: target/prune-window-observer-migration-6jjkngpl/native.json and cold.json. Restore/verify the old patch in finally; mode consumes no archive/native-bank/raw input and changes no ROOT source.
- [x] **LOCKSTEP / CUSTODY** — tree/index/MEMORY advance to .3.2.3.4.4.3. Book/baseline/canonical method distinguish frozen source recovery from historical mutation/native qualification. Outputs stay ignored on this volume; own children consumed. Mandatory complete staged review/artifact/hooks/brief-clear boundary precedes final reader migration.
- Commit: REASONBRAID-POLICY-0058 (leaf GENERATED-ARTIFACTS.3.2.3.4.4.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.4.4.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0059 | Bind final source preflight to checked archives and frozen observers
- Behavior: Authenticate target archive/publication copies and frozen DOC0302 observer sources in the final reader. Add current source-only preflight through actual publication/frozen-source producers. Preserve existing final evidence and all original native/source/raw/closure guards.
- Limits: Source/publication preflight only, explicitly native_final_join:false; no native bank, raw output or closure read in that mode. Full historical replay remains unavailable/unclaimed under .3.2.5/.4.1 and still requires original current-source pins/native custody. No old bank rewrite, native outcome, publication or history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — old final join opened archive/record paths directly, rebuilt V1 from current reader/checkpoint/correction text and overwrote final_verified.json. Later checkpoint changes invalidate that text substitution; completed final evidence must remain immutable. Own and resolve those defects here with checked target paths, frozen authored inverses and an early exclusive-output guard.
- [x] **FIX / ADDRESSED** — shared publication checks require exact two-marker inverse, six successful output states/four original faults, checked regular same-volume archives/record/backup and complete two-file replay extent. Frozen image/source/literal/provenance checks bind four generated forms to DOC0302, and the full inverse requires original producer pins plus retained V1 copies; native execution additionally requires exact frozen V2 reader. Source-only preflight composes real generators, checks fourteen unchanged producer inputs and retains failed outer receipts. Default refuses existing final evidence before bank reads/runpy, missing native custody stays absent, final write is exclusive. All original input counts/source pins/native completion/closure/six final faults remain binding.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_window_final.py returns native0, unittest9 OK: actual eighteen-state/four-form source preflight; damaged publication metadata/exit/path/size/hash; frozen metadata/image/link refusals; backup/source-byte/extra-extent refusal; original V1 producer/copy binding; outer failure after successful inner generators; existing-final/missing-native preservation; exact historical native completion/closure/six-fault source guards; source CLI separation/usage2. No implementation edit follows the passing check.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical --source-only while old archive physically absent returns0, cold.json equals JSON stdout, all18 Git statuses0/four frozen forms/five observer faults/fourteen producer inputs verify and native_final_join is false. Current reader/checkpoint and any existing actual/qualified/published/final bank bytes remain identical; old archive restored/verified in finally. Command/native exit/streams/receipt: target/prune-window-final-migration-r3z7jk0u/native.json and cold.json. No native launch, old bank rewrite or staging.
- [x] **LOCKSTEP / CUSTODY** — publication/observer/final parent .3.2.3.4.4 closes; tree/index/MEMORY advance to removal .4.5. Book/baseline/canonical method explain exact commands, immutable/frozen custody and full native limits. Outputs stay ignored on this volume; own jobs consumed. Complete staged review/artifact/hooks/brief-clear boundary precedes archive removal.
- Commit: REASONBRAID-POLICY-0059 (leaf GENERATED-ARTIFACTS.3.2.3.4.4.3).


## Change record — GENERATED-ARTIFACTS.3.2.3.4.5

- Change record: 2026-11-19 | REASONBRAID-POLICY-0060 | Remove generated prune-window archive after scoped consumer closure
- Behavior: Remove/ignore the 7530-byte prune-window patch after source recipe/checkpoint/repair/publication/observer/final consumer migration. Keep authored sources, transforms, native prerequisites and current target commands; retire obsolete stored-patch replay commands.
- Limits: Source/archive mechanics only; no Rust compilation, PG launch or full historical native replay. Original current-source/schema/build/raw/native custody restoration remains .3.2.5/.4.1, old native banks unchanged. Deletion does not remove old Git blobs; unpublished audit/history repair remains .4, published rewrite requires explicit coordination and publication stays held.
- Documentation: current
- [x] **FIX / ADDRESSED** — before removal, complete archive bytes equal HEAD and independent known size/hash7530/SHA2561d746e72382097c116c12c39f94f0a2bcb8c18667b5f07875310387bdc57fefd. Keep the local witness ignored, remove tracking and add exact ignore rule. Maintained code uses checked target custody or an explicit historical selector that skips the selected blob before read; original seven-case authored recipe and all frozen contracts remain. Canonical/book/guide retire stored-patch application and preserve unavailable historical native requirements.
- [x] **NO REGRESSION / FOCUSED CHECK** — with permanent archive absence, run actual canonical recipe, checkpoint --source-only, repair_prepare --source-only, repair_source --from-git, publisher --source-only, qualify_observer --source-only and final --source-only. All seven actual exits0; JSON stdout equals saved qualified receipt for six JSON CLIs, recipe's saved receipt qualifies and regenerated patch equals every old byte. Actual successful Git source operations are6/12/12/16/18/0/18, total82. Four frozen observer forms/five faults pass and final records native_final_join:false. No implementation changes in this leaf; source controls remain in their already checked owning leaves.
- [x] **CUSTODY / LOCKSTEP** — native command/status/streams/receipts and independent original witness stay ignored under target/prune-window-archive-removal-5rpo12ks/. check-ignore --no-index confirms exact rule; full staged deletion is reviewed against original bytes before index artifact check/normal hooks. Parent .3.2.3.4 closes; tree/index/MEMORY advance to fcntl .3.2.3.5. Book/canonical guide distinguish current source regeneration from unavailable native replay. No background job left unconsumed; brief-clear/clean boundary required before next leaf.
- Commit: REASONBRAID-POLICY-0060 (leaf GENERATED-ARTIFACTS.3.2.3.4.5).


## Change record — GENERATED-ARTIFACTS.3.2.3.5.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0061 | Preserve authored fcntl programs and source-only reconstruction
- Behavior: Recover the unique authored controller/child/LLDB source bodies as readable frozen inputs. Add a recipe that derives the historical patch through public Git from those inputs and verifies complete source states without executing the diagnostic; replace obsolete stored-patch/direct-probe retrieval guidance.
- Limits: Source/AST/archive mechanics only, no child, debugger attach, native lifecycle or compiler syscall/file attribution qualification. Original driver99438 exit1/worker timeout and P2 PEER-COLLAB.4.3.2.2.2.3.16.1 remain unchanged/owned. The initial seven-file producer bank omits one loaded helper; immediate correction is owned/closed by .5.1.1. Old archive remains unchanged until removal .5.2; no publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — own archive history has one commit, DOC0288 at2dd25f45b325aa2758aa86465fa5b19ed737ef7a; all-history path log has no tracked standalone fcntl_reference*.py. The generated7830B patch embeds the only durable authored program bodies. Authenticate complete old bytes against HEAD and DOC0288 before recovering each exact reviewed creation hunk, preserving unique authored work rather than treating its payload as disposable framing.
- [x] **FIX / ADDRESSED** — canonical readable inputs contain controller89lines/4052B SHA25678bcb05dbe97a41cb46e656128ec6e477c8c1353128f799a7249efdf1cef3eea, child24lines/987B SHA2563fecd083b8f7420ab0f6123af9c78989bca135a6f470cf002619be614722371c and reader42lines/1934B SHA25692b7887edc93f08b38e8fca4da426e6f60a1481c8d66568be352222e604899e0. Recipe requires those full regular same-volume inputs, parses AST only, renders a three-file diff and omits exactly three checked new-file index headers to recover the original published format. Six complete source states and seven unchanged producer fingerprints gate qualification; existing output/receipt refuses overwrite, failed receipts stay unqualified. Runtime behavior is deliberately frozen, not repaired or executed.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_fcntl_reference_recipe.py returns native0, unittest6 OK: actual full reconstruction/images/six states; changed or linked authored inputs refuse; missing/wrong/extra headers and changed payload refuse; failed mechanics retains unqualified receipt/generated patch; changed producers cannot qualify successful mechanics; JSON CLI separation and three bad usages2. Diagnostic programs are never imported or run. No implementation edit follows checks.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical recipe while old archive physically absent returns0; saved cold.json equals JSON stdout, cold.patch equals all independent HEAD-verified7830 bytes, all six Git statuses0, three recovered images/ASTs/full identities and seven producers verify. Existing diagnostic custody stays byte-identical; archive restored/verified in finally. Native command/exit/streams/receipt/witness remain ignored at target/fcntl-source-migration-2cu_qfya/. No child or LLDB execution.
- [x] **LOCKSTEP / CUSTODY** — artifact README/canonical plain-replay decision/book and existing P2 durable-producer pointer now name canonical inputs/current recipe while preserving failed-lifecycle/ABI limits. Tree/index/MEMORY advance to .5.2; generated output stays ignored on this volume. Complete staged review/artifact/hooks/brief-clear boundary precedes removal.
- Commit: REASONBRAID-POLICY-0061 (leaf GENERATED-ARTIFACTS.3.2.3.5.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.5.1.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0062 | Cover the loaded fcntl output-helper dependency
- Behavior: Add the source-review module loaded by the reused output-path helper to the frozen fcntl recipe's unchanged producer fingerprints. Check actual imported owned modules and dependency-specific mutation rejection; update the documented eight-file bank.
- Limits: Source/AST/archive mechanics only, no original diagnostic execution, native lifecycle or compiler attribution qualification. Original P2 .16.1 remains pending. No artifact removal/publication/history rewrite in this correction.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — import review identifies pg_preparation_profiles_inputs.py's top-level check_source_reviews import. Actual canonical recipe import inventory returns native0 and proves the loaded own modules minus initial SOURCE_FILES is exactly{.githooks/check_source_reviews.py}; the initial seven-file bank cannot detect a change to that loaded dependency. Surfaced during prior commit hooks, logged/scheduled immediately after its clean boundary under this owned leaf. The source-review module itself imports only standard-library modules; no further own import is omitted.
- [x] **FIX / ADDRESSED** — include .githooks/check_source_reviews.py in the before/after producer map, now eight files. Extend the focused control to follow imported module and object origins recursively from the actual loaded recipe, require all loaded own modules to be fingerprinted, and specifically corrupt the source-review fingerprint after successful source mechanics. No original program or shared helper change.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_fcntl_reference_recipe.py returns native0, unittest7 OK after final control refinement. Actual input/output/AST/six-state preservation, damaged headers/input, failure retention, producer mutation and usage controls pass; new loaded-source coverage and dependency-specific mutation refusal pass. No implementation edit follows.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical recipe with old archive physically absent returns0; cold.json equals JSON stdout, all original7830 bytes/six native Git states0/eight producer fingerprints including source-review verify. Old archive restored byte-exact in finally. Command/native exit/streams/receipt/witness stay ignored at target/fcntl-provenance-migration-pm0ksfhg/. No child/debugger/native launch.
- [x] **LOCKSTEP / CUSTODY** — book/artifact README/canonical decision now name the corrected eight-file bank; prior record's seven-file limit explicitly links this correction. Tree/MEMORY resume removal .5.2. Generated outputs stay ignored and same-volume. Complete staged review/artifact/hooks/brief-clear boundary required before removal.
- Commit: REASONBRAID-POLICY-0062 (leaf GENERATED-ARTIFACTS.3.2.3.5.1.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.5.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0063 | Remove generated fcntl archive after authored source preservation
- Behavior: Remove/ignore the7830-byte fcntl diagnostic patch. Retain the exact authored controller/child/LLDB programs, current source-only recipe and original unqualified native lifecycle owner; current retrieval no longer depends on stored patch bytes.
- Limits: Source/AST/archive mechanics only, no child/debugger/native lifecycle or compiler-file/syscall attribution qualification. Original P2 PEER-COLLAB.4.3.2.2.2.3.16.1 remains pending. Old blobs still exist in history; repair/audit .4 remains owned, published rewrites require explicit coordination and publication stays held.
- Documentation: current
- [x] **FIX / ADDRESSED** — independent complete old bytes equal HEAD and known7830/SHA2562751162e6a0b477166f2a9286b515688fa943a3c6b39d0bf9e175cb235b1b5a7 before removal. All unique authored bodies are already committed as readable canonical inputs; the seven-control/eight-file recipe fix is committed before this leaf. Remove generated framing and add exact ignore rule. Book/canonical/artifact README and existing P2 retrieval pointer now record removal while preserving the failed native outcome and source-only limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual canonical fcntl_reference_recipe.py with permanent archive absence returns0. Saved regenerated.json equals JSON stdout; regenerated.patch equals every original7830 byte, all six native Git states0, all three generated ASTs/complete source fingerprints and eight producer inputs verify. No implementation changes here and no diagnostic program is imported/run. Prior focused controls remain in .5.1/.5.1.1.
- [x] **CUSTODY / LOCKSTEP** — command/native status/streams/receipt/original witness stay ignored at target/fcntl-archive-removal-7c1c08iz/. Review the complete staged deletion against the independent original and confirm exact ignore rule before index artifact check/normal hooks. Parent .3.2.3.5 closes; tree/index/MEMORY advance to retry-clock .3.2.3.6, the last tracked patch family. No publication/history rewrite or background job left unconsumed; brief-clear/clean boundary required before next leaf.
- Commit: REASONBRAID-POLICY-0063 (leaf GENERATED-ARTIFACTS.3.2.3.5.2).


## Change record — GENERATED-ARTIFACTS.3.2.3.6.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0064 | Recover independent retry-clock regressions from authored Rust source
- Behavior: Add source-only reconstruction of R1238's original helper/two controls from authored R1240. Restore guarded historical layout, conserve the formatted program and reproduce the complete diff against the restored R1238 Worker source; update current recipe/book/canonical usage.
- Limits: Source/format/archive mechanics only; no Rust compilation, test execution, new RED/GREEN result or full historical checkpoint. Current Worker source unchanged. Original failure/focused causal repair/deferred full3.6 remain distinct. Old patch stays unchanged until .6.2; no publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — one own archive commit is R1238 at7d8e28c2e4266045c8abfa04de2f696b38bad9a4, restored Worker blobf7c6ced48d5ad528447bfb9910062ea82896c466. The original inserted146-line/6478B program SHA25671c25e77e5e4545a105ad2b5d64e29a103f0d7fdb6ca18be73ae339b478944c2 exists promoted/formatted at R1240 ba771342f85882c8149d91d2ad8a50a45eecbd63 before a separate legacy-ingress control. Initial analysis selected that adjacent test too; complete formatted diff identifies the extraction boundary error, then narrower two-test extraction produces identical Rust formatting. No product/native failure inferred.
- [x] **FIX / ADDRESSED** — recipe reads only named authored Worker sources, selects unique original boundaries, compacts reviewed statements/restores one original blank line and verifies the full146-line program pin. Original/promoted program formatting commands both must exit0 with identical nonempty stdout. Insert only that program at the unique original anchor, render one complete source diff and require original7136B/SHA256ef530e1835709ea97e30cbab183a68d83eed521d31d3af089c341ec2909e7ba4. Six complete Git states and six unchanged producer fingerprints gate qualification; fresh patch/receipt only, failures retained unqualified. Early prototype guards refused a current-format assumption about historical assertion wrapping and an unnecessary trailing-line assumption; direct original/source comparison corrected both, preserving failed receipts ignored and never qualifying them.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_retry_clock_regression_recipe.py returns native0, unittest6 OK: actual program/source conservation, original helper/two nonignored tests/146lines, exact diff/two formatter exits0/identical output/six Git states; missing/duplicate/changed/layout source refusals; corrupted formatted copy cannot qualify parser0; failed mechanics retains unqualified receipt/patch; actual imported owned-module closure plus source-review dependency mutation refusal after successful mechanics; JSON command and three usage2 cases. No implementation edit follows.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical recipe with old patch physically absent returns0; saved cold.json equals JSON stdout and cold.patch equals all independent HEAD-verified7136 bytes, both formatter statuses0, six Git states0, complete program/source identities and six producers verify. Current Worker file byte-identical; patch restored/verified in finally. Native command/exit/streams/receipt/original witness remain ignored at target/retry-clock-source-cold-3um06pfm/. Successful prototype: target/retry-clock-migration-1yudmhg5/. No test execution.
- [x] **LOCKSTEP / CUSTODY** — node-journal book/checkpoint method/canonical causal-retry decision distinguish historical source from original RED, promoted controls and pending full qualification; clarify original cause in past tense. Tree/index/MEMORY advance to .6.2. Generated outputs stay ignored/same-volume, own jobs consumed. Complete staged review/artifact/hooks/brief-clear boundary precedes final patch removal.
- Commit: REASONBRAID-POLICY-0064 (leaf GENERATED-ARTIFACTS.3.2.3.6.1).


## Change record — GENERATED-ARTIFACTS.3.2.3.6.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0065 | Remove the final generated retry-clock patch
- Behavior: Remove/ignore the7136-byte retry-clock regression diff after authored-source recipe qualification. Close the patch migration family with original test sources/generators preserved; current recipe usage replaces stored-patch retrieval.
- Limits: Source/format/archive mechanics only; no Rust compilation/regression test/new native outcome/full checkpoint. Original R1238 RED, R1240 focused repair and deferred full qualification remain distinct. Old history blobs still need .4 audit/repair; published rewrites require explicit coordination and publication stays held. Expected JSON/other-format classification remains .3.2.4/.3.2.5, historical native restoration .4.1, not claimed complete here.
- Documentation: current
- [x] **FIX / ADDRESSED** — before removal, independent complete archive bytes equal HEAD and known7136/SHA256ef530e1835709ea97e30cbab183a68d83eed521d31d3af089c341ec2909e7ba4. Keep local witness ignored, remove generated framing and add exact ignore rule. Committed recipe recovers the exact original146-line program from authored R1240; no authored test source or oracle is removed. Book/canonical/checkpoint method now record removal/current command and preserve historical/native limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual canonical retry_clock_regression_recipe.py with permanent archive absence returns0. Saved regenerated.json equals JSON stdout and regenerated.patch equals every original7136 byte. Both formatting commands0/identical program output, six complete public Git states0 and six unchanged producers verify; current Worker source remains byte-identical. No implementation changes here or Rust test execution; source controls remain in .6.1.
- [x] **CUSTODY / LOCKSTEP** — native command/status/streams/receipt/original witness stay ignored at target/retry-clock-archive-removal-mll8596i/. Review complete staged deletion/ignore rule and confirm no tracked .patch/.diff remains before complete-index artifact check/normal hooks. Retry child .3.2.3.6 and patch parent .3.2.3 close; tree/index/MEMORY advance to producer-backed expected JSON classification .3.2.4. All own jobs consumed; brief-clear/clean boundary required before next leaf. No source-only policy completion or history-clean claim.
- Commit: REASONBRAID-POLICY-0065 (leaf GENERATED-ARTIFACTS.3.2.3.6.2).


## Change record — GENERATED-ARTIFACTS.3.2.4.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0066 | Classify authored outcome rules and derived expected populations
- Behavior: Review all ten expected-result JSONs by introducing history, producer code, canonical intent, source population feasibility and required local native inputs. Adopt a per-file authored-rule/derived-membership disposition and explicit migration order; preserve all JSON bytes until producer/reader closure.
- Limits: Classification/source/input feasibility only, no compiler/PG/provider or new native run/full historical requalification. No JSON untracking, writer invocation, old-bank mutation or generated catalog relabelling. Four flat maps serialize byte-exact under global sorting; three baselines need their independently checked prior-then-new ordering, to be implemented under .4.4.1. Original native/history/full-verification limits remain owned; publication held.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — each of ten tracked files has exactly one introducing commit/no later content change. Inspect introducing/current writers and canonical records: actual adjudication/prune-window writers serialize94/PG136/library298 outputs beneath docs; baseline composer derives84; adjacent260 plan retains prior raw/source fingerprints; plain/duplicate canonical records call their maps frozen native populations. Reader-input use does not establish authored membership. Preserve explicit expected-failure/all-pass/new-unit rules and original test assertions rather than treating catalogs as source.
- [x] **FIX / ADDRESSED** — canonical decision provides all ten dispositions and owners. Source probe uses named own Git/fixture overlays, existing comment/string mask and registered test functions to reproduce membership/outcomes for all seven flat maps without old catalogs as producer inputs, preserving seven explicit negative judgments. Four sorted outputs are byte-exact; three differences are ordering only, confirmed as sorted prior names then sorted experiment names with exact JSON roundtrip. Immediate prerequisite .4.4.1 owns the source recipe, then P1 .4.2/.4.3 actual writer/readers, .4.4.2 adjacent inputs/readers and .4.4.3 remaining flat consumers/removal. Generated names are not relabelled or renamed as authored inputs.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual source feasibility returns0 for73/80/87/94/77/84/19 names and all seven outcome judgments. Input check returns0: library297 unique raw outcomes/full24667B pin plus declared unit equals298; adjudication91 minus four baseline cases equals exact prior87; all nine adjacent logs pass full pins/existing attributed multiline reader, and DOC0301 source pins/attributes supply12/28 names, total260/eleven suites. An initial one-line analysis regex missed two node-enrollment tests with intervening logs; inspect full raw and maintained framed parser, then correct the probe. No product discrepancy or reader relaxation. The final canonical classification check returns0 for ten unique reviewed rows, unchanged complete JSON identities, all source/order/native-input feasibility facts. No new test suite for this documentation/classification-only leaf.
- [x] **CUSTODY / LOCKSTEP** — ignored reports at target/expected-json-classification-2tdus2u4/ include inventory/introduction source mentions, source-membership feasibility, historical-ordering, available-native-inputs and classification-check.json. All native inputs are existing local data; none newly executed. Canonical policy links the decision; book explains authored judgments versus derived catalogs and pending repair. Tree/index/MEMORY advance to .4.4.1. Complete staged review/artifact/hooks/brief-clear boundary precedes production recipe edits. No bulk proof output is staged.
- [x] **ROUTING / REPAIR** — first normal commit hook rejects the missing new decision entry under MEMORY-ARCH and ROUTE-CONTROL. Add its authored INDEX row and rerun the normal workflow without bypass. The existing retry-window index row also incorrectly says code pending; canonical status/recorded R1240 implementation show implemented/focused controls with full verification pending. Correct that inherited documentation defect in the same routing repair, retaining all qualification limits.
- Commit: REASONBRAID-POLICY-0066 (leaf GENERATED-ARTIFACTS.3.2.4.1).


## Change record — GENERATED-ARTIFACTS.3.2.4.4.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0067 | Regenerate seven expected registries from authored source and outcome rules
- Behavior: Implement a bounded source population/registry generator for seven historical profiles, preserving seven explicit original failure judgments, all-pass repair rules and exact historical serialization. Add immutable checked target outputs/paired source receipts and independent source/data/readback authentication.
- Limits: Source/rule/custody only; native_qualification:false. No old catalog or raw native producer input, compilation, test listing/execution, PG/provider or fresh runtime qualification. All ten original JSONs remain tracked/unchanged until writer/reader closure. P1 .4.2/.4.3 and remaining .4.4.2/.4.4.3 migrations remain pending. No publication/history rewrite.
- Documentation: current
- [x] **REPRODUCE / ROOT CAUSE** — classification's source feasibility has seven flat maps with derived member catalogs and authored outcome rules. Implement those declarations without reading an old JSON catalog from disk or Git. Four repair maps need global sorting; three baselines require sorted prior names followed by sorted original fixture names. The first bounded prototype refuses a legitimate registered owned src/authority/transaction.rs because its allowed root was too narrow; widen only to the owned server crate, keeping GitSources regular-source/submodule boundaries and the failed receipt unqualified. Current exact profile passes validate the correction.
- [x] **FIX / ADDRESSED** — expected_registry_sources.py reads unique named own Git sources and original duplicate/prune/window fixture overlays, masks comment/string contents and enumerates unconditional nonignored module-level tests/registered external modules. Reject unsupported inline/conditional/nested/cyclic/ambiguous shapes and escaping paths. Explicit path semantics are checked against the official Rust Reference; nested implicit lookup beneath path-loaded modules refuses pending review. Enforce complete source/overlay provenance, count/failure declarations, exact historical output pins and thirteen unchanged current producers. Fresh JSON plus canonical paired receipt records native_qualification:false; failures remain unqualified. Verified readback independently recomputes source/rules and authenticates data/profile/provenance/producer/paired-file identities, refusing stale, changed, linked or fabricated custody.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_expected_registry_sources.py returns native0, unittest8 OK in11.270s after final invalid-type refusal correction: all seven real profiles/counts/exact pins/prior-then-new order/seven failure judgments; real attributes versus masked strings/comments, owned src path and ordinary nested modules; invalid source/profile types and duplicate/cfg/ignore/inline/nested/escape/cycle/missing/ambiguous/raw-identifier/balance refusals; strict profile/version/provenance/producer/entry/link fields; no-overwrite and both data/paired-file tampering; missing authored revision retains failure before output; actual loaded own-module closure and late source-review dependency mutation cannot qualify emitted data; matching JSON command/usage2 and non-target1. No implementation edit follows.
- [x] **ACTUAL CLI / CUSTODY** — independently verify every old JSON byte against HEAD and known historical pin, retain ignored witnesses, then remove all seven old paths together. Actual canonical CLI for each profile returns0:73/80/87/94/77/84/19 names, total514. Every generated JSON equals its complete original, paired receipt equals JSON stdout, independent verified readback and all thirteen producer identities pass, native_qualification remains false. All originals restored byte-exact in finally. Native commands/statuses/streams/receipts/witnesses: target/expected-registry-cold-s78962a7/native.json. Successful bounded prototype target/expected-registry-foundation-ni5aaek3/ precedes final paired-receipt refinement; only final controls/CLI qualify that final source. No old catalog is a producer input.
- [x] **LOCKSTEP / CUSTODY** — canonical decision/book now expose the source API and exact source/native/custody limits; tree/index/MEMORY advance to P1 .4.2. Generated data, receipts and witnesses stay ignored/same-volume, own children consumed. Complete staged review/artifact/hooks/brief-clear boundary precedes consumer migration.
- Commit: REASONBRAID-POLICY-0067 (leaf GENERATED-ARTIFACTS.3.2.4.4.1).


## Change record — GENERATED-ARTIFACTS.3.2.4.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0068 | Migrate adjudication registry writer and retained-state controls
- Behavior: Move the actual fixture writer's94-name output to a fresh source-derived target registry/paired receipt. Full fixture preparation retains original source/native prerequisites and independently compares populations. Default controls authenticate the pair; an explicit retained-controls mode uses named fixture source and original states without changing current Rust or old proof banks.
- Limits: Registry/source/custody and retained-state synthetic controls only; native_qualification:false. No current repaired Rust/PG execution, full historical preparation/seal or native requalification. The original catalog remains byte-identical while PG migration .2.2 and removal .2.3 follow. Other JSON families, historical retrieval and publication holds remain owned.
- Documentation: current
- [x] **ROOT CAUSE** — the original fixture writer serializes the derived94-name population directly beneath docs, and the synthetic controls read that fixed source path without a producer-backed source receipt. This directly violates source-only storage despite the preserved authored outcome rules. Classification .4.1 and source foundation .4.4.1 establish the migration inputs; this leaf closes writer/controls while leaving the distinct PG contract/removal explicitly owned.
- [x] **FIX / ADDRESSED** — split actual closure into writer/controls, PG custody and removal before code edits. Fixture --expected-only invokes the reviewed source producer/checked readback; full writer preserves exact prune/lexer/main inputs, qualified original prefix/prior87 and seven candidate declarations, verifies equality and records target custody. Existing fixture/registry/generation outputs refuse before source mutation. Controls preserve all original predicates while receiving authenticated expected values, fixture and retained bytes. Default uses current fixture/full-writer receipt; --retained-controls uses named R0759 source and a fresh checked pair. Fingerprint18 current source/reader dependencies plus retained report and fixture; verify source/input/pair stability before qualification. Missing/linked retained inputs, changed custody and existing proof directories refuse; failure reports remain unqualified.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_adjudication_registry_controls.py returns native0, unittest7 OK in8.523s: actual bounded writer/exact94/full output pin, no-overwrite; default full-writer source guard; usage2/non-target1; default consumer rejects changed data/paired receipt/producers before state exercises; retained wrapper uses real named fixture and immutable old-directory guard; late source/retained changes retain failed evidence; missing/linked native input and linked proof refuse. Wrapped state exercises in custody unit controls are explicit test doubles; actual semantics are covered by the separate retained-state command below.
- [x] **ACTUAL CONSUMER / CUSTODY** — final-source cold run at target/adjudication-registry-cold-kjymxr79/ independently compares the original7207 bytes with HEAD/full known pin, removes the old catalog temporarily, then consumes actual canonical --expected-only and --retained-controls exits0 with full streams. Exact original output, matching saved/JSON control report,18 producers, four retained rows, three synthetic Shared positives,19 state and ten framing faults,94-name positive and both unsafe desired-lifetime refusals pass. The original catalog is restored byte-exact; current module/main and three selected old fixture/control/original reports remain full-hash identical. No native predicate or repaired outcome is weakened or invented. An earlier cold pass precedes the final regular-input guard; final-source rerun supersedes it.
- [x] **LOCKSTEP** — update current method/book/canonical guidance with both commands, prerequisites, custody and native limits. Source recipe controls also passed before the final missing/linked-input addition (six tests); final seven controls above supersede that run. Tree/index/MEMORY advance only to PG .2.2. Full staged review, complete-index artifact check, normal hooks and brief-clear/clean boundary precede the next leaf. Generated receipts/raw reports remain ignored on the repository volume.
- [x] **ACCEPTANCE RECORD REPAIR** — first normal hook returns1 solely for the missing CAUSE family; its selected seven-control module passes fresh in7.81s. Literal CAUSE still refuses in the second hook (selected controls pass in7.91s). Inspect .doctrine/acceptance_labels.txt and scripts/check_task_acceptance.sh: the actual cause-family regex accepts ROOT CAUSE/REPRODUCE, not literal CAUSE. Correct only the record lead-in, retain both failed results, check staged acceptance directly and retry normal hooks without bypass or implementation changes.
- Commit: REASONBRAID-POLICY-0068 (leaf GENERATED-ARTIFACTS.3.2.4.2.1).


## Change record — GENERATED-ARTIFACTS.3.2.4.2.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0069 | Bind adjudication PG to checked source-derived registry custody
- Behavior: Migrate PG seal/runtime/qualification/closure and current producer provenance from the source-tree JSON to the fixture's authenticated target registry pair. Extend the bounded source preflight to reconstruct/check both archive and94-name registry. Preserve exact copied collector source except its single declared input-custody guard.
- Limits: Source/registry/archive custody and copied metadata controls only; native_qualification:false. No actual PG launch, full historical seal/preparation/requalification, Rust execution or new repaired native result. Original catalog remains unchanged until .2.3; original/full source/native/tool prerequisites and historical retrieval .4.1 stay strict. No publication/history rewrite.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — PG seal still reads and pins adjudication_repaired_expected_results.json beneath docs, and copied runtime input verification lacks independent source/paired-registry authentication. Original four-function DOC0305 collector is a strict source contract: changing arbitrary verification/run text would weaken custody. Review current baseline/repair functions, archive bridge and exact original source before replacing only the existing single guard with the combined archive/registry check in the repair; baseline keeps its checked archive guard.
- [x] **FIX / ADDRESSED** — source preflight reconstructs the actual archive and fixture-writer registry, authenticates the exact administrative-effects suite, records18 unchanged producer sources and retains failed outer evidence. Collector contract compares all four full function texts against named DOC0305 with exactly one specific guard substitution for each collector; no whole-function exception. Seal verifies the fixture registry receipt, qualified default controls, exact current fixture/control producers/retained report and strict integer success statuses, then binds both registry files and current sources. Bounded named-source control metadata cannot replace full preparation. Run, seal, qualify and close authenticate exact source provenance/pair/outcomes before their respective native/evidence step. Preserve all other native/source/tool predicates and immutable old banks.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical check_script_controls.py --run test_adjudication_worker_sources.py returns native0, unittest9 OK in19.725s: exact actual collector/source contract; five copied changes refuse, including omitted/duplicated custody call; clean usage/no scoped native dispatch; actual18-source/archive/registry preflight and immutable receipt; failed collector retains qualified inner archive/registry but unqualified outer; seven registry/suite faults refuse through real source reads before PG launch or log creation; data/paired-byte faults refuse; controlled seal-join metadata positive and changed fields/failed generation/boolean statuses/named-fixture faults refuse; qualification/closure refuse missing registry before raw/observer reads; late registry dependency changes cannot qualify. Metadata-only join positives are explicit controlled inputs, not fabricated native evidence. No implementation edit follows this run.
- [x] **ACTUAL CONSUMER / CUSTODY** — final-source actual canonical PG --source-only command returns0 with the old registry absent at target/adjudication-worker-registry-cold-1hocrrsw/. Independently check original7207 bytes against HEAD/full known pin before temporary removal; generated bytes remain exact, saved receipt equals JSON stdout,94 names/18 sources/six native Git archive states and exact four-function collector/one guard pass. Restore original byte-exact. Two selected old input banks, PG qualification/closure reports and current fixture remain hash-identical. Full streams/actual status stay ignored. The earlier cold run precedes final strict success-status controls; final-source rerun supersedes it.
- [x] **CONTROL ROOT CAUSE / REPAIR** — first control module returns1 (one failure among eight in16.675s), retained at target/script-controls-failures/failure-2c9tkcsx/. Its global Popen mock intercepts source Git and causes an unrelated unpacking ValueError; assert_not_called exposes this rather than qualifying the wrong refusal. Change the test guard to delegate real source commands and reject only the exact public PG launch. Corrected eight controls pass in19.043s, then added post-native joins and strict status controls yield the final nine above. No product/native predicate is relaxed.
- [x] **LOCKSTEP** — current book/method/canonical records explain source/registry preflight, the two exact collector substitutions, full-preparation joins, all native consumers and historical limits. Tree/index/MEMORY advance to removal .2.3. Complete staged diff/acceptance/index artifact review and normal commit hooks precede brief-clear/clean boundary. No generated registry/report/raw is staged; all local outputs remain ignored on the repository volume.
- Commit: REASONBRAID-POLICY-0069 (leaf GENERATED-ARTIFACTS.3.2.4.2.2).


## Change record — GENERATED-ARTIFACTS.3.2.4.2.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0070 | Remove the derived adjudication registry after consumer closure
- Behavior: Remove/ignore the generated7207-byte adjudication catalog after source-driven writer/controls/PG migration. Preserve authored outcome/source rules and fixture assertions; regenerate exact registry bytes only into checked target custody.
- Limits: Source/custody and retained-state synthetic checks only; no repaired Rust/PG execution, full historical bank restoration/native requalification or full checkpoint. Nine other classified JSON catalogs remain under their scheduled owners. Old blobs still need .4 review/repair; published rewriting requires explicit coordination and publication stays held.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — after .2.1/.2.2 consumer migration, owned docs/scripts search finds the old filename only in historical records and the source profile's identity metadata, with no maintained code read. The classified membership remains a generated output despite its former reader-input role. Independently compare original bytes with HEAD and known7207/SHA2566fcb0444abea22e4c267f84030ba34897dccb2193310ddfc32ff3f6fafa2724a before removal; preserve an ignored witness.
- [x] **FIX / ADDRESSED** — remove the catalog from index/worktree and add its exact ignore destination. All maintained generators write checked target pairs; authored all-pass rules, named own Rust sources and original fixture assertions remain. Parent .3.2.4.2 closes; no historical native bank is modified or silently requalified.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual canonical fixture --expected-only, controls --retained-controls and PG --source-only all return0 with permanent catalog absence. Exact original registry bytes and matching JSON/saved receipts pass; retained controls retain four original rows, three synthetic positives,19 state/ten framing faults,94-name positive and both unsafe desired-lifetime refusals. PG preflight has94 names,18 producers,six archive states and the exact copied collector/one guard. Seven selected old banks/reports/current Rust files remain full-hash identical. git ls-files confirms absence and git check-ignore --no-index returns0. No implementation changed here; nine PG/seven writer-control controls remain the preceding committed focused validation, rather than rerunning an unchanged bank.
- [x] **CUSTODY / LOCKSTEP** — full native commands/statuses/streams/receipts/original witness remain ignored at target/adjudication-registry-removal-l_2ze9n7/. Initial scripted/direct git rm cannot create .git/index.lock in the sandbox (actual permission refusal preserved), so perform the same authorized removal through reviewed escalation; actual exit0 is consumed. No automatic approval rejection or workaround occurs. Current book/method/canonical decision reflect permanent absence and historical limits. Tree/index/MEMORY advance to P1 prune-window .3.2.4.3, whose old writer must not run beneath docs. Complete staged deletion/ignore review, artifact/normal hook checks and brief-clear/clean boundary precede the next leaf.
- Commit: REASONBRAID-POLICY-0070 (leaf GENERATED-ARTIFACTS.3.2.4.2.3).


## Change record — GENERATED-ARTIFACTS.3.2.4.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0071 | Regenerate prune-window PG and library expectations from source and retained raw
- Behavior: Implement independent pg/library expectation profiles with exact original output identities, source/native-input provenance, immutable target JSON/paired receipts and checked readback. Migrate the actual prepare expected writer and add bounded --expected-only output with a qualified outer receipt only after both profiles pass.
- Limits: Expectation source/custody and authenticated retained native-input parsing only; native_qualification:false. Library requires the declared old raw; missing history is not reconstructed or treated as success. No compilation, native listing/new Rust/PG result/full historical freeze/seal. Both old catalogs remain tracked until prune-window and adjudication consumers .3.2/.3.3 close; .3.4 owns removal. Historical retrieval .4.1/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — actual expected writer serializes beneath docs and reads three old generated Git catalogs plus a derived prior library record. Full inspection also finds the library catalog feeds adjudication_repair_rust controls/seal; its three gate functions and whole prior-controller source have strict copied-source contracts. Split the actual writer/producer, prune-window consumers, adjudication Rust bridge and output removal before edits. Feasibility at target/prune-window-expected-feasibility-2y3cp2rw/ independently reproduces PG10520/SHA256b4f9e66a9f4ed5d5bf527e5e0d4f115d85a07efcfe676ae7ca318d4018fd6b85 and library24668/SHA25603edf9a9fd0f9c6ca378bf884a3b41fe15f5e1873143f7839632dd806067e747 from real own source/order and fully pinned retained raw.
- [x] **FIX / ADDRESSED** — PG profile uses named R0758 source membership plus original-window/prune source recipes, preserving21/28/87 suite order, prior-then-original-then-two-extra inbox order and sorted work/effects. Library authenticates the exact regular same-volume24667-byte prior raw/full SHA before parsing297 unique framed outcomes (293 pass/four ignored), verifies the exact declared range-edge source module/test and appends its expected pass. No old catalog/derived prior record is read from disk/Git. Exact full output pins guard historical serialization. Eighteen current producer sources, complete named source/provenance and retained input identities bind fresh paired receipts; readback recomputes all rules/input identities and authenticates data and canonical paired bytes. Current writer emits a fresh target pair per profile plus outer receipt; partial inner success cannot qualify its outer result. Archive-only capture uses lazy loading to preserve its independent dependency closure. Default expected writes only under target.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical check_script_controls.py --run test_prune_window_expected_sources.py returns native0, unittest9 OK in43.673s: actual source PG21/28/87/order/full pin with only Rust Git reads; controlled297-row framed parser positive and membership/duplicate/new-unit/summary/warning refusals; range module/test/mask/ignore/extra declarations; missing/changed/linked retained raw leaves no data/unqualified receipt; strict schema/type/profile/source/native/producer/output/pair and no-overwrite faults; missing revision and late reader/archive dependency changes; actual writer preserves qualified PG but fails outer/library on missing native input; loaded own-module closure; JSON/usage2/non-target1 and bounded dispatch. Synthetic parser fixtures are explicitly not original-native evidence. Existing test_prune_window_capture.py also returns native0, unittest6 OK in0.799s after final code, preserving archive/module/capture/history/usage contracts. No implementation edit follows these runs.
- [x] **ACTUAL WRITER / CUSTODY** — final-source actual canonical prepare --expected-only returns0 at target/prune-window-expectation-cold-b0wn60y6/. Independently compare five old catalogs against HEAD and preserve witnesses, then temporarily remove them plus the ignored derived prior library record together (six absent inputs). Both generated outputs equal every original byte; inner paired receipts and outer JSON stdout/saved receipt match,18 producer identities/native_qualification:false pass. Six selected old banks/final report/native raw/current Rust files remain full-hash identical; all six removed inputs restore byte-exact in finally. Actual status/full streams/receipts stay ignored on the repository volume. Neither catalog is removed in this leaf.
- [x] **DEPENDENCY / DOCUMENTATION REPAIR** — initial prototype target/prune-window-expectation-prototype-3y3f4v1_/ reproduces both maps with16 recorded sources, before import-closure signoff. Reviewing the actual writer shows its loaded archive source; add it and its declared checkpoint dependency, then prove the actual loaded source/writer graph fits the final18-source bank and late archive mutation cannot qualify output. Final controls/cold run supersede the initial prototype. Current book/canonical also contain three stale archive-lifecycle clauses; existing completed removal records and empty git ls-files for both archive paths establish their disposition. Correct those encountered clauses without promoting full historical replay.
- [x] **LOCKSTEP** — book/method/classification/canonical records document independent profiles, exact retained-input requirement, immutable custody/partial failure, no new native outcome and remaining cross-family consumers. Tree/index/MEMORY advance to prune-window consumers .3.2 with explicit copied-controller/retry contracts; no full verification campaign. Complete staged review/acceptance/index artifact check/normal hooks and brief-clear/clean boundary precede the next leaf. Generated data, raw and receipts stay ignored and same-volume.
- Commit: REASONBRAID-POLICY-0071 (leaf GENERATED-ARTIFACTS.3.2.4.3.1).


## Change record — GENERATED-ARTIFACTS.3.2.4.3.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0072 | Bind checked prune-window expectation custody into seal and qualifier
- Behavior: Run the actual writer plus original-window source producer into checked combined custody; migrate seal/qualifier/provenance to PG136/library298/original19 target metadata. Authenticate21 current producers and30 bound expectation-related files, exact suite membership and every receipt layer. Add actual bounded --expectations-only consumer modes.
- Limits: Expectation subset/source/authenticated retained-input custody only; native_qualification:false. No full historical freeze/seal/input bank, compilation, native listing or new Rust/PG result. PG collector launch/retry guards remain .3.2.2; shared Rust entry-point/copied-adjudication bridge remain coupled in .3.3 and neither Rust gate source is changed here. Both repair catalogs and original-window catalog remain tracked until their separate closure owners. Historical replay .4.1/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — after writer migration, seal still reads three stored expectation catalogs and qualifier independently reads fixed library/original maps. Full dependency inspection also finds adjudication's whole-source/three-function shared Rust contract, so split custody/seal/qualifier from PG collector/retry and move the shared Rust launch guard with its coupled bridge. No transient break of the currently exact copied-controller source is introduced.
- [x] **FIX / ADDRESSED** — prune_window_expectation_custody.py authenticates qualified writer metadata, both exact repaired maps, original19/three required failures, saved outer/paired receipts, complete producer/source/native-input identities and exact expected_suites binding. It runs real producers in fresh same-volume target storage and exposes the30-file provenance bank. Failure stays unqualified even after inner success. Full seal preserves source519/candidate520/history21/capture prerequisites, refuses existing native banks before new generation and binds the current checked custody instead of old catalogs. Qualifier uses checked library/original values while retaining source/native/tool/raw/calendar/state/codec/completion predicates. Bounded actual prepare/qualifier modes launch no native gate and require honest retained raw availability.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_window_expectation_custody.py returns native0, unittest9 OK in92.586s: controlled metadata positives with real source PG136/original19 and an explicitly synthetic297-row prior fixture,21 sources/30 complete pins; strict schema/type/scope/source/writer/original faults; missing/wrong/truncated bank suites; data and all receipt layers/no-overwrite; missing retained input preserves qualified PG but unqualified writer/custody; late qualifier producer drift leaves inner positives unqualified outside; existing native bank refuses before any producer; native PG/Rust-only qualifier refuses absent custody before readbacks; actual loaded own-module graph; scoped dispatch/usage2. Synthetic metadata controls never claim historical native evidence. No implementation edit follows.
- [x] **PREDICATE / COPY CONTRACT** — the same controls compare complete completion-function source to named R0758 byte-for-byte, and Rust predicate AST/body to that source after exactly one fixed-path expected-JSON assignment is removed; its only added argument receives the checked value. Adjudication's actual copied_functions() still returns main/pin/verify against its exact whole prior controller source, and the unchanged calendar control returns48. Original state/codec/completion fault bodies remain; no whole-function exception or predicate relaxation.
- [x] **ACTUAL CONSUMERS / CUSTODY** — both canonical prepare/qualifier --expectations-only commands return0 using the real declared raw at target/prune-window-custody-cold-rgcs4rci/. Independently compare five original catalogs to HEAD and preserve witnesses; temporarily remove all five plus the ignored derived prior library record. Each mode reproduces all three original JSON byte streams, matches JSON stdout/saved receipt, verifies21 producers/30 bound files and records native_qualification:false. Six selected old banks/final report/retained raw/current Rust files remain hash-identical; every removed input restores byte-exact in finally. Full streams/actual exits remain ignored. Prototype target/prune-window-custody-prototype-kq_hi30f/ establishes the same21/30/136/298/19 joins before final controls; it is not a native bank.
- [x] **LOCKSTEP** — book/method/canonical/classification records document the actual consumer modes, retained input requirement, receipt layering/exact suite guard, old-bank protection, unchanged predicates/copy contract and pending launch/shared-consumer/removal work. Tree/index/MEMORY advance to PG collector/retry .3.2.2, with shared Rust source explicitly deferred to its coupled .3.3 leaf. Complete staged review/acceptance/index artifact check/normal hooks and brief-clear/clean boundary precede the next leaf. Generated reports/raw/fixtures stay ignored and same-volume.
- Commit: REASONBRAID-POLICY-0072 (leaf GENERATED-ARTIFACTS.3.2.4.3.2.1).


## Change record — GENERATED-ARTIFACTS.3.2.4.3.2.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0073 | Guard prune-window PG launch and retry with checked expectation custody
- Behavior: Make collector import safe, preserve its complete original native body in run(), and validate expectations immediately after bank loading before environment/run setup. Add bounded collector/retry preflights and authenticate identical expectation custody across retry. Version2 receipts additionally check the original collector source and bind24 producer sources/33 files.
- Limits: Source/metadata/retained-input preflight and copied controls only; native_qualification:false. No PG/Cargo launch, process signal, current native retry/full historical lifecycle or complete Rust/PG qualification. Shared Rust gate source remains unchanged for its coupled adjudication bridge .3.3; catalogs remain tracked until .3.4. Historical restoration .4.1/publication holds remain. Python3.11 grammar/older-field controls are not a3.11 runtime execution.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — old collector loads a native bank and enters its observer at module import, and launch/retry lack independent source/receipt suite authentication. Refactor only that import boundary, add the checked guard before environment/setup, and preserve every original native statement. Retry originally compares the expected suite map without binding its new source receipt; include that identity and authenticate both banks before lifecycle reads.
- [x] **FIX / ADDRESSED** — version2 custody compares the collector with named R0758: exact pin/save function source, all18 native statements as a complete AST, exactly one post-bank-load guard, terminal raise-to-return bridge, fixed function signatures, unique definitions and import-safe module structure. There is no whole-function/body exception. Source contract metadata is rechecked inside custody verification. Collector main exposes --expectations-only or its guarded native run; retry exposes the same bounded mode, verifies both banks and adds only expected_source to its original equality fields. Full interrupted-exit130/group/source/retained/inverse checks stay strict. Expand current source closure to24 and bound provenance to33 files; old metadata cannot bypass version/source/custody checks.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical check_script_controls.py --run test_prune_window_collector_custody.py returns native0, unittest6 OK in24.445s: actual18-statement source/one guard and import without native reads/Popen; nine copied source changes plus syntax refuse (missing/duplicated/moved guard, native wait/provenance/helper/signature changes, module execution and duplicate function);3.11 grammar with newer AST field removed; four bad native-bank expectation cases and altered data refuse before setup/PG; retry rejects missing custody before lifecycle and changed receipt at its added identity field; exact original retry check AST after removing only that field; bounded dispatch explicitly cannot call native run, usage2/non-target1. Actual Git source commands remain real while only public PG launch is guarded in tests. Updated test_prune_window_expectation_custody.py also returns native0, unittest9 OK in92.152s on version2/24/33, preserving its prior predicates/copy checks. Explicit controlled metadata fixtures are reused; no historical native success is fabricated. No implementation edit follows.
- [x] **ACTUAL CONSUMERS / CUSTODY** — canonical collector/retry --expectations-only commands both return0 with real retained input at target/prune-window-collector-cold-bwouuvq_/. Independently compare five catalogs with HEAD, preserve witnesses and temporarily remove all five plus the ignored derived prior-library record. Both outputs reproduce PG136/library298/original19 byte-for-byte, JSON stdout matches saved version2 receipt, original collector18/guard1,24 producers and33 bound files verify, native_qualification remains false. Seven selected old banks/final report/raw/current Rust/shared Rust gate files remain full-hash identical; all six absent inputs restore exact in finally. Actual statuses/full streams remain ignored. Prototype target/prune-window-collector-prototype-o0nkd1bn/ precedes final compatibility/unique-definition refinements; final controls/cold run qualify the final source.
- [x] **COMPATIBILITY / REPAIR** — README.md requires Python3.11+. Initial new checker directly reads FunctionDef.type_params; the primary Python AST reference identifies it as a3.12 addition (https://docs.python.org/3.12/library/ast.html#ast.FunctionDef). Use absent-field-safe getattr and a3.11 grammar/older-field control. The initial function-name dictionary could hide duplicates; explicitly reject duplicate definitions and exercise that fault. Both are repaired before commit; no real3.11 execution is claimed.
- [x] **LOCKSTEP** — book/method/canonical/classification now describe four actual bounded preflights, version2 collector source checks,24/33 custody, import safety, pre-run refusal and unchanged historical retry requirements. Tree/index/MEMORY advance to coupled shared Rust/adjudication .3.3 and close prune-window consumer parent .3.2. Complete staged review/acceptance/index artifact check/normal hooks and brief-clear/clean boundary precede the next leaf. Generated fixtures/raw/receipts stay ignored on the repository volume; no bulk evidence is staged.
- Commit: REASONBRAID-POLICY-0073 (leaf GENERATED-ARTIFACTS.3.2.4.3.2.2).

## Change record — GENERATED-ARTIFACTS.3.2.4.3.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0074 | Authenticate unchanged shared Rust source and checked library custody
- Behavior: Add a standalone source/library foundation, preserving both controllers and their entry points. Check the complete prior controller against named DOC0305 source, all three exact copied functions, fresh library data/paired custody, complete current producer inputs and retained raw.
- Limits: Source and retained-input mechanics only; native_qualification:false. No controller invocation, Cargo, native bank preparation, new Rust outcome or full historical replay. Controllers still require atomic consumer/entry migration .3.3.2 before catalog removal .3.4; history/retrieval/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — shared adjudication consumer requires complete unchanged prior-controller bytes plus exact main/pin/verify copies. Changing only one entry would violate that strict contract between commits. Split a useful unchanged-source foundation from the atomic integration before modifying either controller.
- [x] **FIX / ADDRESSED** — source recipe resolves named DOC0305, authenticates entire prior bytes and exactly three unique function texts in both modules, refusing duplicates/missing definitions and parse faults. Generate library through the actual checked producer; strict nine-field version1 outer receipt binds21 source inputs, exact scope, source contract and checked nested library receipt. Verify canonical saved outer bytes, paired data/input custody and declared work path; producer_files binds25 files. Refuse existing outputs and retain unqualified failed receipts, including late changes after inner success. Byte reads preserve line-ending identity. Neither controller is modified.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_rust_gate_expected_sources.py returns native0, unittest5 OK in33.895s. Controls cover complete prior/entry/line-ending changes, all three copied functions, duplicate/missing definitions and syntax; source/schema/scope/work/self/data/paired faults; missing raw/controller and late producer mutation with unqualified outer; actual loaded dependency closure and bounded CLI with only real Git subprocesses, no controller/Cargo, usage2/non-target1. Explicit synthetic prior fixtures test metadata only. Existing copied_functions still passes. No implementation edit follows.
- [x] **ACTUAL CLI / CUSTODY** — actual canonical standalone command returns0 at target/rust-gate-source-cold-x4lm0fc5/ with five HEAD-verified catalogs and the ignored prior derived-library record physically absent. Saved source.json equals JSON stdout, library matches all24668 historical bytes/298 names,21 producers/25 files and unchanged three-function contract verify; native_qualification remains false. Both controllers/two old native banks/retained raw remain unchanged during the command; all six inputs restore exact in finally. After the native tool session closed during context recovery, consume saved actual native.json returncode0 and independently reverify final receipt/data/stdout/source contract and restored catalogs. No missing native status is inferred. Full native streams/witnesses stay ignored on this volume.
- [x] **LOCKSTEP** — tree/index/MEMORY advance to atomic .3.3.2; book and canonical classification explain the bounded command, strict unchanged source and pending consumer integration. Complete staged review/acceptance/index artifact check/normal hooks and brief-clear/clean boundary precede integration. No memory-intensive job, PG, VM, provider or history rewrite; no bulk generated evidence enters Git.
- Commit: REASONBRAID-POLICY-0074 (leaf GENERATED-ARTIFACTS.3.2.4.3.3.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.3.3.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0075 | Integrate checked shared Rust and adjudication library custody atomically
- Behavior: Add only a source-checked outer entry bridge around the unchanged prior controller; migrate adjudication's strict source contract, library controls/seal/provenance and runtime/readback guards together. Shared version2 source custody binds27 sources/31 files and the exact library map. Retained-control mode authenticates five full prior records/logs and all fifteen original falsifiers without a native run.
- Limits: Focused source/retained-input/copied metadata checks only; native_qualification:false. No Cargo, native controller, observer/process sampling, PG, compilation or new Rust/PG/full historical qualification. Old native banks remain immutable and refuse missing new custody; full historical source/build/raw restoration stays .4.1, catalog removal .3.4, full verification .6 and publication/history holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — whole prior-controller identity and three copied function texts couple both consumers. Replace only its exact outer entry and validate the entire preceding source against named DOC0305, while changing adjudication's check in the same leaf. Encountered P1 selector gap: actual contract accepts @altered on copied main and an appended async main; AST source segments omit decorators and filtering only FunctionDef misses overrides. Reproduce both with tools before repair, own them in this leaf and reject decorated/async/class declarations and explicit rebinding/import forms. No native execution was used to expose this.
- [x] **FIX / ADDRESSED** — preserve pin/verify/main texts in both modules and complete check/falsify texts against named R0759. Shared version2 receipt verifies the exact bridge/prefix/functions, checked library pair and current27-source closure; native bank requires the exact298-name map and all31 producer files. Both seals bind this receipt; window entry also joins independent PG/library custody. Adjudication validates separate PG archive/registry custody at sealing and before observer/run, qualification, closure and final reads, retaining all original native/source/environment prerequisites. Existing attempts refuse before new generation. Retained controls authenticate five declared prior full pins, original report/gate/raw agreement, unchanged predicates/fifteen faults with semantic pin refreshes, source producers and fresh saved/copied framing custody. Readback rechecks content and canonical saved receipt. Partial or late failures retain unqualified outer reports even after inner source success. Actual CLI supports bounded preflight/retained controls and clean usage refusals.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical test_rust_gate_expected_sources.py returns native0, unittest5 OK33.033s on version2/27/31: complete source/entry/line-ending, exact functions, duplicate/missing/decorated/async/class/rebinding/import faults, all receipt/data/source layers, partial failure and loaded dependency closure. Canonical test_shared_rust_custody.py returns native0, unittest6 OK66.988s: exact five original gate/predicate function texts; native bank source/map/producer faults before controller, mocked callback dispatch only; window PG/map disagreement refusal; adjudication guard before observer/generic/native reads and independent PG guard; retained fifteen-fault checks, every copied receipt/input mutation, no overwrite, failed/late unqualified reports, actual bounded CLI with real Git only and usage2/non-target1. Synthetic metadata positives are explicit fixtures, never historical native success. Remove one redundant source-text assertion from the control after that run; normal hooks rerun the final selected controls. Directly affected test_prune_window_expectation_custody.py also returns native0, unittest9 OK89.773s, preserving its24/33 custody and qualifier predicates after seal integration. No implementation edit follows.
- [x] **ACTUAL CONSUMERS / CUSTODY** — actual canonical window/adjudication --expectations-only and adjudication --retained-controls all return0 at target/shared-rust-custody-cold-idm8pgcv/. Temporarily remove five HEAD-verified catalogs plus the ignored prior derived-library record. Every saved receipt matches JSON stdout; library bytes equal the full historical24668-byte witness/298 names, shared source27/producer31 verifies, and all fifteen original retained faults refuse. Eight selected controller/current Rust/old bank/raw/control files stay full-pin identical during these commands; all six removed inputs restore exact in finally. Actual command/status/streams and concise verification remain ignored. Scope stays native_qualification:false; no existing bank is amended.
- [x] **LOCKSTEP** — book, both instrument guides, both canonical methods and classification explain the bridge, current custody and refusal modes, five retained input requirements and historical/native limits. Close .3.3 parent; tree/index/MEMORY advance to catalog removal .3.4. Complete staged review/acceptance/index artifact/normal hooks and brief-clear/clean boundary precede removal. All generated fixtures/data/receipts/logs remain ignored on this volume; no other repository or submodule is changed.
- Commit: REASONBRAID-POLICY-0075 (leaf GENERATED-ARTIFACTS.3.2.4.3.3.2).

## Change record — GENERATED-ARTIFACTS.3.2.4.3.4

- Change record: 2026-11-19 | REASONBRAID-POLICY-0076 | Remove derived repair catalogs and canonicalize retained-control receipts
- Behavior: Remove/ignore both prune-window repair catalogs after writer/PG/shared Rust/adjudication custody migration. Keep authored recipes/outcome/input declarations and exact local witnesses; current commands regenerate only under target. Repair encountered retained-control ordering refusal with one sorted-key canonical receipt encoding for save/readback.
- Limits: Focused source/retained-input/custody checks only; native_qualification:false. No Cargo, native controller/observer, new Rust/PG outcome, full historical replay, published history rewrite or publication. Seven original catalogs still need consumer/removal work; old blobs remain in history under .4/.4.1, and full verification .6 is deferred. Old native banks stay immutable.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — both stored catalogs are derived populations/metadata, and every maintained Python read now uses checked target recipes; remaining filename mentions are source-profile metadata. Verify complete bytes against HEAD, retain exact local witnesses, then remove only these two outputs. First permanent-absence run returns0 for all five commands but final verification refuses parsed control stdout: its sorted-key dictionary equals the saved dictionary, while verify_controls hashes insertion order. Actual saved-vs-stdout reproduction proves this serialization cause, not a native discrepancy. Own/fix it here before committing removal; keep initial actual statuses/failure inputs intact.
- [x] **FIX / ADDRESSED** — reviewed git rm removes only the10520-byte PG136 and24668-byte library298 maps; .gitignore declares both retired destinations. Keep all authored source population rules, range-edge pass, prior raw/full pins and four existing ignores; no old JSON Git blob is a producer input. Serialize fresh control receipts and their readback fingerprint with recursive sorted keys, preserving exclusive failure/success receipts and all unchanged gate/predicate functions. Add parsed-stdout and reversed-dictionary regression assertions without relaxing complete saved-byte authentication.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical test_shared_rust_custody.py returns native0, unittest6 OK70.636s. It authenticates the same retained report from saved JSON, parsed sorted stdout and reversed dictionary order; all previous source/bank/pre-observer/native prerequisite,15-fault/semantic-pin, data/source/receipt/input tamper, fresh-output and partial-failure controls remain. No implementation edit follows. Normal hooks rerun their selected affected controls.
- [x] **ACTUAL CONSUMERS / CUSTODY** — final canonical writer --expected-only, qualifier --expectations-only, both Rust --expectations-only and adjudication --retained-controls all return0 at target/prune-window-registry-removal-mxbww3ox/final/. Saved JSON equals stdout, PG136/library298 match both complete original byte witnesses, PG24/33 and shared27/31 custody verify, retained15 faults refuse, and parsed/reordered control dictionaries verify. All eight selected controller/current Rust/old bank/raw/control files stay full-pin identical; both catalogs remain permanently absent. Actual statuses/full streams/concise verification remain ignored. The earlier parent run's commands0 are not claimed as a successful final verification; the corrected fresh run closes it.
- [x] **STAGED REMOVAL / LOCKSTEP** — review every removed line by reconstructing the complete staged deletion and comparing it with HEAD and both witnesses:153/308 lines, exact bytes/full SHA, no additions and deleted regular-file modes. git ls-files confirms both absent and exactly seven expectation catalogs remain; git check-ignore confirms both new destinations. Policy, book, method, guide and classification record removal/commands/historical limits. Close prune-window .3 parent and advance tree/index/MEMORY to adjacent .4.4.2. Complete staged authored review/acceptance/artifact/normal hooks and brief-clear/clean boundary precede the next leaf. Outputs stay ignored on this volume; no external repo or submodule changes.
- Commit: REASONBRAID-POLICY-0076 (leaf GENERATED-ARTIFACTS.3.2.4.3.4).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0077 | Reconstruct adjacent plan from authenticated raw and named sources
- Behavior: Add a standalone source/input producer for the exact eleven-suite/260-name adjacent plan, without reading the stored catalog. Authenticate nine prior raw logs, derive the two added populations from named DOC0301 sources and bind fresh paired canonical target custody. Keep existing consumers unchanged for .2.2 and catalog removal .2.3.
- Limits: Source/retained-input metadata only; native_qualification:false. No Cargo, native test listing, PG, controller/observer, full input bank, new runtime outcome or full historical replay. Requires all nine retained native inputs; missing inputs refuse honestly. Catalog remains tracked until consumer closure; seven original catalogs/history/full verification/publication holds remain separately owned.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — adjacent source-only freezer still copies the stored derived plan; classification already identifies nine raw populations/220 names and two named source populations/40 names. Split foundation, consumer migration and removal before edits. Preserve explicit suite/input selection and all-pass judgments without storing a derived name list. Existing parser attributes verdicts across intervening diagnostic lines; a one-line parser would miss two enrollment cases and is not used.
- [x] **FIX / ADDRESSED** — authenticate full regular same-volume target raw pins before deriving unique sorted names and running the unchanged framed native predicate. Nine suite summaries/names/raw identities plus named DOC0301 inbox12/work28 and complete registered module enumeration reproduce exact historical key/name order and serialized metadata. Record all four named source files, including both support modules. Require complete output size/SHA identity. Strict nine-field paired receipt authenticates scope/native false, current15-producer bank, source/input provenance, exact data and canonical saved receipt; readback recomputes all source/input rules and supports reordered dictionaries. producer_files binds26 files, including nine raw inputs/data/pair. Fresh outputs refuse overwrite; missing/changed/late inputs or producer changes retain unqualified failed receipts even after data exists.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical test_prune_adjacent_expected_sources.py returns native0, unittest6 OK35.244s: actual recipe with explicit synthetic prior metadata fixtures; all260 names/eleven suites/current15 sources/26 files/four named source identities; framed diagnostic positives and nine damaged name/verdict/summary/warning forms; missing/altered/linked raw, wrong named unit/selection/output identity; schema/provenance/data/paired mutations, no overwrite, late producer/raw changes with unqualified output, loaded dependency closure and actual bounded CLI with only real Git subprocesses, usage2/non-target1. Initial test expects only two source files and fails once (target/script-controls-failures/failure-oeecwov8); actual provenance already correctly includes support/mod.rs and cleanup.rs. Correct to the exact four-file set, without changing the producer or weakening a guard. No implementation edit follows.
- [x] **ACTUAL CLI / CUSTODY** — canonical standalone command returns0 at target/prune-adjacent-plan-cold-5x5ufsrt/ with HEAD-verified old catalog physically absent. Fresh data equals every23635 historical byte, saved paired JSON equals stdout and recomputed readback matches all11 suites/260 names;15 sources/26 files/nine retained inputs/four named source files verify and native_qualification stays false. Four existing consumer files and three old native banks/reports stay full-pin unchanged; catalog restores exact in finally. Actual status/streams/witness/concise verification remain ignored. Prototype target/prune-adjacent-plan-prototype-4amtbmi1/ likewise reproduces exact bytes; final cold result uses the same unchanged producer.
- [x] **LOCKSTEP** — book, guide, canonical method and classification expose the standalone command, full input/provenance requirements and retained/native limits. Correct encountered stale classification wording while accurately retaining the existing catalog-copying consumer until .2.2. Tree/index/MEMORY advance to consumer integration; source foundation closes without changing those consumers. Complete staged review/acceptance/index artifact/normal hooks and brief-clear/clean boundary precede the next leaf. No memory-intensive job, external repository/submodule write or publication; all generated artifacts remain ignored on this volume.
- Commit: REASONBRAID-POLICY-0077 (leaf GENERATED-ARTIFACTS.3.2.4.4.2.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.2.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0078 | Migrate adjacent freeze and qualifier to checked plan custody
- Behavior: Run the actual checked recipe from source-only/full freeze; bind exact map, manifest, paired source/input custody and complete provenance. Qualifier authenticates before native readbacks. Preserve the exact original eight observer set explicitly, fixing support-helper prefix discovery. Expose plan-only qualifier preflight without old native banks.
- Limits: Source/archive/retained-input metadata and focused copied controls only; native_qualification:false. No Cargo, PG, native listing/collector/observer, full input bank, new native result or full historical replay. Original native prerequisites remain; old banks refuse missing current custody and stay immutable. Collector/control entry migration .2.2.2 and downstream window/adjudication selectors .2.2.3 precede catalog removal .2.3; history/full verification/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — source-only freezer copies the generated catalog and full freeze trusts its population map without independent source-plan custody. New source helper also matches its native-observer glob: actual inventory is nine files, while the original assertion requires eight. Reproduce that failure without native work, own it as P1 and select the exact original eight explicitly. Split freeze/qualifier from import-executing collector/controls before changes; keep those bodies unchanged here.
- [x] **FIX / ADDRESSED** — source-only generation runs archive reconstruction and plan recipe into fresh ignored data/paired custody, records17 preparation sources and checks stability/qualified inner state before qualifying the outer receipt. Full freeze keeps every original source/archive/native population/closure/eight-fault prerequisite, requires actual populations equal the checked map and binds source receipt/manifest plus34 producer/input files. Explicit observer set equals named DOC0301's original eight; support helper remains separately bound. Qualifier verifies the receipt, exact suite map/manifest descriptor and complete26-file plan custody before native reads and retains its later full input/provenance/manifest checks. Native/focused functions remain exact. New --expectations-only mode runs the actual same producer/guard and requires no old native bank; bounded errors refuse cleanly. Remove the obsolete catalog-copy writer; ORIGINAL_PLAN is filename metadata only.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical test_prune_adjacent_outputs.py returns native0, unittest6 OK63.941s: actual source/archive/plan writer with synthetic prior metadata fixtures, exact17/34 source bank, original8 observer selection vs named DOC0301 and separately bound helper; exact native/focused source texts; independent receipt/map/manifest/producer/provenance/data/link faults; bad custody before native readback and existing-bank refusal before archive/generation; failed plan after qualified archive leaves outer false; actual bounded writer/reader through only real Git subprocesses, loaded dependency closure, usage/conflict2 and non-target1. Strengthen class-fixture cleanup after this run; normal hooks rerun final controls. Changed Python also parses with3.11 grammar; no3.11 runtime execution is claimed. No implementation edit follows.
- [x] **ACTUAL CONSUMERS / CUSTODY** — canonical freezer --source-only and qualifier --expectations-only both return0 at target/prune-adjacent-consumers-cold-ysp7hpb4/ with HEAD-verified catalog physically absent. Saved JSON equals stdout, output matches all23635 original bytes/11 suites/260 names, writer17 sources/full34 producer files/eight original observers verify, six archive Git states return0 and all seven selected unchanged collector/control/population/list/old bank/report files remain full-pin exact. Catalog restores exact in finally. Actual statuses/streams/witness/concise verification stay ignored. Prototype target/prune-adjacent-freeze-prototype-gcpnhzno/ precedes final clean-error handling; final cold run exercises final implementation.
- [x] **DEPENDENCY / LOCKSTEP** — source scan also finds direct disk+old-JSON Git reads in downstream prune_window_confirmation_pg_prepare.py and adjudication_adjacent_prepare.py. Own both first-nine220 selectors/provenance and affected guards under P1 .2.2.3 before removal, without pivoting this slice. Book, guide, canonical method and classification describe the actual commands, new retained-input requirement, explicit observers, current guards and pending collector/downstream closure. Tree/index/MEMORY advance to .2.2.2. Complete staged review/acceptance/index artifact/normal hooks and brief-clear/clean boundary precede that leaf. No other repository/submodule write or memory-intensive job; outputs remain ignored on this volume.
- Commit: REASONBRAID-POLICY-0078 (leaf GENERATED-ARTIFACTS.3.2.4.4.2.2.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.5

- Change record: 2026-11-19 | REASONBRAID-POLICY-0079 | Reject decorated and rebound PG collector helpers
- Behavior: Harden the prune-window collector's source declaration contract before extending that pattern to adjacent entry. Require undecorated original helpers and exactly the original imports plus the reviewed argparse/sys/custody additions. Preserve current collector, original native body, receipt version/counts and native prerequisites.
- Limits: Source-contract validation only; no compiler, PG, native observer, current/historical result requalification or existing bank mutation. Source custody stays24/33/native18 and native_qualification:false. Adjacent entry .4.4.2.2.2 resumes immediately afterward; full verification/history/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — reviewing the old contract for reuse reveals that function source segments omit decorators and module-top validation excludes all imports. Actual collector_contract calls on named R0758/current strings accept both @altered on pin and appended import os as pin, despite changed helper semantics/binding. Reproduce both with tools without changing or executing the collector. Own P1 immediate repair in .3.2.4.5 before adjacent implementation; no dirty task pivot.
- [x] **FIX / ADDRESSED** — compare the complete module import declarations as an exact AST multiset against original imports plus only argparse, sys and the checked custody alias. Unknown, duplicate, removed or rebound imports refuse. Explicitly reject decorators on either original/copied helper before exact source-segment comparison. Retain unique definitions, bounded signatures, all18 original native statements, exactly one post-bank-load guard, terminal return bridge and import-safe module structure. The actual collector file is unchanged; no source/body exception or native prerequisite is weakened.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_prune_window_collector_custody.py returns native0, unittest6 OK24.810s. Add seven copied cases: decorated pin/save, imported pin/save rebinding, duplicate os, missing sys and replaced custody import. All refuse; unchanged actual source still qualifies18 statements/one guard/24 source inputs. Preserve existing body/signature/provenance/guard/import execution faults,3.11 grammar/older-field simulation, pre-setup/PG refusal, retry equality/inverse and bounded dispatch controls. No3.11 runtime or native execution is claimed. No implementation edit follows.
- [x] **LOCKSTEP** — book, instrument guide and canonical method now state declaration/import restrictions alongside the unchanged collector/custody/native limits. MEMORY records the repair and returns to the same pending adjacent collector frontier; tree/index frontier remains correct. Complete staged review/acceptance/index artifact/normal hooks and brief-clear/clean boundary precede that leaf. Generated fixtures/receipts stay ignored on this volume; no other repository/submodule is changed.
- Commit: REASONBRAID-POLICY-0079 (leaf GENERATED-ARTIFACTS.3.2.4.5).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.2.2.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0080 | Guard the exact adjacent collector with checked source-plan custody
- Behavior: Make collector import safe, conserve its complete original native body and helpers, and validate a source/plan receipt before run setup. Fix its entire new command wrapper to a one-call delegation. Freeze and full qualifier bind/verify this same collector source receipt alongside plan custody.
- Limits: Source/archive/retained-input and copied metadata checks only; native_qualification:false. No Cargo, native listing, PG, observer, successful native body execution, full input bank, new outcome or full historical replay. Actual old native banks remain immutable and refuse missing current custody. Retained parser controls .2.2.2.2/downstream selectors .2.2.3 remain before removal; history/full verification/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — collector loads BANK/BEFORE and executes its whole observer at import, without independent checked plan/source custody at launch. Move that boundary behind run/main and authenticate immediately after BANK load. Preserve every original operation rather than copy selected checks. Split collector from retained parser control migration before edits, keeping the latter unchanged. Initial refusal control globally mocks Popen and mistakes required real Git source reads for native launch (target/script-controls-failures/failure-19q1rab6); trace identifies this control fault, not PG execution. Permit real Git and record/refuse every non-Git launch.
- [x] **FIX / ADDRESSED** — new source contract authenticates named DOC0301, exact undecorated save/pin texts, all17 native statements as a complete AST and exactly one post-BANK guard/terminal return bridge. Require original imports plus only custody dependency, bounded signatures, unique definitions/import-safe top level and exact whole main delegation to the checked helper. No original-body or new-main exception exists. Source receipt binds17 producer inputs, source contract, the same checked plan pair, canonical saved receipt and all29 files; failed/late preparation stays false. Native bank must bind identical plan/source receipts and complete producers. Freeze now monitors19 sources/binds36 provenance files, retaining original eight observers; qualifier and collector validate before native readback/BEFORE setup. Original native/focused predicates and all launch/sampling/descriptor/exit/cleanup prerequisites remain.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical test_adjacent_collector_custody.py returns native0, unittest6 OK71.040s: actual source17/native17/guard1/fixed-entry/29-file metadata; import without bank reads or Popen; seventeen copied body/guard/helper/decorator/import/binding/signature/main/top-level/async changes plus syntax refuse;3.11 grammar/older-field simulation; receipt/plan/map/producer/self tamper and cross-pair mismatch; invalid bank refuses before BEFORE, pin calls, output creation or non-Git launch; failed/late preparation stays false; loaded closure and actual scoped CLI only uses real Git, native run mock not called, usage2/non-target1. Updated test_prune_adjacent_outputs.py also returns native0, unittest6 OK92.471s on19/36 while preserving prior archive/plan/observer/native-predicate controls. Explicit synthetic prior metadata fixtures are not native proof. No implementation edit follows.
- [x] **ACTUAL CONSUMERS / CUSTODY** — actual canonical collector --expectations-only, freezer --source-only and qualifier --expectations-only all return0 at target/adjacent-collector-cold-cht_s0ss/ with HEAD-verified catalog physically absent. Saved JSON equals stdout; all23635 original bytes/260 names reproduce. Collector17-source/29-file receipt, exact17 native statements/one guard/fixed main, preparation19/full36 provenance all verify. Eight selected source/control/population/list/preparer/old bank/report files remain full-pin unchanged; original catalog restores exact in finally. Actual statuses/streams/witness/concise verification remain ignored. Prototype target/adjacent-collector-prototype-0ibe1hum/ precedes fixed-main refinement; final cold run uses final implementation. No observer/native body was invoked.
- [x] **LOCKSTEP** — book, guide, canonical method/classification and tree/index/MEMORY now describe import safety, strict whole bridge, source/plan/native distinctions, actual preflights and19/36 preparation. Frontier advances to retained controls, then explicitly owned downstream selectors before removal. Complete staged review/acceptance/index artifact/normal hooks and brief-clear/clean boundary precede the next leaf. No memory-intensive job, other repository/submodule write or publication; outputs remain ignored on this volume.
- Commit: REASONBRAID-POLICY-0080 (leaf GENERATED-ARTIFACTS.3.2.4.4.2.2.2.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.2.2.2.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0081 | Replay adjacent reader controls with checked source and input custody
- Behavior: Make parser controls import safe and expose fresh retained controls from authenticated prior logs and named source populations. Conserve the complete original eight-fault block and native/focused predicates. Full freeze, launch, qualification and final closure require the same full-mode control report, focused prerequisite, plan receipt and complete producer custody.
- Limits: Source/retained-input and copied metadata controls only; native_qualification:false. Two populations are explicitly synthetic. Full-positive controls mock current-source/focused dependencies and native verification; they establish no historical or new native proof. No compiler, native listing, PG, observer or successful collector native body. Old banks/reports stay immutable. Downstream selectors .2.2.3 and catalog removal remain; history/full verification/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — retained controls execute at import and read generated prior_suites.json without checked source-plan producer/input custody. Full native consumers check only a reader fingerprint/eight labels from the old report. Mechanically preserve the complete original five-statement falsifier block, native/focused declarations/source and focused87 prerequisite while moving orchestration behind explicit bounded entry. Source inspection also finds final qualification's stale reader field; bind the new full report to the native bank there before closures/output.
- [x] **FIX / ADDRESSED** — retained/full reports bind16 current sources/28 files, named original falsifier/predicate contracts, paired plan, nine complete raw pins, synthetic populations and all eight labels. Strict schema/scope/source/self/input checks recompute every result; fresh-path refusal precedes focused reads, late/partial failures remain unqualified and import starts no work. Native guards require full mode, original focused87/current population sources, identical plan receipt and complete control/report provenance. Collector source closure becomes18/30; source-only preparation monitors20 sources/binds36 provenance files, full native preparation adds the control report for37. The original17 collector statements, fixed main delegation and eight observers remain.
- [x] **ACTUAL CONSUMERS / CUSTODY** — canonical retained-controls, collector --expectations-only, freezer --source-only and qualifier --expectations-only all return0 at target/adjacent-controls-cold-sfb10rl0/final/ with HEAD-verified catalog physically absent. Saved paired receipts equal stdout; all23635 original bytes/260 names reproduce, all eight original faults refuse and retained-only custody refuses full mode. Control16/28, collector18/30 and preparation20/scoped36 verify; all eight protected files stay full-pin exact and original catalog restores in finally. Initial parent attempt has four actual CLI exits0 but its harness incorrectly compares qualifier data with receipt stdout, then returns1/restores; compare its paired receipt and rerun fresh final successfully. No product guard is relaxed. Prototype target/adjacent-controls-prototype-spqicb5k/ precedes native integration; final cold uses final source.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical test_prune_adjacent_reader_controls.py returns native0, unittest6 OK202.054s: actual retained receipt/eight original faults/16-source/28-file custody, complete falsifier/predicate declarations/alias changes, every schema/scope/source/pair/raw/self mutation, full current-source/focused failures before later reads, qualified-inner/failed-outer and late-source refusal, identical-plan/full-producer joins, controlled final report acceptance and retained/unbound refusal without changing final output, import safety, loaded dependency closure, actual bounded CLI with only real Git, existing old-report preservation, usage2/non-target1. Full-positive dependencies/native verify are explicitly mocked metadata, never native proof. Earlier six reader controls pass152.102s before final-join extension; companion collector six79.363s and freeze six92.278s pass updated18/30 and20/36, retaining original17 AST/eight observers/native predicates. Normal commit hooks rerun affected final-source modules. Initial context-recovery loses success output from three checks; rerun and consume actual results without manufacturing statuses. No implementation edit follows final checks.
- [x] **LOCKSTEP** — book, guide and canonical method/classification now explain retained/full modes, complete custody, same-plan native joins and20/36 scoped versus37 full provenance. Close collector/control parent, advance tree/index/MEMORY to downstream selectors .2.2.3, retaining seven catalogs until consumer closure. Complete staged review/acceptance/index artifact/normal hooks and brief-clear/clean boundary precede the next leaf. Outputs stay ignored on this volume; no other repository/submodule write, memory-intensive work or publication.
- Commit: REASONBRAID-POLICY-0081 (leaf GENERATED-ARTIFACTS.3.2.4.4.2.2.2.2).

## Change record — GENERATED-ARTIFACTS.3.2.4.6

- Change record: 2026-11-19 | REASONBRAID-POLICY-0082 | Require the whole checked-window collector entry delegation
- Behavior: Move scoped/native command dispatch into the checked custody helper and fix the collector's entire main to a one-call delegation. Reject copied no-op/bypass/extra/decorated/changed-signature entry bodies while preserving CLI/result/error behavior and every original native statement.
- Limits: Source/metadata checks only; no compiler, PG, observer, successful native collector, historical/full native qualification or old-bank rewrite. Default dispatch positive mocks the native callback. Source counts/custody version and all original native prerequisites remain; downstream selector migration resumes next. Publication/history/full verification holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — read-only canonical collector_contract call on real named R0758/current strings accepts def main(arguments=None): return 0 and still reports18 conserved native statements. Signatures and native run body are checked, but the new main body is unconstrained and can bypass launch custody. Actual probe exits0 without changing files or executing native work. Own immediate P1 .3.2.4.6 after POL0081's clean commit, before downstream migration.
- [x] **FIX / ADDRESSED** — compare the entire main AST with return expectations.entry(ROOT, run, arguments). The checked helper owns the same argument parsing, scoped preparation, callback return and exception translation. Collector imports now match original declarations plus only custody; argparse/sys move to the helper. Exact original18-statement run body, helpers, pre-environment guard, terminal bridge and import-safe top level remain. Bind entry_delegate in the source receipt;24 source/33 file custody and version2 remain.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_prune_window_collector_custody.py returns native0, unittest6 OK28.473s. Existing native/guard/helper/import/declaration/receipt/negative-launch/retry/usage controls remain; new complete-main no-op, direct-run bypass, extra call, decorator, signature and async override cases refuse. Default dispatch returns the mocked callback's exact7 and starts no preparation/native job. No implementation edit follows.
- [x] **ACTUAL ENTRY / CUSTODY** — canonical collector --expectations-only returns0 at target/window-entry-cold-3ap_a7tj/. Saved receipt equals stdout and current readback verifies all24 sources/33 files,18 native statements/one guard/fixed entry. The same copied no-op now raises the exact entry-delegation refusal. Both removed repair catalogs stay absent and three full-pin old native-bank/report identities remain unchanged. Actual status/streams and concise verification stay ignored on this volume; native_qualification remains false.
- [x] **LOCKSTEP** — book, guide and canonical checked-window method now describe the whole entry contract and sole custody import. Tree/index/MEMORY return to downstream selectors after the required staged review/acceptance/artifact/normal hooks and brief-clear/clean boundary. Explicitly retain window observer correction inverse among downstream dependencies, alongside adjudication scope inverse/independent Rust custody. No other repository/submodule write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0082 (leaf GENERATED-ARTIFACTS.3.2.4.6).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.2.2.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0083 | Bind the shared nine-suite adjacent selection to checked plan custody
- Behavior: Add an import-safe standalone first-nine/220-name selector with fresh canonical target receipt and full source/input/plan-pair custody. Expose a bank verifier for exact selected map and complete provenance. Keep current downstream consumers unchanged for the separately owned coupled integration.
- Limits: Source/input metadata only; native_qualification:false. Explicit synthetic prior-log fixtures establish no new outcome. No old native-bank read by the selector, focused reconsumption, compiler, listing, observer, PG or full historical/native qualification. Existing banks remain immutable; seven catalogs stay tracked until consumer closure/removal. History/full verification/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — window-confirmation and adjudication preparers duplicate the same first-nine suite selection and directly read the derived disk catalog plus its old Git blob. Their original explicit suite order/all-pass220 projection is shared metadata, separate from native outcomes. Split a usable source foundation before coupled preparer/guard/inverse migration; preserve existing consumers in this leaf.
- [x] **FIX / ADDRESSED** — adjacent_selection_source.py projects the checked eleven-suite source/input receipt into the original nine suite/name maps, enforcing order/count/all-pass rules. Bind16 current producer sources/28 files: shared plan pair, nine authenticated raw inputs, helper and canonical self receipt. Strict schema/source/map/self/input checks recompute results; existing paths and links refuse overwrite, partial/late failures remain false. Bank verifier requires identical selected maps and every producer pin. No old JSON blob or old native bank is a producer input.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_adjacent_selection_source.py returns native0, unittest6 OK86.697s: exact9/220 and16/28, both current literal SUITES declarations, reversed/short/extra selection refusals; schema/source/map/value/pair/data/raw/canonical-self faults; missing/malformed bank/selection/map/producer entries; qualified-inner/failed-outer and late-source failure; existing/link preservation; import without native reads/jobs, complete loaded dependency closure, actual CLI using only real Git, saved/stdout equality, existing/non-target/non-JSON1 and usage2. Fixtures supply synthetic prior metadata and no native proof. No implementation edit follows.
- [x] **ACTUAL SELECTOR / CUSTODY** — canonical standalone CLI returns0 at target/adjacent-selection-cold-azayay79/ with HEAD-verified adjacent catalog physically absent. Saved report equals stdout; current readback and bank verifier reproduce the exact original nine-suite220 projection, full23635-byte plan and16-source/28-file custody. Six unchanged consumer sources and two old bank files stay full-pin exact; original catalog restores byte/mode exact in finally. Actual status/streams/witness and concise verification stay ignored on this volume. No native job or old bank mutation.
- [x] **LOCKSTEP** — book, both method guides, checked-window canonical record and classification explain the new command, strict custody, metadata/native distinction and pending consumer joins. Tree/index/MEMORY advance to .3.2 before catalog removal. Complete staged review/acceptance/index artifact/normal hooks and brief-clear/clean boundary precede integration. No other repository/submodule write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0083 (leaf GENERATED-ARTIFACTS.3.2.4.4.2.2.3.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.2.2.3.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0084 | Guard downstream adjacent preparation and qualification with checked selection custody
- Behavior: Replace both downstream preparers' disk/dedicated old-JSON Git selectors with fresh checked selection receipts and complete provenance. Add bounded modes and native/qualification guards; bind complete original collector/qualifier source bridges in version2 custody. Retain adjudication's scope inverses and independently check Rust custody during repair reconsumption.
- Limits: Source/input and copied metadata only; native_qualification:false. Explicit synthetic prior fixtures and controlled failure paths establish no native proof. No successful full preparation or full focused/native-bank reconsumption, Rust compilation, native listing, PG, observer or full historical replay. Old native banks and historical window observer correction remain immutable; that frozen saved-source inverse requires separately owned authored-source/retrieval/build/native restoration and is not renewed by current guarded sources. Catalog removal remains next; history/full verification/publication holds remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — both full preparers directly read the derived adjacent catalog and its old Git blob, copy the first-nine map and add the catalog to provenance. Native collectors/qualifiers lack independent checked selection custody. Adjudication repair_evidence calls generic Rust verify without its independent custody join. Source inspection also establishes the coupled scope inverse and historical window correction contract before edits; preserve them rather than silently bypassing old assertions.
- [x] **FIX / ADDRESSED** — version2 selection receipt binds20 current sources/32 files and four complete module AST bridges to named DOC0303/DOC0307. Only one declared import and immediate post-bank guard may differ; both native18-statement bodies and whole qualifier modules, including helpers/imports/entries/predicates, otherwise remain exact. Both preparers regenerate the plan, preserve literal suite order/all-pass220/current-source==PRIOR/raw/reader/native/reference prerequisites, bind identical selection_source/map/provenance and expose --expectations-only. Native launch validates before environment/BEFORE and qualifiers before old evidence. Adjudication scope inverse still checks current guarded copies plus original BASE pin/unchanged closure and exact pure predicates; repair reconsumption calls independent Rust custody before final evidence. Lazy selection imports preserve archive-only mode. Old/v1 or missing/changed custody refuses without rewriting banks.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_adjacent_selection_source.py returns native0, unittest6 OK96.776s on upgraded20/32 and four source contracts. New test_adjacent_consumer_custody.py returns native0, unittest6 OK59.027s: all four complete source bridges and both18-statement bodies, actual three adjudication scope/predicate inverses and changed copy refusal; copied missing/duplicate/moved/wrong guards, imports/rebinding, decorators, module/entry/native/completion changes and syntax refuse; both native entries reject bad receipt/map/producers before BEFORE or non-Git launch; qualifiers reject before old evidence; original wrong-BASE/existing-OUT full guards precede new writes; independent Rust custody failure cannot be replaced by generic verify; both actual bounded main paths use only real Git with text/binary old-bank read guards and no full callback, exact saved/stdout equality, overwrite/non-target1 and usage/conflict2. No implementation edit follows.
- [x] **ACTUAL CONSUMERS / CUSTODY** — canonical standalone selector and both preparer --expectations-only commands return0 at target/adjacent-consumers-cold-2hnxuy2w/ with HEAD-verified catalog physically absent. Every saved receipt equals stdout and current readback/bank guard reproduces exact9/220, full23635-byte plan, version2/20-source/32-file/four-bridge custody and18/18 original native bodies. All three current adjudication inverse assertions pass. Five old bank/report files plus unchanged legacy observer and two closures stay full-pin exact; catalog restores byte/mode exact in finally. Actual statuses/streams/witness and concise verification remain ignored on this volume. Two inherited repair banks contain no adjacent-catalog producer entry. Targeted source scan leaves only the freezer's historical metadata label and producer's output filename literal, with no direct catalog I/O.
- [x] **LOCKSTEP** — book, both guides, checked-window canonical record and classification describe actual bounded consumers, version2/native source guards, complete selection provenance, retained full requirements and frozen old correction limits. Close downstream parent and adjacent consumer parent, advance tree/index/MEMORY to catalog removal after staged review/acceptance/artifact/normal hooks and brief-clear/clean boundary. Seven catalogs remain. No other repository/submodule write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0084 (leaf GENERATED-ARTIFACTS.3.2.4.4.2.2.3.2).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.2.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0085 | Remove the derived adjacent expectation catalog
- Behavior: Untrack the eleven-suite/260-name generated catalog and explicitly ignore its old destination after completed producer/consumer closure. Regenerate current plans and receipts under target from authenticated raw inputs and named authored sources; preserve all judgments, recipes, original native prerequisites and old banks.
- Limits: Source/input regeneration and metadata readback only; native_qualification:false. No new native listing, Rust compilation, PG, observer, full historical/native qualification or old-bank rewrite. Tip deletion does not remove historical blobs; authored-source/retrieval restoration and history remediation remain owned before publication. Six flat catalogs remain.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — the stored23635-byte plan contains derived suite/name maps, raw/source fingerprints and summaries already reproduced by the checked source/input recipe. Completed freeze/collector/control/downstream joins remove its current input role. Capture independent HEAD/worktree witnesses and compare the earlier actual-cold witness before removal. Targeted prose review also finds stale pending-selector/nineteen-source wording in earlier book/guide/method paragraphs; own P2 and correct to completed downstream custody/current20 sources here.
- [x] **FIX / ADDRESSED** — remove only docs/tasks/artifacts/peer-collab/prune_adjacent_expected_results.json and add its exact ignore destination. Retain the15-source/26-file plan recipe, nine full-pinned raw inputs, named DOC0301 four-source population provenance, original outcome/ordering rules and every current consumer/guard. Required inputs remain strict; none is invented or relabelled. Generated witnesses/results stay ignored on this volume.
- [x] **NO REGRESSION / FOCUSED CHECK** — eight actual canonical bounded commands consume0 with permanent absence at target/adjacent-catalog-removal-iwp6sb48/: standalone plan, collector --expectations-only, freezer --source-only, qualifier --expectations-only, reader --retained-controls, shared selector and both downstream preparer --expectations-only entries. Saved receipts equal stdout; final readbacks verify every original23635 byte/SHA256a381194d12edd6d92612c78b171ea7e954ae9d61919724b1781431215f66ad84,11/260 and first9/220. Plan15/26, collector18/30, control16/28/eight faults, freezer20/scoped36 and selection20/32/four complete original module bridges all verify. All three adjudication scope/predicate inverses pass. Nine selected old bank/report/legacy-observer files remain full-pin exact; catalog stays absent after every command and final readback. No generator/native code change or new native outcome.
- [x] **STAGED REMOVAL / LOCKSTEP** — reconstruct and review all460 removed lines of the complete staged deletion against HEAD and both independent witnesses: exact bytes/full SHA, no additions, deleted regular-file100644 mode. git ls-files confirms absence and exactly six remaining reviewed catalogs; git check-ignore identifies the new explicit rule. Policy, classification, current book/guide/method agree on removal, required regeneration inputs, completed selectors and historical limits. Close adjacent parent and advance tree/index/MEMORY to flat-family migration .4.4.3 after required staged authored review/acceptance/index artifact/normal hooks and brief-clear/clean boundary. No other repository/submodule write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0085 (leaf GENERATED-ARTIFACTS.3.2.4.4.2.3).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0086 | Replace the plain-replay catalog with checked source population custody
- Behavior: Migrate the documented plain reader flow to a fresh plain-repaired source receipt and unchanged reader hash, then untrack/ignore the derived73-name map. Preserve authored all-pass judgments, named R0753 membership and exact sorted serialization. Route the related source-preservation guide to the maintained named-Git mode.
- Limits: Source/input and retained raw/readback checks only; no new Rust, PG, listing, native outcome or full current bank/closure qualification. Old native custody remains immutable. Five flat catalogs and historical/full verification/remediation remain owned before publication.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — tracked5499-byte map is generated membership already reconstructed by the reviewed source profile. Index-boundary and code/doc searches find the maintained catalog read in the artifact README's retained-reader example; the preserved reader takes an expected map argument and performs no catalog I/O. A broader plain-family code scan confirms prune's family loop consumes only unchanged reader functions, without a plain catalog input. Split duplicate/prune/window families before edits.
- [x] **FIX / ADDRESSED** — README now generates fresh paired target data, verifies13 producer sources/named membership/data/self custody and the unchanged7112-byte reader SHA before parsing raw. Required output paths refuse overwrite. Remove only the generated catalog and explicitly ignore its destination; keep all rules, source recipe and reader unchanged. Book, method, classification and policy describe13/15 source custody separately from native proof.
- [x] **NO REGRESSION / FOCUSED CHECK** — extract and execute the actual edited README producer command and Python reader body through the canonical launcher at target/plain-catalog-removal-kaooc8uk/. Both consume0 with permanent catalog absence: exact5499B SHA256748495e5a67bc7fd6dcb123122abae121b9fba794f765ade6fc99d689780d2a6,73 all-pass names/13 producers/15 source-custody files. Reader preserves full SHA25657ff25749080db7da6b3e85a7b2d11aebf8a95595416a1b7334f28817c158e43; retained616751B raw matches canonical SHA256c55ab919464cb54549368200fc15898b12f32dbdcf32be42c04da4f699be8b38, summary ok73 and all4 desired readbacks pass. Appending data or canonical-self bytes makes the same documented reader consume1 with no success stdout; restore private test outputs and verify again. All23 selected original reader/raw/top-level JSON files remain full-pin unchanged. No native execution.
- [x] **STAGED REMOVAL / LOCKSTEP** — review all75 deleted lines against HEAD and independent worktree/HEAD witnesses: exact bytes/full SHA, deleted100644 mode/no additions. Destination is absent and explicitly ignored; five reviewed catalogs remain. Advance tree/index/MEMORY to duplicate family .3.2 after staged authored review/acceptance/artifact/normal hooks and brief-clear/clean boundary. Initial documentation edit fails2 because its shell heredoc delimiter also appears inside the Markdown example; no authored file changes, no new visible untracked files and only two intended bounded commands run incidentally under ignored target. Inspect workspace/raw identities, apply the edit without shell parsing and execute fresh isolated commands above; incidental statuses are not accepted as verification. No other repository/submodule write or memory-intensive work.
- Commit: REASONBRAID-POLICY-0086 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0087 | Replace the original duplicate-replay catalog with checked source custody
- Behavior: The actual documented baseline reader consumes a fresh duplicate-original receipt and verifies the unchanged reader hash. Remove/ignore the derived77-name catalog while preserving both authored race failure judgments and original prior-then-new ordering. Split repaired predecessor migration and its later catalog removal into concrete owned leaves.
- Limits: Source/input and retained raw/readback checks only; no Rust, PostgreSQL, native listing/result or full current bank/source/closure qualification. Repaired80 keeps a distinct all-pass profile. Four flat catalogs, historical retrieval/remediation and later full verification remain owned before publication; old native custody remains immutable.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — index-boundary search finds the only maintained original77 catalog read in the artifact README baseline example; other references are source profile/classification labels. The unchanged reader takes an expected map argument and has no catalog I/O. Its9957B source matches the historical reader pin and retained747687B raw matches the canonical baseline SHA. Source recipe already preserves the two explicit FAIL judgments and exact original serialization without the stored JSON.
- [x] **FIX / ADDRESSED** — documented producer writes fresh target data plus canonical paired receipt; reader verifies13 producer sources, named DOC0292/fixture membership, judgments, full data/self identity and original reader hash. Both positives use desired(); both bad orders first use applied(), then require desired-contract refusal. The generated destination is removed/explicitly ignored; all authored recipes/reader remain unchanged. Policy, classification, method and book agree on current source custody and historical limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — extract/execute the actual edited README producer and Python reader through the canonical launcher at target/duplicate-original-removal-0pgtfdg8/. Both consume0 with permanent catalog absence: exact5844B SHA25667e00c186f89fee5c5bdce1f5968971fd8e94215c87d7d51b713de46eeffeb4b,77 outcomes/75 ok/two FAILED,13 sources/15 source-custody files. Reader SHA256ee73c24d26c8a763de109fb23b42755f7f43ef998e969d91984a635c9b928041 and raw SHA2562959304419970fabfedbfe8444e001b5d092e573a18e8360711acdffab3aa90c stay exact. Both positive and both actual unsafe states qualify before the two intended desired refusals. Appended data/self bytes each make the same reader consume1 with no success stdout; restore private outputs and verify again. All28 selected original reader/raw/top-level JSON files remain unchanged. No native execution.
- [x] **STAGED REMOVAL / LOCKSTEP** — review all79 removed lines against HEAD and independent worktree/HEAD witnesses: exact full bytes/SHA, deleted100644 mode/no additions. Destination remains absent/untracked and explicit ignore rule matches. Advance tree/index/MEMORY to predecessor migration .3.2.2 after required staged authored review, acceptance/artifact/normal hooks and brief-clear/clean boundary. No other repository/submodule write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0087 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.2.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.2.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0088 | Bind prune predecessor production and native consumption to checked duplicate source custody
- Behavior: Shared output writer and both initializer modes consume fresh duplicate-repaired source receipts instead of the stored80-name catalog. Native banks carry predecessor_source and22-source/24-file producer closure. Collector/qualifier verify the same source/data/self custody and exact84-name outcomes immediately after bank load, before environment/output setup or raw-reader use. Preserve original all-pass80, two baseline prune failures and serialized ordering.
- Limits: Focused source/projection/output mechanics and old-bank refusal only; no new Rust compilation, PG/native result, full current bank/closure qualification or historical build replay. Old banks remain immutable; missing source custody deliberately refuses. Catalog stays tracked until the repaired-reader/removal leaf .3.2.3. Other historical source/build prerequisites stay .4.1, original prune catalogs .3.3, full verification .6.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — both initializer mains, shared bounded writer and baseline qualifier read the derived duplicate80 catalog; native collector previously trusts only bank-listed pins and cannot require the new authored membership/pair. Existing expected_results() accepts any80 all-pass names, so preserve its reviewed exact population/order as well as the count. Current guide/book/method still describe classification as pending after the source/intent decision; align these affected claims with actual migration state.
- [x] **FIX / ADDRESSED** — use the existing source registry's duplicate-repaired profile; writer requires a verified paired receipt and exact original6126-byte predecessor serialization before composing84 results. Source-only receipts and new native banks carry predecessor_source plus all22 producer sources and two paired target files. Both native readers require checked provenance, exact84 expected_suites and every required producer pin. Existing named-base/census/runtime/source/archive/completion/raw/outer checks remain. The collector changes only one import and a guard immediately after BANK; qualifier uses the checked prior map before unchanged parsing and desired/unsafe controls. No old bank is rewritten. Guides/book/classification explain source-only limits and the next removal owner.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_prune_source_preparation.py consumes0:9 tests/22.786s. Both real writers reproduce original patch/source/map, fresh outputs refuse overwrite, four wrong-population/order forms refuse,11 copied bank/source/producer faults plus physical data/self corruption refuse, failed writer/projection stay unqualified, and both guard positions are checked. Existing projection/lexer/restoration controls stay green.
- [x] **ACTUAL BOUNDED ENTRIES / LOCKSTEP** — canonical CLI driver at target/prune-predecessor-custody-j_sv92xb/ temporarily moves only the exact6126-byte catalog to ignored custody and restores the same bytes in finally. Both setup --source-only entries consume0 while absent:24646B/SHA2565562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f,26036B/SHA256b943b62f1fe6c56ff02c361ec5acb9c7ee59bcc29c6791c02c4b60b81875c760, exact6383-byte84 map,80-name prior,22/24 producer custody and six original-source plus six generated-output Git states per entry. Native collector and qualifier each consume1 with the exact missing-source receipt refusal before any output mutation. All28 original top-level JSON/raw/outer/reader files stay full-pin exact. Complete collector AST equals DOC0299 fea579b6 after removing only the declared import+guard. Advance tree/index/MEMORY to .3.2.3 after staged review/acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0088 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.2.2).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.2.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0089 | Remove the repaired duplicate-replay catalog after checked reader and prune closure
- Behavior: The documented repaired reader now verifies a fresh duplicate-repaired source receipt and unchanged reader hash before checking the80-name population/four desired snapshots. Remove/ignore the derived catalog after both downstream prune setup entries also pass with permanent absence. Route the source-preservation example to the already-maintained named-Git mode; original77 keeps its distinct two-failure rule. Close the duplicate family and advance to prune family splitting.
- Limits: Source/input, retained raw/readbacks and projection/output mechanics only; no new Rust compilation, PG/native listing/result, full current bank/closure or historical build replay. Old native custody stays immutable. Three flat catalogs and separately owned historical/full verification/remediation remain before publication.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — index-boundary search after predecessor migration finds the only maintained repaired80 stored-map read in the README example; other mentions are source profile/classification labels. Both prune initializers/writer and native collector/qualifier already consume checked predecessor source custody22/24. Preserved9957B reader matches historical full hash; final751136B raw agrees with original final focused_verified/public-result pins, distinct from the earlier first run.
- [x] **FIX / ADDRESSED** — actual README producer reconstructs named R0756 membership, authored all-pass rule and exact6126 sorted bytes without a stored JSON input. Its canonical paired receipt verifies13 producer sources/15 bound files, full data/self identity and source provenance before the frozen reader executes. Remove only the derived map and ignore its destination; keep all recipes/reader unchanged. Policy, method/classification, book and prune guide agree on completion and historical limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual edited README producer/reader plus both canonical prune --source-only entries consume0 with permanent absence at target/duplicate-repaired-removal-c6qych0q/. Exact6126B SHA2561a1aba4e50cc0257e250f5b557a5343ead6e100a5d96591221db63ce4074b93f/80 outcomes; reader SHA256ee73c24d26c8a763de109fb23b42755f7f43ef998e969d91984a635c9b928041; final raw SHA2567a3a104cd4599e19f86be109f88eec2f7399406265f4f5722f1e7118b2806ab7 and all4 desired snapshots. Appended data or self bytes make the same reader consume1 with no success stdout; restore private outputs and reverify. Both prune entries consume the exact80 source map, bind22/24, reproduce the original6383-byte84 map/26036-byte patch and six generated-output Git states, and pass the checked bank input guard. All66 selected original reader/raw/repair/final/native/prune JSON files remain full-pin unchanged. No native execution or code change.
- [x] **STAGED REMOVAL / LOCKSTEP** — review all82 removed lines against HEAD and independent worktree/HEAD witnesses: exact bytes/full SHA, deleted100644 mode/no additions. Catalog stays absent/untracked and explicit ignore rule matches; exactly three reviewed maps remain. Close .3.2 parent and advance tree/index/MEMORY to prune family .3.3 after complete staged authored review, acceptance/artifact/normal hooks and brief-clear/clean boundary. No other repository/submodule write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0089 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.2.3).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0090 | Bind prune repair preparation and native readers to original/repaired source custody
- Behavior: Add checked original84/repaired87 expectation custody and an exclusive --expectations-only preparation entry. Full preparation carries the same paired/outer receipt and all producer pins; collector and qualifier require it before environment/output or raw use. Qualification reads the distinct original source map for unsafe states and repaired map for exact87 outcomes. Preserve the complete original collector AST except one declared import/immediate guard. Split the remaining prune consumers/removals into concrete owned leaves.
- Limits: Source/input and native refusal checks only; no Rust compilation, PG/native result, full current bank/closure or historical build replay. Both catalogs remain tracked until their owned retained/downstream removal leaves close. Old banks remain immutable and refuse missing current source custody. Historical19 producers/raw/source restoration stays .4.1; full verification .6.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — repair preparer reads the stored87 map and lists it as a producer; qualifier independently reads both stored84/87 maps, while the native collector trusts only listed bank pins. This prevents source-only removal. Original native collector was last authored in R0757 and remains unchanged before this leaf. Split pair/repair integration, original retained/removal, adjudication predecessor and repaired removal before code edits.
- [x] **FIX / ADDRESSED** — helper reconstructs original6383-byte84/two explicit FAIL judgments and repaired6632-byte87/all-pass maps using existing named-Git/fixture profiles; keeps original ordering. Its canonical outer receipt and both paired registries bind22 current producer sources/27 files, exact provenance/data/self bytes and collector source. Source contract authenticates the complete original5205B collector SHA256684b615c650948f6854681894240ed6f1f530063b8c60d6f1543014d651e2226 from R0757 revision2fe5fa14a27ae1bddad5a7011738f4f52d029841, permitting only one import and an immediate bank guard across all29 original statements. Full preparation records expected_source/required pins; collector/qualifier guard before setup/raw, --check-existing reuses/authenticates that same receipt before exact bank comparison. All original native/source/historical19/raw/archive/completion/Shared/sibling checks remain. Old banks are never rewritten. Guide/book/method/classification distinguish current source custody from historical native evidence.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical new8 controls consume0 initially32.475s, then final current8 controls consume0/32.461s with both catalogs absent during the actual driver. They verify exact populations/judgments/22–27 custody,17 outer/nested/collector faults, all5 generated-file corruption refusals,10 bank/suite/producer faults, six complete-collector mutants (guard missing/conditional, command, launch, terminal exit, extra statement), early qualifier refusal, exclusive bounded dispatch, existing-path preservation and failed registry remaining unqualified. Directly affected archive/source entry controls consume0:6 tests/.612s. No broader suite.
- [x] **ACTUAL BOUNDED ENTRY / LOCKSTEP** — driver target/prune-repair-expectations-9skdwy6h/ moves only both exact catalogs into ignored local custody and restores identical bytes in finally. New8 controls and actual --expectations-only consume0 while both absent; canonical stdout equals saved receipt, full readback/producer_files/bank input verification passes. Original SHA256e546e52f3eb2c0825b973afc66f0aa6c4da07f0502d0d08afeaae9a080c2925c and repaired SHA25660cf0ea1193fbad8291cc667d44a105510de10a91c3799c26c43ed3ef3be29e1 remain exact. Actual collector, qualifier and --check-existing each consume1 with the exact missing-source custody refusal and no stdout/output mutation. All52 selected old top-level original/repair/native JSON/raw/outer/readers remain unchanged. Advance tree/index/MEMORY to original retained/removal .3.3.2 after complete staged review/acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0090 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.3.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.3.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0091 | Replay original prune reader controls into fresh checked source custody
- Behavior: Require an explicit fresh --retained-controls destination, reconstruct original84 expectations from source and preserve all four original states/12 copied state/six protocol faults. Keep Parser/reply/wait byte-identical for adjudication; authenticate the complete original26-statement control body except declared map injection/output/return substitutions. Bind16 source/23 total files, retained master/readbacks, source pair, outputs and canonical self receipt without rewriting old custody. Split this public custody change from the later map-test/removal leaf.
- Limits: Retained/synthetic reader controls only; no compiler, PG, new native test, full current/restored bank signoff or historical build replay. Old control report/log/rows and native banks remain immutable. The old full restored-verifier/report join and historical source/build restoration remain .4.1; original catalog removal .3.3.2.2, other catalogs and full verification separately owned.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — original main reads the derived84 map and writes old historical_prune_rows.json/synthetic_native.log/historical_controls.json in fixed custody. Source inspection identifies adjudication's runpy imports of Parser/reply/wait and the full restored verifier's original report/source-hash join. Preserve those helpers, keep old reports immutable and explicitly retain full historical restoration ownership rather than silently rewriting evidence. Both required retained files exist and match historical metadata: master281214B SHA256de9ef2603fbdcd56209c6b4dd7936029897f0330d3e225b61f969a0ff8cdd67a; complete28-state readbacks410716B SHA2567650d975d4e0bffd221879bc85375f2c4de52b16259a36101e3a7a9ccbb49730.
- [x] **FIX / ADDRESSED** — original run body now takes checked expected values and a fresh exclusive output directory and returns its unchanged result. Its source contract checks exact helper source and all original26 statements from DOC0299 fea579b6e0061df269c4f7025f44d5a44935da50, original8499B SHA256b1d75b4d7e0c06e4b8016285e0f4fc002f6c198fd06bc576d8f3f3683020817b. Only the old map assignment, output directory and report terminal are replaced; all source/native-row/assertion/fault predicates remain. Wrapper validates full-pinned retained input chain and checked original source pair, records16 producer sources/23 files, rechecks source/input custody and writes a canonical outer receipt; verification also checks all four rows/synthetic population and exact fault outcomes. Missing/changed inputs/source/pair/output/report and existing destinations refuse. No-argument invocation refuses2 before writes; CLI failures refuse1 and stay unqualified. Guide/book/method document the current command, original helpers and full-qualification limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical new6 controls consume0 initially43.699s; final current6 consume0/13.007s with the catalog absent during the actual driver. Positive4 states/12+6 faults/16–23 custody, six source mutants, runpy helper compatibility without generation,18 metadata/source/outcome faults including boolean exit and extra fields, five physical generated-file changes, missing retained input, failed underlying controls, overwrite/source destination refusal, required CLI argument and failure propagation all pass. No broad suite or native launch.
- [x] **ACTUAL RETAINED ENTRY / LOCKSTEP** — driver target/prune-retained-custody-3is_u6n2/ temporarily moves only the exact6383-byte original map to ignored custody and restores the same bytes in finally. New6 controls and actual --retained-controls consume0 while absent; saved canonical report equals stdout, verified()/producer_files() bind16/23. Both fresh rows and complete synthetic log equal the old historical files byte-for-byte; full result equals the original except current producer-source hash. Reusing the same destination consumes1 with no stdout and leaves the successful receipt valid. All32 selected old JSON/raw/outer/synthetic/readers/master/readbacks files stay unchanged. Advance tree/index/MEMORY to test/guide/removal .2.2 after staged review/acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0091 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.3.2.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.3.2.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0092 | Remove the original prune catalog after source test and consumer closure
- Behavior: Source preparation test now compares its actual84-name output to a fresh checked prune-original source receipt. Remove/ignore the derived original map after actual retained/repair expectation and both setup entries pass permanently absent; preserve both authored failures, original ordering and all6383 bytes. Guides/book/policy/classification describe source regeneration and remaining two catalogs.
- Limits: Focused source/test, retained reader and output mechanics only; no new Rust compilation, PG/native result, full current/restored bank qualification or historical build replay. Old reports/logs/banks stay immutable; the full restored-verifier/report join remains .4.1. Repaired87/downstream adjudication and original window19 migrations stay owned before publication.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — after current retained/repair custody migration, the remaining maintained stored84 read is the source-preparation test's output comparison. The guide still calls the catalog frozen input. The retained control contract's old filename is an AST declaration parsed without execution; registry profile/classification names and the shared writer's target filename are labels, not source catalog reads.
- [x] **FIX / ADDRESSED** — compare the writer against a fresh source-derived original pair verified through the public registry API, preserving independent named-original/fixture membership and two failure judgments. Remove only the generated84 map and explicitly ignore the destination. Keep all recipes/readers/intent unchanged. Document the public prune-original command and13-source/15-file pair alongside retained16/23, repair22/27 and writer22/24 custody; keep full native limits explicit.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical9 source-preparation controls consume0/26.616s with permanent catalog absence at target/prune-original-removal-dohylr81/. Actual --retained-controls, repair --expectations-only and both setup --source-only entries consume0. Each original-map output matches all6383 bytes SHA256e546e52f3eb2c0825b973afc66f0aa6c4da07f0502d0d08afeaae9a080c2925c/84 names/two failures/order; all paired/outer source and required bank producer checks pass with retained16/23, repair22/27 and writer22/24 custody. Fresh retained rows/synthetic log equal the historical bytes, original4 states/12 state/six protocol refusals remain, both setup patch26036B/six output Git states remain exact. All56 selected old JSON/raw/outer/synthetic/readers/master/readbacks files remain full-pin unchanged; catalog stays absent after every command and final readback. No native execution or generator/reader code change.
- [x] **STAGED REMOVAL / LOCKSTEP** — reconstruct/review all86 removed lines against HEAD and independent worktree/HEAD witnesses: exact bytes/full SHA, deleted100644 mode/no additions. Destination is absent/untracked and exact ignore rule matches; only repaired prune87 and original window19 maps remain from the reviewed ten. Close original parent .3.3.2 and advance tree/index/MEMORY to adjudication predecessor .3.3.3 after complete staged authored review, acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0092 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.3.2.2).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.3.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0093 | Bind adjudication predecessor custody and distinguish source/native bank phases
- Behavior: Shared bounded/native preparation derives the87 all-pass predecessor from a checked prune-repaired source pair instead of its stored catalog. New receipts/records bind26 producer sources/28 files. Original/restored source verification stays separate from complete91-name native-bank verification; launch, seal, qualification, closure and final joins require the appropriate custody before writes. Preserve original failure judgments/order, all source/output mechanics and native predicates. Fix vacuous acceptance of empty pin collections.
- Limits: Focused source/projection/output and old-bank refusal only; no fresh Rust compilation, PG/native result, full current/historical bank signoff or historical build replay. Old banks stay immutable. The historical initializer's required c77b0cd2 HEAD ancestry lacks the later authored R0759 fixture selected by the recipe; current-HEAD source mode succeeds, while explicit authored-source retrieval/restoration remains .4.1 before a new historical native replay. Repaired catalog removal and original window migration remain owned before publication.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — shared source writer and native preparer read the derived87 map and include it in producer pins. Native verify() serves both original/restored records without suites and complete launch/seal/qualification banks, so adding a suite requirement there without distinct phases would break restoration. Targeted canonical reproduction also confirms verify() accepts inputs/history/producers as three empty dictionaries because its loops do no work; no native entry is called. Own and fix that P1 in this leaf. Source inspection identifies closure's missing pre-write bank check; add it within the same native custody scope.
- [x] **FIX / ADDRESSED** — derive exact6632-byte87 source pair and require its provenance/data/self and complete26-source/28-file producer closure. expected_results() now requires exact prior names/order/full fingerprint before composing the original91/two failures. verify_inputs() requires predecessor custody plus nonempty typed input/history/producer dictionaries and preserves every existing pin check; verify() additionally requires the exact authored91 suite from the named original fixture. Prepare/restore/final use original-phase checks where appropriate, final authenticates the candidate suite separately, launch/seal/qualify use complete-bank checks and close guards before observation writes. Old banks are never rewritten; all original runtime/archive/raw/tool/control/closure checks remain. Book/method/guide/classification document both phases and limits. Targeted Git lookup confirms R0759 revision42f4523c4230b50311725671749488bc6b2067c6 is current-HEAD available and absent from BASE ancestry; .4.1 explicitly owns the missing historical retrieval path.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical9 source-preparation controls consume0 initially24.981s; final9 consume0/21.220s with catalog absent during the actual driver. Original source/patch/Git/failed-writer/diff/sealer controls remain; new positives distinguish source record from full native suite and bind the pair. Four wrong-population/order forms,11 missing/changed source/suite/producer metadata faults, physical data/self corruption, nine per-field empty/type forms, the original empty-bank reproduction and native run/qualify/close/seal early refusals all pass. Controlled phase metadata is not historical/native evidence. No broader suite.
- [x] **ACTUAL BOUNDED ENTRY / LOCKSTEP** — driver target/adjudication-predecessor-custody-1t5_pvv1/ temporarily moves only the6632-byte catalog to ignored custody and restores identical bytes in finally. Final9 controls and actual adjudication --source-only consume0 while absent:23758B SHA256f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c,25267B SHA256b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0, six output Git states, exact87 pair and91 historical names/verdicts/order. verify_predecessor()/verify_bank() and all26/28 pins pass. Actual run/qualify/close/restore/final each consume1 with missing-source refusal and no stdout/output mutation. All34 selected old JSON/raw/outer/readers remain unchanged. An earlier wrong-path launch exits2 before executing the driver and changes no authored file; only the correct fresh run is accepted. Advance tree/index/MEMORY to repaired removal .3.3.4 after staged review/acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0093 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.3.3).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.3.4

- Change record: 2026-11-19 | REASONBRAID-POLICY-0094 | Remove the repaired prune catalog after checked retained-reader and adjudication closure
- Behavior: Add a public retained-reader example authenticating repaired87 expectations, lifetime/Shared/foundation source hashes and the full original R0757 raw capture before all seven desired snapshots/ten Shared faults. Remove/ignore the derived6632-byte map after that actual flow and downstream adjudication source preparation pass permanently absent. Preserve authored all-pass rule and exact sorted bytes. Close prune family and advance to original window19 consumer splitting.
- Limits: Source/input, retained readbacks and source projection/output mechanics only; no new Rust compilation, PG/native result, current full-bank signoff or historical replay. Original native banks/logs/reports stay immutable. Original window19 remains tracked pending its migration; other formats, strictness, authored history/full verification remain owned before publication.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — after adjudication migration, index-boundary search finds the repaired87 filename only in profile/classification/resume labels, with no remaining stored-map I/O. Current guide describes full native qualifier and source expectations but lacks an independently checked retained seven-snapshot example. Current lifetime6576B/SHA256c851a33dfbcf14cf10cd4a6ace3fe1884128d908b93d1515a6f7e2f6fd391a5e, Shared4639B/SHA256ad65583b5c894dce79bc54c896e7c8e02bb131db49c3cba3dc8f43c4c80914c9 and imported foundation9957B/SHA256ee73c24d26c8a763de109fb23b42755f7f43ef998e969d91984a635c9b928041 match the historical corrected observer bank. Canonical full raw870063B/SHA2565b6122311abcde34f9beab2a9ab5c8f0d7b0684a90dd0304214a4b2e2c2f9a80 is available unchanged.
- [x] **FIX / ADDRESSED** — guide reuses actual --expectations-only producer and verifies its22-source/27-file receipt before runpy reader calls. Explicit full hashes cover both readers and the lifetime reader's imported foundation, with the complete raw fingerprint. All87 names, four lifetime/three Shared desired snapshots and ten copied Shared refusals remain exact. Remove only the generated map and explicitly ignore it; reader/generator Python sources stay unchanged. Book/method/classification/policy/adjudication guide agree on completed consumers, remaining window catalog and historical limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — extract/execute the actual edited guide producer and Python reader body through the canonical launcher, then actual downstream adjudication --source-only with permanent absence. Fresh final run at target/prune-repaired-removal-uanb6blz/final/ consumes0 for all three positive commands. Exact6632B SHA25660cf0ea1193fbad8291cc667d44a105510de10a91c3799c26c43ed3ef3be29e1/87 all-pass names,22/27 full readback and original29-statement collector contract qualify; all seven snapshots/ten faults pass under the three unchanged source hashes and pinned raw. Data, inner receipt, outer receipt and a private damaged raw copy each make the same documented reader consume1 with no success stdout; restore private outputs and reverify. Adjudication26/28 consumes the exact87 pair and reproduces original91 names/verdicts/order,25267-byte patch and six output Git states. All83 selected old JSON/raw/outer/readers remain full-pin unchanged. Initial two-reader example passes, then add the imported foundation pin and use only the fresh final run for that final body. No native execution or Python implementation change.
- [x] **STAGED REMOVAL / LOCKSTEP** — reconstruct/review all89 removed lines against HEAD and independent worktree/HEAD witnesses: exact bytes/full SHA, deleted100644 mode/no additions. Destination remains absent/untracked and exact ignore rule matches; only original window19 remains of the reviewed ten catalogs. Close .3.3 parent and advance tree/index/MEMORY to .3.4 after complete staged authored review, acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0094 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.3.4).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.4.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0095 | Authenticate retained original-window reader controls through authored expectations
- Behavior: Reader --retained-controls writes fresh target custody using checked window-original19 expectations, four complete retained inputs and all seven original states/recoveries/diagnostics. All15 copied faults and the complete extracted control/entry source bridge remain exact against frozen DOC0302 V2. Preserve V1/V2 identities, old native banks and default historical prerequisites. New helper authenticates16 producer sources/24 total pinned files, expectation data/pair, full report and canonical self.
- Limits: Retained reader/source verification only, native_qualification:false. No new Rust compilation, PG/native test, observer mutation, closure or full historical join. Historical V1/V2 recovery remains separate. Original map stays tracked until checkpoint/collector/observer/final consumers migrate; full historical restoration remains .4.1, publication held.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — original reader main directly reads the derived19-name map and rewrites its historical verified report after current native-bank checks. A fresh retained command needs independently authenticated source expectations and full raw/outer/result/tool custody without rewriting old banks or substituting a current reader for frozen V2 in the historical final join. The stored raw137509B SHA2569bf0de505ba71a05b5d655ca8453d2023dc5621801aa2a7b2b5e5a803010e480, outer137844B SHA2567c39b4237707e899881887f07487400b2b7bc96d3113a4362c15649845ce6598 and exact473/90-byte result/tool inputs are present. Correct the resume pointer's original() attribution: that map read is in reader main(), while original() belongs to checkpoint runtime enumeration.
- [x] **FIX / ADDRESSED** — extract the entire original parsed/state/completion/diagnostic/report block into run_controls(), retaining every predicate byte-exact and every fault AST. Whole-module AST comparison permits only that extraction, the unchanged historical prelude/report terminal and explicit complete CLI bridge; extra calls/rebindings/declarations or no-op dispatch refuse. Helper verifies fixed complete retained identities before parsing, generates the checked19-name/1114-byte pair with all three authored failures, writes a fresh report and requires canonical receipt/report bytes with unchanged producers before qualification. Readback rechecks all controls and24-file custody. Existing targets refuse; partial/late failures remain unqualified. Default historical banks and frozen observer contracts are not renewed.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_prune_window_retained_custody.py consumes0, six controls OK14.330s: actual19 names/three failures, seven states/15 faults,16 source/24 complete pins; complete predicate/control/entry/no-op/rebinding/decorator/whitespace faults; strict schema/type/map/provenance/work/self/report outcomes, all four output corruption/link/no-overwrite cases, all four retained-input identities, partial inner success/late producer failure and clean CLI/native separation/usage2. Directly affected frozen-observer seven controls consume0/0.433s, retaining exact V1/V2 images/inverses and later-source refusal before historical mutation. No implementation edit follows these runs.
- [x] **ACTUAL BOUNDED ENTRY / LOCKSTEP** — target/window-retained-custody-j2cr68n_/ driver temporarily moves only the catalog to ignored same-volume custody, restores identical bytes in finally, and runs actual canonical --retained-controls with catalog absent. It consumes0, reproduces exact1114B SHA2562f37df9832c3f6f1cc312d5f2cd93609ea3324af239f65d89d58d9e4cf50b698, all seven states/15 faults and16/24 verified pins. Complete fresh report equals historical report except current reader-source pin. Reused destination consumes1/no stdout and the successful receipt remains valid. All33 original custody files stay full-pin unchanged. Guide/canonical method/book/tree/index/MEMORY advance to checkpoint/collector/native reader .3.4.2 after complete staged review, acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0095 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.4.1).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.4.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0096 | Bind original-window checkpoint, collector and full-bank reader to checked expectations
- Behavior: Checkpoint --expectations-only prepares checked original19/1114-byte expectations and complete collector/checkpoint/reader source bridges, binding19 producer sources/22 total files. Seal records the receipt/exact named suite, collector checks immediately after bank load, full-bank reader before raw/report access and restore before source/inverse access. Existing native bank refuses before preparation. Preserve all native/archive/runtime/restoration predicates and retained seven-state/15-fault controls.
- Limits: Focused source/pair/readback and pre-native refusals only, native_qualification:false. No new Rust compilation, PG/native test, closure, full current/native bank signoff or historical replay. Old banks stay immutable. Last observer/final reads remain .3.4.3 before catalog removal .3.4.4; historical retrieval stays .4.1 and publication held.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — checkpoint seal pins the derived catalog while recording only a suite label; collector and reader need a checked exact source population plus complete producer custody before setup/raw/output. Restore must authenticate that same custody before inverse writes. Current historical native bank already exists and must refuse before generating new expectation/archive artifacts. Retained source bridge from .3.4.1 currently includes the disk-map prelude; migrate only its explicit import/map injection seam while keeping the entire remainder exact. Guard nonempty input/history/producer collections so the original pin loops cannot become vacuous.
- [x] **FIX / ADDRESSED** — new helper derives the original19 pair from named DOC0301/fixture membership and three explicit failures; complete original DOC0302 collector AST permits only one import/immediate bank guard. Complete POL0054 checkpoint AST permits only the declared expectation/CLI/early-preservation seams, retaining519/520/history20, archive preparation, six Git operations and restore body. Reader whole-module bridge substitutes checked bank expectations before raw/result reads; every pure predicate and complete15-fault body remains exact. Canonical pair/self/complete source bridges and19/22 producer pins must stay current. Seal binds exact named_results, receipt and producers; existing native/replay custody refuses before new writes. Source mode requires no retained raw, never enters native paths, and failed/late receipts stay unqualified.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_prune_window_original_expectations.py consumes0, six controls OK39.086s: actual19 names/three failures/19-source22-pin pair, complete collector/checkpoint/reader bridges; missing/moved/duplicated guards/imports, native wait/environment/exit/inverse/body and no-op/bypass/rebinding entry faults; strict receipt/schema/type/contract/map/producer/suite/population and nonempty collection faults; all three output data/pair/self mutations/no overwrite; old reader/restore/collector refusal before raw/setup/writes and existing bank preservation; late inner-success failure and bounded/usage2 separation. Controlled placeholder runtime/history metadata is explicitly synthetic and never qualifies native source. Directly affected retained six controls consume0/21.084s and archive/checkpoint six controls consume0/1.886s. No implementation edit follows these runs.
- [x] **ACTUAL BOUNDED ENTRY / LOCKSTEP** — target/window-original-expectations-u8wemoyk/ temporarily removes only the catalog, preserves it in ignored same-volume custody and restores identical bytes in finally. Actual canonical --expectations-only, --retained-controls and checkpoint --source-only each consume0 with catalog absent: exact1114B SHA2562f37df9832c3f6f1cc312d5f2cd93609ea3324af239f65d89d58d9e4cf50b698,19/22 verified pins, all seven retained cases/15 faults and both six-state archive forms. Actual collector/full-bank reader/restore/seal each consume1 with missing checked custody or existing-native-bank refusal, no stdout and no old output mutation. All33 original custody files stay full-pin unchanged. Guide/canonical method/book/tree/index/MEMORY advance to observer/final .3.4.3 after complete staged review, acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0096 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.4.2).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.4.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0097 | Close original-window observer and final expectation consumers without renewing historical proof
- Behavior: Historical correction authenticates checked original19 expectations immediately after bank read and before any mutation; final authenticates before runtime/raw reads. Exact frozen V1/V2, inverse, source/publication/native/closure guards and all copied faults remain. Complete module bridges against POL0058/POL0059 bind all five consumers in21 source/24 total files. Existing bounded observer/final modes keep their prior source-only scope and behavior.
- Limits: Focused source/retained/control and early refusal only, native_qualification:false. No new Rust compilation, PG/native outcome, observer mutation, full current bank or historical final join. Current reader never substitutes for frozen V2; old banks/reports stay immutable. Last catalog removal remains .3.4.4; full historical retrieval/restoration remains .4.1 and publication held.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — the two remaining runtime catalog reads are in historical observer correction after its in-place writes and final join after native/source reads. Move checked custody before those operations while preserving their earlier frozen-source/existing-final guards. Observer's original producer loops bind the variable expected to pin metadata, so preserve those loops and keep the checked name map in a distinct expected_results binding before injecting it at the original map seam. Bounded source-only paths do not execute historical mutation/join and need no added native path or map read.
- [x] **FIX / ADDRESSED** — lazy imports plus immediate checked bank/population guards replace both disk-map reads. Entire POL0058/POL0059 module ASTs permit only those declared seams; every literal V1/V2 transformation, state/native predicate, source/closure count, publication/inverse, full completion,15 reader/six final copied faults and CLI/source mode remains exact. Source receipts additionally fingerprint both consumers and their original complete contracts, expanding to21/24, while canonical pair/self and all former collector/checkpoint/reader checks remain. Update the final control's unchanged byte-exact completion slice to begin at result read after population injection; whole-module contract independently closes that earlier seam.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_prune_window_original_expectations.py consumes0, eight controls OK35.243s. Preserve all prior source/pair/collector/checkpoint/reader/native refusal controls; add complete historical source/guard/map injection/state/body/native consumed-exit/closure/frozen inverse/existing evidence and rebound entry faults, plus real missing-custody refusal before mutation for both consumers. Only the observer's first frozen source precondition is controlled to reach the next real bank guard, with no source write/native execution or fabricated qualification. Directly affected final nine controls consume0/2.018s and frozen-observer seven controls consume0/.457s, retaining all exact four images/five frozen faults,18 public Git states and historical source/native/six-fault boundaries. No implementation edit follows these runs.
- [x] **ACTUAL BOUNDED ENTRY / LOCKSTEP** — target/window-observer-expectations-frrschu5/ temporarily removes only the catalog into ignored same-volume custody, restores identical bytes in finally and runs actual expectation, observer source, final source and retained reader entries. All four consume0 while absent: exact1114B SHA2562f37df9832c3f6f1cc312d5f2cd93609ea3324af239f65d89d58d9e4cf50b698/19 names/three failures,21/24 verified custody across five contracts, all four frozen images/five faults,18 final source Git states and seven retained cases/15 faults. Default historical correction consumes1 on exact frozen V1 prerequisite; default final consumes1 preserving existing final evidence. All35 selected old custody/current reader/checkpoint files remain full-pin unchanged. Runtime filename scan now finds only nonexecuted AST seam declarations. Guide/canonical method/book/tree/index/MEMORY advance to .3.4.4 after complete staged review, acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0097 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.4.3).

## Change record — GENERATED-ARTIFACTS.3.2.4.4.3.4.4

- Change record: 2026-11-19 | REASONBRAID-POLICY-0098 | Remove the final reviewed original-window catalog after permanent-absence closure
- Behavior: Remove/ignore the derived19-name/1114-byte catalog after all current source/reader/native-provenance consumers migrate. Preserve three authored failure judgments, original order and exact serialization through named DOC0301/fixture source rules. Document standalone window-original regeneration plus checked expectation and retained/frozen/final commands. Close original-window/flat-map/ten-catalog parents and advance to remaining-format census .3.2.5.
- Limits: Focused source/retained/source mechanics and early native refusal only; no new compiler/PG/native result, full current/historical bank qualification, historical observer mutation/final join or history purge. Old banks/raw/reports/readers stay immutable. Historical retrieval/remediation .4.1/.4, other formats, strictness and full verification remain owned before publication.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — complete current-consumer migration leaves only profile/classification labels and nonexecuted AST seam declarations naming the catalog. Retained19 outcomes, three authored failures and all1114 serialized bytes already derive independently from named own Rust/fixture sources. Capture independent HEAD/worktree witnesses and compare the prior actual catalog-absent witness before removal; all three agree on full identity. This catalog is the last of the ten reviewed JSON outputs, not a unique authored oracle.
- [x] **FIX / ADDRESSED** — remove only the catalog, add its exact ignore destination and retain every authored source/recipe/reader/outcome declaration. Baseline guide documents the public window-original source command with13-source/15-file pair and preserves checked21/24 expectation plus16/24 retained custody. Mark the parent defect notes resolved with their historical causes retained. Canonical policy/classification/method/book now agree all ten reviewed outputs are untracked/ignored, with no old JSON blob producer input or native/history qualification inferred. Full historical/native/frozen source/closure guards remain intact.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual driver target/window-original-removal-_fz_nhsl/ runs canonical standalone source producer and extracts four real guide commands, substituting only fresh target destinations. All five consume0 with permanent absence: standalone and custody reproduce exact1114B SHA2562f37df9832c3f6f1cc312d5f2cd93609ea3324af239f65d89d58d9e4cf50b698/19 names/three failures,21 source/24 checked files, retained16/24 all7 cases/15 faults, exact four frozen images/five faults and18 actual successful public Git source operations. Collector/full-bank reader/restore/seal/default observer/default final each consume1 on their declared missing-custody/existing-native/frozen-V1/existing-final prerequisite, no success stdout or mutation. Physically changed data/paired/outer receipt bytes each refuse; restore private outputs and reverify both custody families. All54 selected historical/source files remain full-pin unchanged. Python implementation stays unchanged, so no broad/regression matrix is repeated.
- [x] **STAGED REMOVAL / LOCKSTEP** — reconstruct/review all21 removed lines against HEAD and independent HEAD/worktree witnesses: exact bytes/full SHA, deleted100644 mode/no additions. Destination stays absent/untracked and its exact ignore rule matches; all ten reviewed catalog paths are absent from the index. Close .3.4/.4.3/.4/top3.2.4 parents and advance tree/index/MEMORY to .3.2.5 after complete staged authored review, acceptance/artifact/normal hooks and brief-clear/clean boundary. No cross-repository write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0098 (leaf GENERATED-ARTIFACTS.3.2.4.4.3.4.4).

## Change record — GENERATED-ARTIFACTS.3.2.5.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0099 | Classify remaining tracked formats and own three further mechanical outputs
- Behavior: Bounded complete-index census separates three confirmed derived outputs from authored judgment/scenario/configuration inputs. Immediately schedule checkpoint command snapshot .2 and both registry baselines .3 before publication. Preserve individual verdict/evidence ledgers, manual roadmap review, test scripts/ground truth, dependency declarations and source-owned API assets. Correct file-termination guidance so generated output cannot qualify for a tracked-byte exception; update the book's stale catalog-migration status.
- Limits: Index/header/name/content-hint census with targeted actual producer/consumer/provenance checks, not a full semantic source audit, history audit, native test, Rust/PG run or current qualification of historical manual judgments. No output is removed in this classification leaf. Three confirmed outputs remain tracked with immediate owners; publication held. Raw inventories/probes stay ignored under target.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — .doctrine registry_read_reach_baseline.tsv and shared_registry_baseline.tsv contain exactly the fields their respective baseline_rows functions serialize; load_baseline consumes them for exact-set drift refusal. scripts/tests/fixtures/checkpoint_commands_before.json serializes a named old source fingerprint and eight command records, consumed by two checkpoint controls. Their input role does not make these mechanically reproducible bodies authored judgments. In contrast, five other doctrine TSVs carry independent reasons/mappings/verdicts, and the dated roadmap ledger records five manual review passes with individual evidence/searches in R0625, not an automated current census. Read their actual consumers/canonical introducing records before disposition. Encountered file-termination comment still admits writer-generated files, contrary to the director policy; actual sole exception is authored digest-bound benchmark prompts.
- [x] **FIX / ADDRESSED** — own .2/.3 as P1 immediately after this census and before publication, with reproduction, source/consumer contract and fail-closed acceptance requirements. Preserve all authored judgment ledgers, scenario manifests/fixtures, benchmark inputs, dependency declarations, static API landing and its source-owned marker (TOOLING0008/book_reference reads the mdBook-copied marker; it is an input, not compiled rustdoc). Do not remove a manual review merely because its file is called a census. Clarify the canonical policy and file-termination comment, and correct Annex A from pending expected-result migration to all ten completed catalogs while preserving historical/native limits.
- [x] **NO REGRESSION / FOCUSED CHECK** — ignored target/remaining-artifact-census-e1to_es9/ inventory accounts for2718 indexed regular files in18 suffix categories (2634 mode100644,84 executable); no indexed Gitlink/link or binary-header candidate. Inspect all17 JSON inputs, all8 TSV schemas/producers/consumers, other nonstandard formats, full generated-code markers in Rust/SQL/JS/C/HTML/CSS, and narrative fence/table hints. Long fences in evidence/artifact guides are authored command recipes, not bulk output; long tables are authored task/decision indexes. Header/name hints are not treated as a classification proof. Canonical source probe consumes0: both actual baseline_rows(collect()) exactly equal stored bodies,31 read rows/44 writer rows. AST-only extraction of the named b7709ada checkpoint source verifies13488B SHA2567f4122107da8366d6eb339e47d83278098d970060f7a25cb3321eb25fa3db005 and exactly all8 command argv/unset records in the1419B snapshot, executing no historical code or checkpoint. No product/tool behavior changes, so no regression matrix/native CI is run.
- [x] **LOCKSTEP / NEXT** — canonical policy, doctrine comment, Annex A, task tree/index and MEMORY name the same three pending outputs and preserve authored input decisions. The census does not claim all historical judgments are current or guarantee future artifact recognition; new producer findings remain owned. Complete staged review/artifact/normal hooks and brief-clear/clean boundary precede checkpoint .2. No cross-repository write, submodule implementation inspection or memory-intensive job.
- Commit: REASONBRAID-POLICY-0099 (leaf GENERATED-ARTIFACTS.3.2.5.1).

## Change record — GENERATED-ARTIFACTS.3.2.5.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0100 | Replace the checkpoint command snapshot with shared checked authored-source reconstruction
- Behavior: New checkpoint_original_source.py resolves the complete DOC0311 unit-plus-leaf source identity, authenticates all13488 original bytes and parses the eight literal Step declarations. Existing configured-command controls and retained R0760 verifier share it instead of the1419-byte JSON snapshot. Preserve original command/order/argv/unset/discovery contracts, actual current CI command comparisons and every retained verifier predicate. Remove/ignore the snapshot after permanent-absence checks.
- Limits: Focused source parsing and controlled child-command spies only; no historical checkpoint code execution, Cargo build, PG/browser or full checkpoint/native/historical verification. Actual retained verifier refuses existing evidence before mutation; old output stays immutable. Duplicate bare-unit identity is explicitly owned by .4.1; missing/ambiguous/changed source refuses, never first-match selection. Two registry baselines remain .3 before publication.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — the JSON fixture duplicates eight command records/source metadata already present in original run_checkpoint.py, and two controls plus retained verify_repair.py read it. Initial bare DOC0311 selector fails all three source lookups before any native command because actual history contains b2fe0540 leaf .4 and b7709ada leaf .37.2 with the same unit. Targeted native Git output proves both subjects; this is a real identity collision, not missing source. Own the broader retrieval risk under .4.1 and fix this slice through the full subject/leaf, retaining uniqueness and full-source fingerprint guards. Initial failure remains at target/script-controls-failures/failure-8cd92t_2/ with two failed spy fixtures retained; it is not accepted evidence.
- [x] **FIX / ADDRESSED** — shared provider uses exact complete-subject filtering over own HEAD ancestry, rejects zero/multiple/malformed revisions and checks13488B SHA2567f4122107da8366d6eb339e47d83278098d970060f7a25cb3321eb25fa3db005 before parsing. Reviewed AST grammar requires one annotated module STEPS binding, eight unique ordered literal Step(name, argv, unset=...) declarations and typed/nonempty arguments; rebinding/import/function aliases, changed population/order and unsupported dynamic/keyword/value forms refuse. No old Python is imported/executed and no JSON/Git JSON blob is a producer input. Both existing tests use the derived map. Retained verifier replaces only its fixture/Git-source input block with the checked source provider; complete original workflow AST otherwise stays exact, including existing-result, outside-STEPS, test-byte, status/live-entry, book-manifest and lock predicates. Rust/CI/checkpoint product files remain unchanged. Remove/ignore only the derived snapshot.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical check_script_controls.py --run test_run_checkpoint.py consumes0,11 controls OK0.988s with snapshot permanently absent: all six prior configured-command/stop/receipt/discovery controls, actual full-source/8-name preservation, real bare-DOC0311 ambiguity refusal, missing/ambiguous/malformed/changed source, thirteen population/binding/grammar/value controls, appended raise never executed, exact complete retained-verifier source bridge plus copied no-op/source/guard/rebinding refusals, and preserved existing result before source calls or writes. Children remain local spies; no actual Cargo/PG/browser runs. Source API readback separately consumes0 and matches all8 argv/unset/order records plus complete original bytes against independent HEAD/worktree snapshot witnesses at target/checkpoint-command-source-pvqanaxr/. Actual retained verifier consumes1 on preserve-previous-result with no stdout; all2076 selected historical/current-driver/CI files stay full-pin unchanged. No implementation edit follows these passing checks.
- [x] **STAGED REMOVAL / LOCKSTEP** — reconstruct/review all85 deleted lines against HEAD and independent local witnesses: exact1419 bytes, deleted100644/no additions, absent/untracked with exact ignore destination. Remaining filename mention in Python is the nonexecuted historical AST seam string. Policy, CI guide, Annex A, task tree/index and MEMORY name the shared provider, full-history prerequisite, preserved native/historical limits and pending two baselines. Complete staged authored review/artifact/acceptance/normal hooks and brief-clear/clean boundary precede .3 decomposition. No cross-repository write, submodule inspection or memory-intensive job.
- [x] **NAMESPACE REVIEW** — first normal commit refuses MAILBOX-WORKER-SOURCES because the new helper enters the flat scripts namespace. Read complete authored policy/selector contracts and compare actual indexed/current worker data against POL0013: only scripts/checkpoint_original_source.py is added in each namespace, nothing removed; all107 preparation/50 consumer source fingerprints and all five review instruments remain exact. The distinct Git/AST helper name enters neither runtime import closure and shadows no existing imported name, including casefolded imports and standard-library names. Record a scoped POLICY0100 review for both mailbox namespaces, retain the immutable POLICY0013 guest-action review and all original drift/build/runtime guards. Actual mailbox and guest-action guards both consume0, recorded separately at target/checkpoint-command-source-pvqanaxr/static-source-guard-results.json before retrying normal hooks. This is static review only; native/runtime qualification remains deferred.
- Commit: REASONBRAID-POLICY-0100 (leaf GENERATED-ARTIFACTS.3.2.5.2).

## Change record — GENERATED-ARTIFACTS.3.2.5.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0101 | Reconstruct adjudicated registry rows from fixed authored Rust and SQL epochs
- Behavior: New registry_baseline_source.py resolves unique complete R1130/read and R1119/write subjects, binds full selected source membership/modes/bytes and the six reviewed current detector sources, and supplies immutable in-memory historical inputs to the existing census algorithms. Explicit optional source parameters preserve default live-corpus and old TSV gate behavior pending .2. Actual reconstruction exactly matches all31/44 old rows without reading generated TSVs or executing historical Python.
- Limits: Source/lexical reconstruction and focused Python controls only. No Rust/PG, guard-retention, native outcome, historical runtime replay or full CI qualification. Both generated TSVs remain tracked only until immediately scheduled .2 closes the real readers and preserves authored notes. Fixed source epochs are data inputs, never the current candidate. Published/history remediation remains held.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — baseline rows serialize current detector findings but must retain an independent adjudicated data epoch. Exact last source subjects are R1130 leaf PEER-COLLAB.4.4.4.2.2.2.1 and R1119 leaf .4.4.3.7.4.1. Read complete census modules, relevant shared primitives, API namespace interface, controls, canonical per-table/re-adjudication records and book sections before editing. Initial prototype excludes src/tests children and correctly refuses declared mailbox_admin/tests; the original API loader and writer module-reach need those authored children. Include them in source custody and leave the read algorithm's own product/test filter intact. The failed prototype is not accepted evidence.
- [x] **FIX / ADDRESSED** — explicit source seams change only data acquisition and forwarding, keeping the current walk, bounded depth, module over-approximation, namespace ambiguity, tenant derivation, predicate markers, admission vocabulary and default current data path. Provider reads only own regular Rust src/SQL migration Git blobs through ls-tree/cat-file, no old TSV/Python object. Complete read501/write489 source populations have fixed aggregate SHA25614bc2cebb82da3d6bdf101c0cd041207d68346d5aa50d7004c3cd9d9d0aca4bb/8e888ea3a0e413abe69a990af360e900646f2a0540311219df0a916d9b13527f. Six detector bytes are independently pinned; changes need explicit re-adjudication. Missing/ambiguous/shallow sources, bad membership/mode/object, changed data or detector bytes refuse. Fresh CLI writes rows only to stdout; generated destinations stay under ignored target when redirected.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_registry_baseline_source.py consumes0,9 controls OK15.626s, and existing test_recruitment_census.py consumes0,36 controls OK0.010s. Cover fixed populations and R1130/R1119 distinctions, denied worktree Rust/SQL/TSV reads, only four declared Git operations, full identity byte/member/mode changes, malformed/missing/ambiguous/shallow history, linked/duplicate/damaged Git source objects, changed/missing/linked detectors before Git/collection, native Git pathspec equivalence, same-source added-reader discrimination and precise/unresolved namespace arms. Separate actual source probe consumes0 and reproduces all31/44 rows exactly against independent HEAD/worktree witnesses at target/registry-baseline-source-5aesb1pk/; default live baseline_rows(collect()) remains identical too. No implementation edit follows these passing checks.
- [x] **STATIC REVIEW / LOCKSTEP** — actual indexed/current comparison to POLICY0100 finds only registry_baseline_source.py added in both flat namespaces, no removed names, unchanged107/50 runtime source closures and all five review instruments. AST import/standard-library comparison finds no shadowed name. Record scoped POLICY0101 mailbox review, retain immutable POLICY0013 guest review and every runtime/build/source guard. This is static review only. Update Annex A, canonical policy, tree/index and MEMORY; derive book views, review complete staged authored diff and run normal commit gates before .2. No cross-repository write or native/memory-intensive job.
- [x] **OWN NEXT DEFECTS** — actual default shared-write check with only unavailable baseline returns0 over82 real routes and claims matching baseline; .2 owns fail-closed default behavior while preserving explicit controlled comparison semantics. Annex C still calls R0724's43/22 the current total/precise population despite R1119's adjudicated44/23; .2 corrects those current clauses while preserving historical records. Both findings are scheduled P1 before publication.
- Commit: REASONBRAID-POLICY-0101 (leaf GENERATED-ARTIFACTS.3.2.5.3.1).

## Change record — GENERATED-ARTIFACTS.3.2.5.3.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0102 | Remove generated registry baselines after fixed-source drift-gate migration
- Behavior: Both default census baseline loaders reconstruct fixed R1130/read and R1119/write rows through the checked source provider. Exact-set drift, tenant derivation/predicate markers, write admission/arm and unknown-reach guards remain. Default unavailable source now refuses; explicit programmatic path/list/no-comparison controls remain distinct and truthfully labelled. Remove/ignore both TSV bodies; preserve every authored comment as canonical prose, correct stale book writer figures and the reader's false runtime-SQL coverage claim.
- Limits: Focused Python/source/lexical checks, no Rust/PG/native effect, guard-retention or full CI qualification. Fixed epoch sources and detector rules remain separately authenticated. Prior dated measurements are preserved judgments, not fresh historical replay; older lineage and published/unpublished history remediation stay .4.1/.4 before publication. Authored per-row verdict ledgers remain unchanged.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — original load_baseline consumes mechanically serialized TSV bodies. Shared-write baseline_drift(None) intentionally means no comparison, but default check also accepted that value and returned0 over82 real routes, falsely claiming a match. Preserve the explicit control seam and close default absence before drift comparison. Read introduction also claims no runtime-fragment SQL exists and its controls establish that absence, contrary to its own preserved tenant_export/predicate-fragment notes. Annex C still calls old43/22 the current population despite the R1119 actual Handle-grant audit producer and adjudicated44/23. All three encountered defects are owned and fixed here.
- [x] **FIX / ADDRESSED** — default loaders call the shared read/write profile, never the worktree or stored output; explicit local paths retain their previous parsing/order for programmatic controls. Both gates catch unavailable/damaged source and refuse; shared-write default None returns1 while explicit None retains the controlled classifier-only behavior and prints comparison explicitly disabled. Existing set/unknown-route logic is unchanged. Renew the six-detector source pin to81179f154c4cf08aba5afa5371a0deec3fc558e6df3ce9a5d013f848e552d8c8 after reviewing only loader/error/report/doc seams; fixed501/489 data-source identities remain unchanged. Move all original authored comments without mechanical body rows into docs/registry_baseline_adjudications.md. Correct current book44/23, qualify original R0724 observations as historical and state actual lexical blind spots.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_registry_baseline_source.py consumes0,15 controls OK15.474s; existing test_recruitment_census.py consumes0,36 controls OK0.009s. Retain all nine fixed-source controls and add real default profile dispatch, missing/changed/unavailable source refusal without false success text, read add/remove/same-count-key/predicate drift, write route/admission/table/arm drift and unknown reach, plus explicit comparison parsing/order/no-comparison separation. Actual canonical default CLI read and write each consume0 permanently absent:31 tables unchanged;82 classified mutation routes,23 precise global writers,9 identity-only across10 tables,residue0 matching the fixed adjudicated baseline. Actual reproduced writer default with only load_baseline=None now consumes1 over the same82 routes, no success claim. Separate actual subprocess stdout/stderr/status reports remain ignored under target/registry-baseline-source-5aesb1pk/. Census and source-provider implementations remain unchanged after these checks; the later route-adjudication addition has its separate checks below. No native/full verification is claimed.
- [x] **AUTHORED CUSTODY / REMOVAL** — independent HEAD/worktree witnesses agree on full read9369 bytes SHA256cc0a6d0885a6a86345a6f44e6a406f97481f1723ca2631f0358aa3ff69241b8a and write8519 bytes SHA2564ffdcd46bde65752dd56852862452743eb5c030e803b2ed96870ee5198d4075c. Actual preservation check finds the complete original ordered comment text in the new canonical document after removing only the old comment-prefix syntax. Old files stay absent; exact ignore destinations and complete staged deletions must match both witnesses/HEAD before commit. Foundation .1 already established every31/44 row's exact reconstruction; changed loader/error/prose seams preserve the detector algorithms and fixed data epochs.
- [x] **LOCKSTEP / NEXT** — canonical policy, original registry decision's current storage clause, both affected book annexes, new canonical notes, tree/index and MEMORY describe the same default fixed-source contract and historical/runtime limits. Close both baseline children and classification/migration3 parents; next is2.6 current response strictness, then historical retrieval/remediation4.1/4 and deferred full verification6. Earlier metric lineage replay is explicitly added to4.1. Derive book views, review complete staged authored/deletion diff, run complete-index artifact/acceptance and normal hooks, clear brief and verify clean before pivot. No cross-repository write, submodule implementation inspection or memory-intensive job.
- [x] **NORMAL REFUSAL / DOCUMENT GOVERNANCE** — first normal commit completes the full instrument bank and both census control modules but refuses an unrouted canonical note and duplicate pending2.6 frontier rows. Read local README policy, route schema/evaluator and adopted containment contract. Add reader_navigation route plus matching authored ceiling adjudication: reviewed204 lines/12583 bytes, exact ceiling with no append headroom, current guidance overwritten and new scope judgments routed to the existing decision collection. No existing ceiling is raised. The route text initially spells status/history, which the documented path-shaped closure treats as a destination; spell those ordinary words without a slash. Final README closure consumes0, actual route checker consumes0 with33 assertions/37 rows, route self-test consumes0 with42 controls, and frontier checker consumes0 after removing/renumbering the superseded row. The actual ceiling evaluator passes12583 bytes and refuses a private12584-byte copy. Census implementation/fifteen+36 passing controls remain unchanged. Retry all normal hooks; no bypass.
- Commit: REASONBRAID-POLICY-0102 (leaf GENERATED-ARTIFACTS.3.2.5.3.2).

## Change record — GENERATED-ARTIFACTS.2.6

- Change record: 2026-11-19 | REASONBRAID-POLICY-0103 | Align current enrollment and rotation responses with the strict core
- Behavior: Current8 enrollment/rotation schemas now forbid unknown root fields. Rust enrollment validates original raw response text with the mirrored strict NodeEnrollResponse, then returns its existing JSON value without normalizing optional absence or timestamps. Unknown/duplicate core fields and malformed required values refuse. Rotation retains its original strict reader. Preserve current field vocabulary, serialized server bodies, extension slot,8/7 window and every frozen5/6/7 contract.
- Limits: Four actual client HTTP controls use a local response-only stub; it validates no enrollment token, certificate trust, issuer, server signature, PostgreSQL effect or live version window. Focused schema comparison/export is not full server/old-runtime/rollout qualification. Four pre-existing node dead-code warnings remain owned by6.1; no new warning is added. Static guest source review renews no protected native guest/action qualification or authority. Full verification remains6.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — server response types derive Serialize/JsonSchema without a strict container; current schemas therefore allow extra properties. Node rotation is already typed/strict, but enrollment returns directly parsed Value, accepting unknown core and collapsing duplicate fields. Read actual methods/server serializers, both current/frozen declarations, ADR-036 and source-only/version decisions, ROADMAP9.5/19.1/20.10/21 and affected book contracts. Initial one-worker test compiles but all four sandbox listeners refuse Operation not permitted, which establishes no behavior. Authorized loopback replay returns native101:2 pass/2 fail, proving enrollment accepts forged_authority and duplicate node_id while rotation already refuses and valid JSON remains exact. Before logs are retained locally at target/channel-response-strictness-y5hg5erz/.
- [x] **FIX / COMPATIBILITY** — enforce ADR-036 section2's already-required strict core, not a new vocabulary or version. Add the mirrored public node response DTO/re-export; parse Box<RawValue> through the unchanged common response parser, validate its original text before generic JSON conversion and return the original Value. This preserves duplicate evidence, omitted/null options, timestamp representation, both public method signatures and existing redirect/server/transport errors. Add strict schema attributes only to the two current server responses; their serializer bodies/field sets/types/meanings stay unchanged. Complete14-envelope comparison permits exactly root additionalProperties=false for those two current publications and nothing else; keep the work-item comparison. Preserve archived publications rather than retroactively tightening7. Correct the affected stale schema-module comment saying historical storage migration is pending. No dependency change; raw_value was already declared.
- [x] **NO REGRESSION / FOCUSED CHECK** — actual canonical cargo test -j1 -p reasonbraid-node --test channel_response_strictness -- --test-threads=1 consumes0: test result: ok.4 passed/.01s after14.83s build. Both enrollment APIs reject planted unknown fields; duplicate/wrong-type/missing required core refuses; valid optional absence/null, namespaced extension and offset timestamp retain the original Value; rotation's actual HTTP reader refuses its planted field before fake key material decoding. cargo test -j1 -p reasonbraid-server --lib node_channel::published_schemas::version_8_preserves_version_7_envelopes_and_frozen_payloads -- --exact --test-threads=1 consumes0:1 passed/.00s after1m36s build. Actual ignored current schema writer consumes0:1 passed/.01s. All use project_env; one native build at a time. Host memory_pressure free52→53→56→51 percent, stable with headroom. No broad CI/PG or runtime matrix is run.
- [x] **EXPORT / HISTORICAL CUSTODY** — compare all16 current exports and full identities of46 frozen exports with independent before-writer local witnesses. Exactly enroll-response.schema.json and rotate-response.schema.json change, each only adding root additionalProperties=false; every other normalized schema value is equal. Other14 current files, all46 frozen files and all3 archived source profiles remain byte-identical. Reports and witnesses stay ignored under target/channel-response-strictness-y5hg5erz/. This is current export plus preservation, not a new historical server replay. No Rust/schema implementation edit follows these focused passing checks.
- [x] **SCOPED SOURCE REVIEW** — actual original guest guard consumes1 on exactly channel.rs/lib.rs/new channel_response_strictness.rs. Full indexed comparison to immutable POLICY0013 confirms only those two changed node sources, one added HTTP test, no removals (518→519), unchanged remaining Rust/Python/SDK inputs, original premise declarations and both review instruments. Both mailbox profiles retain POLICY0101 with unchanged107/50 sources, namespace, declarations and all five instruments. Read complete staged repair and record scoped POLICY0103 guest review; preserve immutable POLICY0101 reason. This is static review only, preserving every protected runtime/selection/admission guard. Actual guest guard consumes0 for519 sources at POLICY0103 and mailbox guard consumes0 for107/50 sources at unchanged POLICY0101; formatter check also consumes0. Their static-only output explicitly grants no runtime permit.
- [x] **LOCKSTEP** — update protocol table's version-carrier description, current response examples/strictness, node guide and qualification review; preserve actual pending native-window limits. The source-only canonical decision and its authored index record the repair. The same touched index still says catalog migration and mailbox custody migration are pending, contrary to their canonical all-ten-complete and build-generator records; correct both adjacent summaries while retaining historical/runtime qualification limits. ADR-036 gains a dated follow-through applying its existing rule without rewriting old dated publication observations. Current exports stay ignored/untracked. Final source guards, book derivation, complete staged authored diff review, complete-index artifact/acceptance and normal hooks precede commit/brief-clear/clean boundary and historical retrieval4.1. No cross-repository write or submodule implementation inspection.
- Commit: REASONBRAID-POLICY-0103 (leaf GENERATED-ARTIFACTS.2.6).

## Change record — GENERATED-ARTIFACTS.4.1.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0104 | Retrieve complete authored ledger predecessors by their existing content identities
- Behavior: New read_ledger_history.py --ledger changelog/dev-notes/live-status reads the current canonical footer, retrieves only its declared authored blob, and checks full SHA256/byte/newline/dated-record identity before emitting original bytes. Legacy commit notices work even when their commit address cannot resolve; the new content-command grammar is also checked. No shell command from a notice is executed and no commit map is introduced.
- Limits: Immediate predecessor retrieval and source preservation preparation only; no filtered candidate, history/ref/object write, purge, publication, old Python execution or historical native replay. The declared blob must remain available. Notice/producer migration and ordinal100 repair stay4.1.2; all-chain/post-filter preservation and historical availability remain4.1.3/4.1.4/4. Full qualification remains6.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — actual canonical read-only Git probe shows all three footers already declare complete authored blob IDs and independent SHA256/size/line/record facts. Native legacy commit reads and direct blob reads agree at94849/74685/54145 bytes. Rewriting commit ancestry can invalidate the displayed command without changing these authored bytes. Keep content identities instead of deriving a versioned old-to-new commit map. Current local origin/main is521c9c30; this is a local tracking observation, not fresh remote state. Evidence stays ignored at target/authored-ledger-history-bejoe99n/.
- [x] **ADDRESSED / FIX** — bounded2MiB canonical regular same-volume notice reads reject ambiguity, links, unsupported grammar and concurrent file changes. Require a40-hex blob of the exact declared bounded size before reading, then authenticate every byte and full content fact. Disable replacement objects and submodule recursion; Git reads have finite timeouts. CLI refuses before partial stdout. Actual public entries reproduce all three complete independent legacy snapshots; deliberately replacing the legacy commit address with an unavailable value still reads the exact authored blob without any commit lookup.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_read_ledger_history.py consumes0:9 tests/1.216s. Actual three public entries and real Git wrong-type/missing-object refusals; legacy/new command agreement; wrong ledger/unsupported/duplicate/missing notice grammar; invalid identity/types/bounds; size/digest/line/record/truncation faults; missing/symlink/oversized/encoding/read-race notices; error/usage/no-partial-stdout controls all pass. No producer behavior changes or broad verification run.
- [x] **SCOPED SOURCE REVIEW** — old actual mailbox guard consumes1 for the new namespace entry. Complete indexed comparison to immutable POLICY0101 adds only scripts/read_ledger_history.py, removes nothing and preserves107/50 source closures, literal contracts and all five instruments. AST import/casefold/stdlib checks establish no shadowing or runtime-closure entry. Guest POLICY0103 retains all519 exact inputs/declarations/both instruments. Record new mailbox POLICY0104 review with this staged owning record; retain the immutable guest review. Actual final mailbox guard consumes0 for107/50 at POLICY0104; guest guard consumes0 for519 at unchanged POLICY0103. Static source review grants no native/runtime authority.
- [x] **LOCKSTEP** — book historical-reading guide documents all public ledger choices, exact output checks, refusal behavior and the requirement to preserve authored objects; current legacy notice migration remains explicitly pending. Tree/index/MEMORY advance to4.1.2 only after complete staged review, artifact/acceptance, normal hooks and brief-clear/clean boundary. All data stays ignored, root-derived and same-volume; no other repository/submodule write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0104 (leaf GENERATED-ARTIFACTS.4.1.1).


## Change record — GENERATED-ARTIFACTS.5.1

- Change record: 2026-11-19 | REASONBRAID-CLEANUP-0018 | Complete the due guarded daily artifact review
- Behavior: Refresh the daily clock after the unchanged published driver/public guards inspect PostgreSQL, browser/console fixtures, all six Rust output roots and top-level bin/log names. Preserve everything because no disposal is established100%-safe. Continue historical retrieval work after a clean maintenance commit.
- Limits: Read-only guard decisions and filename listings, not payload integrity, a full-volume audit or runtime/historical qualification. No generated evidence is committed; no cargo clean/manual cluster deletion or other-repository write.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — previous cleanup2026-11-18T20:43:02Z becomes24 hours old during POLICY0104's normal workflow. After actual3f2e393f hooks0/brief0/untracked/clean boundary, own this daily leaf before running the published November8 recipe with its unchanged November6 driver, canonical project_env and required read-only native process visibility. Exclusive fresh output target/cleanup_2026-11-19/review-wklikup6/ keeps all project data ignored/root-derived/same-volume.
- [x] **ADDRESSED / ACTUAL REVIEW** — all four native receipts consume0 with empty stderr. PG guard reports386 kept/0 retirable/no stray in declared depth2 populations; inspect every KEEP classification:130 cited/256 already reduced. Browser22 plus console18 hold zero reproducible payload/zero reducible fixtures. All six legacy/current Rust roots exist; cache listing2361 bin paths and top-level2610 paths (2609 logs/1 bin) are NUL-terminated and retained because names alone establish no safe deletion. Removed0 paths/0 bytes. Completion 2026-11-19T20:45:45Z.
- [x] **NO REGRESSION** — independent complete readback verifies all four actual stdout/stderr lengths/full SHA256, empty stderr, exact listing extents and guarded zero-candidate summaries. Scope records actual starting HEAD and three unchanged driver/guard source hashes. Existing cited crash-recovery receipt remains protected; no PID signaling, guard/recipe change or broad suite is needed. Reports/receipts stay local at the cited ignored destination.
- [x] **LOCKSTEP** — overwrite only the latest docs/ARTIFACT_CLEANUP.md entry and update this task/MEMORY. Book review derives the same concise record; established cleanup behavior/protection guidance stays accurate. Complete staged review, artifact/acceptance and normal hooks precede brief-clear/clean boundary and resume4.1.2; full verification remains6.
- Commit: REASONBRAID-CLEANUP-0018 (leaf GENERATED-ARTIFACTS.5.1).


## Change record — GENERATED-ARTIFACTS.4.1.2.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0105 | Continue ledger rotation ordinals through100 while refusing damaged chains
- Behavior: Preserve word labels1..99 and use canonical numeric labels from100th onward. Validate exact positive integer/label types and suffixes; refuse dangling word suffixes, numeric aliases for old word labels, leading zeros, wrong suffixes and invalid types. Continue exactly one existing notice; bootstrap only a footerless ledger, never a damaged/ambiguous chain. Refusals return1 before writing with LEDGER-ROTATION: REFUSED.
- Limits: Focused parser/render/public private-file controls with source/metrics mocked, not a live rotation, full historical chain audit, post-filter preservation, native product qualification or full CI. Current canonical ledger bytes/thresholds remain unchanged. Exact public preview accounting is next4.1.2.2; blob notice migration4.1.2.3, historical availability/history plan4.1.3/4 and full verification6 remain separately owned.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — actual canonical new controls consume1:18 tests/.071s,11 failures/27 errors. Finite tens20..90 lookup raises KeyError100 and larger values; the letters-only notice regex misses numeric labels, so --bootstrap silently restarts a malformed existing chain in private files. ordinal_index also accepts twenty- as20 through empty UNITS[0]; invalid formatter/parser types raise inconsistent native exceptions. Complete first native output is retained at target/script-controls-failures/failure-vobns0ft/. All reproductions are isolated under target and no live ledger is changed.
- [x] **ADDRESSED / FIX** — add numeric ordinals with explicit English suffix rules from100 onward while keeping all old word declarations unchanged. Numeric parse requires full canonical round-trip; old words require a nonempty recognized unit suffix. next_ordinal validates the existing footer's one canonical notice before continuing or considering bootstrap; damaged/multiple notices and restart attempts raise ValueError, caught by apply before its first write. Existing first/no-predecessor notice semantics remain intact. No schema/runtime/source-review marker change or old Python execution.
- [x] **NO REGRESSION / FOCUSED CHECK** — final canonical check_script_controls.py --run test_rotate_changelog.py consumes0:19 tests/.084s. All99 old round-trips and independent spelling anchors;18 numeric boundary/large-value examples including11/12/13 exceptions; invalid type/value/label refusals; actual public main/apply private-file99→100→101 progression and first-bootstrap admission/refusal; duplicate/damaged/malformed notices with/without bootstrap; original complete permanent snapshot/record reconstruction/zero-one-record safe-cut guards pass. Intermediate19/.080s pass preceded the final duplicate/damaged ordinary-continuation additions. No implementation change follows the final passing run.
- [x] **LOCKSTEP** — book historical-reading guide explains preserved word grammar, new numeric examples and bootstrap/damaged-chain refusals. Split parent4.1.2 into ordinal1, exact projection2 and notice migration3 before implementation; tree/index/MEMORY advance only after complete staged authored review, complete-index artifact/acceptance and normal hooks, brief-clear and clean boundary. Both canonical history retrieval and published rewrite hold remain unchanged; no other-repository/submodule write, off-volume output or memory-intensive job.
- Commit: REASONBRAID-POLICY-0105 (leaf GENERATED-ARTIFACTS.4.1.2.1).


## Change record — GENERATED-ARTIFACTS.4.1.2.3.1

- Change record: 2026-11-19 | REASONBRAID-POLICY-0106 | Bind ledger source metadata to one immutable complete Git blob
- Behavior: Capture one full commit, select its regular canonical ledger tree entry, require a bounded blob and verify its complete Git content identity before deriving raw-byte SHA256/newline/record facts. No newline normalization occurs. Share the existing2MiB limit and bounded-time binary Git primitive with the checked reader; allow only rev-parse/ls-tree/cat-file command families. Git/OS/timeout failures become source refusals before public preview/apply mutation.
- Limits: Current source identity/read-only integration, not a live rotation, historical native runtime replay, all-chain availability, filtered history, full CI or publication. Current notices/owners remain unchanged until child2, whose exact lineage is recorded before edits. The source-only/publication holds and original native guards remain intact; no source-review/runtime authority or production threshold change.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — native0 controlled driver target/ledger-source-identity-yyz2y29w/before.json invokes the original head_identity under advancing symbolic HEAD responses. Its actual three calls read HEAD, HEAD:CHANGELOG.md blob and HEAD:CHANGELOG.md text separately, declaring blob6384cfe4015fde906a0025c869acbfe774826cb8 with the SHA256 of different bytes. Original helper also ignores native statuses and uses text-mode stdout. No real Git refs/objects are written; this is a controlled consistency reproduction, not an observed concurrent production incident.
- [x] **ADDRESSED / FIX** — one HEAD resolution precedes immutable ls-tree/blob lookups; reject noncanonical paths, nonregular/duplicate/wrong tree entries, wrong type, malformed/empty/oversized size, truncated or content-ID-mismatched body, invalid UTF8 and NUL. Check size before body allocation and retain literal newline bytes. Read-only command allow-list, replacement/submodule controls and30s per-command timeout are shared through git_bytes; read_ledger_history retains its public git/MAX_BYTES names while delegating to that one implementation/limit. No historical Python or generated map input.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_rotate_changelog.py consumes0:35 tests/.373s. New controls bind exactly one symbolic HEAD plus immutable object calls, preserve CRLF and complete facts, compare all3 actual sources to independent Git commit:path readbacks, reject type/path/tree/size/body/encoding/native-error/timeout/non-read-command faults and preserve both public entries' original files on source failure. The existing28 rotation/target/status/ordinal controls remain green. Directly affected canonical test_read_ledger_history.py consumes0:9 tests/1.291s, including all3 actual predecessor CLIs and source/grammar refusals. No implementation change follows these passing checks.
- [x] **ACTUAL ENTRY / PRESERVATION** — default source provider returns complete current94960/69374/49924B ledgers from immutable fd887dce0e6c47d30fb93f599fdfd4d23644dcdd. Independent native Git readbacks and working-file bytes agree on each complete body/digest. Actual canonical live-status --plan GENERATED-ARTIFACTS.4.1.2.3.1 consumes native0 with empty stderr; all3 working hashes and HEAD stay unchanged. Accepted facts/streams bind producer SHA2567cd7332d1455609629e2a0bd20a058e99efee19104dd6b3b65d8ce2871da199a and reader SHA25675e22c183702ef466020031c514fba0eb3ad6b42f8a2d17f99bc19202a62cd2a under ignored target/ledger-source-identity-yyz2y29w/. No live ledger edit or ref/object mutation.
- [x] **LOCKSTEP** — build annex explains immutable raw source identity, finite source bound and refusal behavior. Split source foundation from notice/owner migration before implementation; preserve the latter's reviewed full-subject owner lineage. Tree/index/MEMORY advance to child2 after complete staged authored review, complete-index artifact/acceptance, book derivation, normal hooks and brief-clear/clean boundary. Existing flat filenames/runtime source closures and review instruments are unchanged; no review marker renewal, other-repository/submodule write, off-volume output, memory-intensive job or push.
- Commit: REASONBRAID-POLICY-0106 (leaf GENERATED-ARTIFACTS.4.1.2.3.1).


## Change record — GENERATED-ARTIFACTS.4.1.2.3.2

- Change record: 2026-11-19 | REASONBRAID-POLICY-0107 | Retrieve current and future ledger notices by authored blob identity
- Behavior: Current three notices and future rotation output use replacement-disabled blob retrieval. Correct current owners from the unique introducing commit and actual task lineage recorded in this leaf. Preserve every dated/permanent byte, ordinal and predecessor fact. Checked reader accepts preferred and unflagged blob commands plus legacy commit notices without resolving their old commit addresses.
- Limits: Current metadata migration and focused retrieval/producer controls, not a live rotation, all-chain preservation, historical native replay, filtered history, full CI or publication. Original footer prose about earlier checks is preserved historical reporting, not new certification of those checks. All referenced authored blobs must remain available; historical source and identity planning remain4.1.3/4, full verification6. Actual default preview of these edited notices requires their committed HEAD source; read-only confirmation follows the normal commit boundary.
- Documentation: current
- [x] **ROOT CAUSE / OWNER ADJUDICATION** — all3 old notices display the unrelated silent fallback SIGNOFF-REPAIR.11.4.1.6. Unique complete ordinal introductions and exact whole-footer equality establish R0874/cdc46aa5 CHANGELOG, R0884/3cc04636 DEV_NOTES and R1452/ced826da LIVE_STATUS actual owners, as recorded above. Correct metadata only; keep original authored source objects and original rotation ordinals92/44/57.
- [x] **ADDRESSED / FIX** — future renderer emits git --no-replace-objects cat-file blob OID # LEDGER.md and describes the authored blob. Parser supports that exact command plus both existing read-only grammars. Three live notices change only owner, source wording and retrieval command; no record retirement or history/ref rewrite. Migration uses same-volume atomic replacements with before bytes retained under ignored target/ledger-notice-migration-v0pwa070/.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical producer controls consume0:36 tests/.307s, reader controls0:9 tests/1.246s and rotation self-test0:44 controls. New producer/reader integration binds generated command and complete source facts. Reader tests explicitly construct legacy/unflagged/flagged forms, unavailable legacy commit and wrong-ledger/unsupported-command mutations, so migration cannot make those checks vacuous. Independent actual Git blob readbacks still match all3 complete CLI outputs. Initial new producer control refused the old format (36 tests/.289s native1) at target/script-controls-failures/failure-z8rhluyg/.
- [x] **PRESERVATION** — native0 independent follow-through verifies each live file equals exactly the three intended replacements, complete prefix bytes unchanged, Notice facts equal, full predecessor SHA256/body exact, next ordinal equal and permanent section equal. Predecessors remain94849/74685/54145B; live sizes become95017/69435/49977B. Migration verified.json records concise full identities, original owner introductions and byte/prefix facts. An initial supplementary probe used the wrong helper signature and returned TypeError before reading a body; corrected read_blob call consumes0 for all3. No product failure or file mutation arose from that probe.
- [x] **LOCKSTEP** — about/history guide and build annex now show blob retrieval, checked-reader behavior and historical limits. Close notice/source parent3 and migration parent4.1.2; advance tree/index/MEMORY to pending4.1.3 after complete staged review, complete-index artifact/acceptance, book derivation, normal hooks and brief-clear/clean boundary. Existing flat source namespace/review markers, runtime authority and ledger caps stay unchanged. All output stays ignored on this volume; no other-repository/submodule write or memory-intensive job.
- Commit: REASONBRAID-POLICY-0107 (leaf GENERATED-ARTIFACTS.4.1.2.3.2).


## Change record — GENERATED-ARTIFACTS.4.1.3

- Change record: 2026-11-19 | REASONBRAID-POLICY-0108 | Retrieve original adjudication source through explicit authored history
- Behavior: Add --source-history FULL_COMMIT to the original adjudication recipe, default HEAD. Capture one immutable tip for both base/authored selections, require exact DOC0304 and R0759 unit/leaf subjects and record that tip with both resolved revisions. Shared source resolver accepts exact full subjects or an unambiguous bare unit, with fixed-string queries and complete commit identities; absent/ambiguous/invalid selections refuse. No checkout/ref change or fallback search of other refs.
- Limits: Authored source retrieval/reconstruction and standalone archive mechanics only, no Rust compilation, PostgreSQL, native listing, current native bank, historical source/build/schema/custody restoration, full historical replay, filtered history or publication. The historical initializer still requires exact original BASE and complete prior banks; its guard remains unchanged and it cannot consume a current checkout as an original replay. Exact native restoration remains unavailable/unclaimed and is part of4.1.4 preservation planning/6 verification. Preserve all old banks/readers/native guards; source success renews none of their authority.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — actual native merge-base returns1 for R0759/42f4523c4230b50311725671749488bc6b2067c6 as ancestor of BASE/c77b0cd28e028791a6f1bf3bc00a092f09ca43c8; actual BASE log returns zero R0759 matches. Current authored fixture is33790B/SHA256b88ad605f49711dbd3715a13bc9ba1a164fa6ae8defcac58ff990a390699c845; unchanged original prefix is23758B/SHA256f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c. before.json under target/adjudication-source-history-tdxliex0/ records actual source facts. Initial new API control consumes1:4 tests/.093s/one unexpected-history TypeError at target/script-controls-failures/failure-sd69_bao/.
- [x] **ADDRESSED / FIX** — explicit complete source-history commit selects later authored inputs independently of caller HEAD ancestry. Resolver validates selector grammar, pins its history and filters complete commit/title records for exact unit or unit/leaf prefix, preserving ambiguity refusal. Recipe driver pins one history for both selections and records it; adjudication configuration names both complete subjects. Existing default commands still use HEAD and source bytes/formatting/mechanics remain unchanged. No copied source snapshots or generated catalog/map input is introduced.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_admin_adjudication_recipe.py consumes0:5 tests/1.930s, including actual API/CLI explicit later-history reconstruction, original-BASE absence, exact whole patch/source, six complete states, overwrite/no-mutation and invalid selection/usage refusals. Canonical test_admission_predicate_comparison.py consumes0:5 tests/.001s, including exact full-subject selection amid another epoch, bare ambiguity/missing/malformed records, immutable queries and invalid history/subject pre-launch refusal. Directly affected default test_adjudication_source_preparation.py consumes0:9 tests/22.301s, preserving actual broad projection, exact original patch/91 outcomes, predecessor pair/custody/reader/refusal behavior and native no-write guards.
- [x] **ACTUAL ENTRY / HISTORICAL LIMIT** — canonical public recipe with explicit a67a160ef077a01fe79e49d7c85bc6c73744975a source history consumes native0/empty stderr; saved source/receipt reconstruct25267B/SHA256b34388a7a4c991f07f1f70e0d346e99ca2e138217f6afaaf32b6b9b347d93ff0 and all six states. Actual historical prepare on current HEAD consumes native1 at its original HEAD==BASE assertion, before stdout/output mutation. Eight selected source/native-bank files and HEAD remain hash-identical. Actual commands/streams/accepted.json stay ignored under the same target directory. This explicitly establishes retrieval and guard refusal, not successful full native restoration.
- [x] **PRIOR NOTICE FOLLOW-THROUGH / LOCKSTEP** — POLICY0107/a67a160e normal hooks consume0/227s, brief0/untracked/clean verified before this leaf. Actual three committed-source public previews then consume0/empty stderr (86573/67056/49335B candidate sizes), with all live hashes and HEAD unchanged; no apply. Update canonical adjudication recipe guide and authority book with explicit history usage, ancestry root cause and exact replay limits. Tree/index/MEMORY advance to pending4.1.4 after book derivation, complete staged review, artifact/acceptance and normal hooks, followed by brief-clear/clean boundary. All outputs remain ignored/root-derived/same-volume; no other repository/submodule write, source-review marker renewal, memory-intensive job, history rewrite or push.
- Commit: REASONBRAID-POLICY-0108 (leaf GENERATED-ARTIFACTS.4.1.3).


## Change record — GENERATED-ARTIFACTS.4.1.4.1

- Change record: 2026-11-20 | REASONBRAID-POLICY-0109 | Preserve exact historical source selection across commit identity changes
- Behavior: Verify both actual DOC0311 leaves through the maintained shared resolver and preserve bare-unit ambiguity refusal. Resolve adjudication's frozen lexer by complete DOC0304 subject and require its full9728B/SHA256 identity before selecting the unchanged six pure functions. The new retrieval control now derives original BASE from that same complete subject. No frozen native epoch guard is changed.
- Limits: Focused current source retrieval/projection and bounded lexical identity inventory, not filtered-history execution, complete fixed-reference discovery, full native restoration, historical runtime replay, broad CI or publication. The inventory covers tracked regular py/sh/rs/toml/yml/yaml/json source and exact40-hex literals; it excludes Markdown history, abbreviations and dynamic references, which remain preservation-plan work4. Current source success does not renew historical native banks/guards. All actual post-filter checks remain pending.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — actual full subjects distinguish b7709ada7db55dbe2cfc2b7aa017c1772c056716 / PEER-COLLAB.4.3.2.2.2.3.37.2 from b2fe0540deea92e51fd19b8465e528d87504022c / PEER-COLLAB.4.3.2.2.2.3.4 despite shared DOC0311. Existing checkpoint provider already uses its full subject and complete13488B source identity; retain it. Current adjudication projector still directly reads git show c77b0cd2:lexer. A module-local controlled unavailable-address read makes the original project raise CalledProcessError128 at exactly that legacy call; no real ref/object changes. target/history-selector-review-wvkx648g/lexer-before.json records the controlled boundary, not an actual missing Git object or native128 result.
- [x] **ADDRESSED / FIX** — lexer_source resolves exact DOC0304 and reads only its regular authored lexer blob. Complete9728B/SHA2564d48e90439526cbfa82ad1533660ca20743dad6802e6f832ef9c5f8b845640cd must match before AST helper selection. Changed/missing source refuses, module-level historical writes remain unexecuted and existing source/projection semantics remain exact. Tests use the logical BASE subject and independently verify each real DOC0311 resolved commit's full native Git title; no commit map or source snapshot is versioned.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical test_admission_predicate_comparison.py consumes0:6 tests/.144s; actual two-leaf resolution and bare ambiguity plus prior grammar/epoch controls pass. test_admin_adjudication_recipe.py consumes0:5 tests/2.267s with logical BASE and exact original source/patch/six states. Existing test_run_checkpoint.py consumes0:11 tests/1.198s, including complete original eight commands, actual ambiguity, guarded AST/refusal and retained verifier source contract. Stable final test_adjudication_source_preparation.py consumes0:10 tests/55.860s, including moved-commit source boundary, complete lexer change/missing refusal and all original exact source/patch/91-outcome/custody/native-no-write checks.
- [x] **VERIFICATION DISCIPLINE CORRECTION** — initial ten-control run consumes1/75.719s with the expected missing-new-API error plus a producer-custody refusal: the implementation was edited before that earlier run completed. Its mixed inputs invalidate it as before/after proof. Preserve failure-j6sbbbaf under target/script-controls-failures/, stop editing, consume both actual results and accept only the final stable10/native0 above. The custody guard correctly detected the in-flight producer change; no instrument is relaxed and no old bank amended.
- [x] **FIXED IDENTITY INVENTORY / OWNERSHIP** — native0 read-only scan covers1656 tracked regular source files,43 prior exact40-hex occurrences in30 files,32 unique values:21 available commits,6 authored blobs,5 missing synthetic/sentinel values. Inspect every context and all commit-use references. Four schema-origin commit citations and fcntl's historical origin metadata are distinct from native Git/BASE contracts; missing values are explicit synthetic URL/store/publisher/CI sentinels, not missing project dependencies. Removing the active lexer lookup leaves42 occurrences/29 files, same32 values. Historical checkpoint/prune/window/adjudication/documentation validators still contain original epoch lookups/guards; preserve their source and explicitly carry restoration/post-filter decisions into4.1.4.4/6. Full metadata stays ignored in fixed-identities.json/accepted.json; no generated inventory enters Git. Abbreviated/dynamic and Markdown references remain outside this bounded result.
- [x] **LOCKSTEP** — split parent4.1.4 into exact selectors1, older registry2, ledger custody3 and concrete plan4 before implementation. About/history guide explains both DOC0311 identities; authority/canonical adjudication guide explain logical frozen lexer and full identity/refusal/native limits. Tree/index/MEMORY advance to pending2 after book derivation, complete staged review/artifact/acceptance, normal hooks and brief-clear/clean boundary. Prior POLICY0108/813d833f normal hooks0/141s, brief0/untracked/clean verified before this leaf. No runtime source-review renewal, native epoch relaxation, memory-intensive job, cross-repository/submodule write, off-volume output, history mutation or push.
- Commit: REASONBRAID-POLICY-0109 (leaf GENERATED-ARTIFACTS.4.1.4.1).


## Change record — GENERATED-ARTIFACTS.4.1.4.2

- Change record: 2026-11-20 | REASONBRAID-POLICY-0110 | Establish older registry source availability without replaying generated baselines
- Behavior: Record exact authored source epochs behind the retained30/17,29/16,27/14,18/6 and17/0 table/residue claims. All five have readable own Rust/SQL sources and the four historical detector files. Resolve17/0 specifically to R0284/SIGNOFF-REPAIR.7.1.2.2.3 and its three-record residue definition. Current baseline profiles, rules and drift gates are unchanged.
- Limits: Source availability/AST import and explicit file-loader inspection only. No historical Python execution, old TSV/JSON input, generated row/count replay, native outcome, filtered candidate, broad CI or publication. These historical pairs are not current route counts. Exact old measurements remain unavailable/unclaimed as new evidence; preservation-plan4.1.4.4/4 must retain the authored inputs and6 owns any separately admitted exact replay. The current six-detector provider remains limited to R1130/read and R1119/write.
- Documentation: current
- [x] **ROOT CAUSE / LINEAGE** — inspect original authored writer source at all five named epochs. R0272/e4604ad, R0273/4c36840, R0274/d1ba384 and R0278/cc6e640 match the retained earlier table/residue statements. R0284/d29478a805a84dbd4469bf5eb903da1400825e32 contains the original explicit17/0 statement and ADJUDICATING_RECORDS with exactly the evidence, shared-registry and shared-policy-library decisions; the final residue movement changes its definition from one record to those three. Preserve the original judgments rather than recomputing them with today's detectors or reading old TSV rows.
- [x] **ACTUAL SOURCE AVAILABILITY / FOCUSED CHECK** — canonical python3 -B scripts/project_env.py python3 -B - source-availability driver: rc=0. Shared resolve selects exactly one complete unit/leaf subject per requested epoch. GitSources and AST-only historical_patch_support.python_sources with explicit binding/admission loader roots read exactly four own detector files at each epoch: shared-write, route-binding, admission and route-documentation. SourceTree reads each complete regular own Rust src/SQL migration population:190/192/193/194/196 files respectively, with full sorted membership/mode/byte SHA256 identities retained locally. Read all three explicit R0284 decision sources; earlier writers do not yet declare that three-record list. No old detector or generated catalog executes or supplies data. Full identities and scope/native_qualification:false/historical_measurement_replayed:false stay ignored in target/registry-history-availability-45pol9ll/availability.json.
- [x] **PRESERVATION / REPRODUCTION CONTRACT** — retain each full work-unit/leaf subject and the unchanged authored file versions, including all four selected Python sources, own Rust/SQL sources and the three R0284 decision records. Repeat with admission_predicate_comparison.resolve(root, full_subject), historical_patch_support.python_sources(view, shared_write_path, file_roots=(binding_path, admission_path)) and registry_baseline_source.SourceTree(root, revision), using the canonical launcher. This establishes accessible inputs, not old generated rows or runtime authority. Absent/ambiguous/changed sources must fail later candidate acceptance; no generated fingerprint catalog or old-to-new commit map is versioned. Existing canonical adjudication prose remains within its reviewed size ceiling and needs no repeated evidence append.
- [x] **LOCKSTEP / NEXT OWNER** — build annex states the exact logical epochs, table/residue meaning, four historical versus six current detectors and honest measurement replay limits. Tree/index/MEMORY advance to pending ledger custody3 after book derivation, complete staged review/artifact/acceptance, normal hooks and brief-clear/clean boundary. Prior POLICY0109/89a8c920 normal hooks0/175s, all four requested control banks0, brief0/untracked/clean verified before this leaf; accidental keypress recovery rechecks the same clean state and resumes PNT. All generated metadata stays ignored/root-derived/same-volume. No code/instrument/current baseline change, native bank amendment, memory-intensive job, other-repository/submodule write, ref mutation or push.
- Commit: REASONBRAID-POLICY-0110 (leaf GENERATED-ARTIFACTS.4.1.4.2).


## Change record — GENERATED-ARTIFACTS.4.1.4.3.1

- Change record: 2026-11-20 | REASONBRAID-POLICY-0111 | Verify complete ledger custody and trace the inherited changelog ordinal discontinuity
- Behavior: Account for all3993 complete historical canonical-ledger blobs and196 legacy commit/path and ledger/blob references. Verify all modern predecessor facts plus the32-state manual changelog and original live-status seal. Own the discovered compact-footer ordinal reset and schedule immediate current metadata correction3.2 from verified95 transitions. Historical source bytes and native evidence remain unchanged.
- Limits: Actual current-history content availability/lineage/fact audit, not filtered-history acceptance, proof that every past narrative assertion or runtime check is correct, a live rotation, full CI or publication. Current checked reader remains immediate-predecessor/modern grammar only; the manual changelog and first live seal use explicit old blob identities and available recorded facts. Preserve all old source/notice versions, including original mislabels. The current changelog still says92 until child3.2 corrects it to verified95; parent3 stays active.
- Documentation: current
- [x] **BOUNDED ACTUAL SOURCE AUDIT** — canonical project_env Python/native Git driver: rc=0. Initial host memory query consumes0 with53% free on24GiB; only one own bounded audit at a time, batches at most8MiB, no heavy native job. Native follow history finds no ledger renames. Pin15e1d8e47186fbc1b86d3b7f40208781f9bd6c2e and independently recheck fixed-graph metadata membership. Read and verify every complete blob's type/length/recomputed Git SHA1/UTF8/no-NUL/SHA256/newlines/dated headings: CH1402, DEV1079, LIVE1512 distinct bodies,3993 globally unique. Largest bytes95803/905695/620448 remain below the existing2MiB source limit. Full source metadata stays ignored under target/ledger-history-custody-e1qmwt3f/; no source snapshot is tracked.
- [x] **MODERN AND LEGACY SOURCE REFERENCES** — all805 CH,648 DEV and837 LIVE supported notice occurrences bind exact complete same-path historical predecessor facts with zero missing/fact mismatches. The34 unsupported LIVE versions share one unique first-seal footer, whose bold/comma size/line grammar and intentionally absent dated-record count differ from the modern parser; this is a known historical format boundary, not a current CLI failure. Separate native0 scan of every historical body finds196 unique full legacy commit:path references and196 ledger/blob pairs, all available/reachable in the pinned history and present in complete same-path blob sets. No old command is executed as shell text. Full metadata/refs/audit remain ignored; candidate must reproduce all authored blob identities.
- [x] **COMPLETE LEGACY FOLLOW-THROUGH** — canonical focused legacy driver: rc=0. The modern CH walk has63 notices30..92 and reaches the manual32 footer. All32 ordered labels32..1, distinct source states, declared blob IDs, published byte/record/SHA facts where present, and every complete earlier command list match independent Git readbacks. Thus32 manual plus63 compact transitions total95. DEV44 transitions reach its905695B original unsplit notes. LIVE56 modern transitions reach its first seal; direct source503127c660d42a0a4ef856156531168ea58ec3d7 is exact620448B/3184lines/SHA256ce9468cd0e82cf54a90464df89b14a6fe7c1dfe969072657a1d5a7db8e46869d and has no preceding notice. An initial follow-through used the wrong ordinal helper name and returned AttributeError after saving the complete reference report; corrected ordinal_index follow-through consumes0 without repeating the full source audit. Saved accepted legacy facts are in legacy-verified.json.
- [x] **ROOT CAUSE / OWNED DEFECT** — actual DOC0073/576deced5a8a347f66094397c111744bcc4280da removes the preceding manual32 footer and writes compact thirtieth plus the false claim that exact predecessor e1e8e435 holds a twenty-ninth notice. Its source commit91c8c0dd2c0ce5082ca153157df9ffa3981543be actually holds the32 manual references, and native introducing-commit diff/message establish the reset. The subsequent exact source chain increments30..92 correctly from that wrong starting label. No record/body loss is observed; metadata chronology is wrong by3. Log and immediately schedule3.2 before filtering or further rotation: correct current total95, describe its historically labelled91 predecessor, preserve all source facts and immutable original notices. Do not silently relabel old evidence or guess counts from current labels.
- [x] **LOCKSTEP / NEXT OWNER** — about/history guide states complete source availability, legacy grammar boundaries, actual ordinal finding and immediate correction owner without claiming post-filter success. Split parent3 into source/root-cause audit1 and immediate metadata repair2 while retaining its scope. Tree/index/MEMORY advance to pending3.2 after book derivation, complete staged review/artifact/acceptance, normal hooks and brief-clear/clean boundary. Prior POLICY0110/15e1d8e4 normal hooks0/147s, brief0/untracked/clean verified before activation. No product code/native bank/source-review/cap change, memory-pressure intervention, other repository/submodule write, history/ref mutation or push. Actual generated inventories/diagnostics remain ignored on this volume.
- Commit: REASONBRAID-POLICY-0111 (leaf GENERATED-ARTIFACTS.4.1.4.3.1).


## Change record — GENERATED-ARTIFACTS.4.1.4.3.2

- Change record: 2026-11-20 | REASONBRAID-POLICY-0112 | Correct current changelog ordinal from independently verified source lineage
- Behavior: Correct the current bold changelog label from ninety-second to ninety-fifth. Explain that DOC0073 reset thirty-two to thirty and the exact predecessor retains its historical ninety-first label (actual94). Preserve original owner, every ledger record, predecessor blob/digest/byte/line/record facts and all immutable old notices. Next ordinal parsing selects96. No new retirement occurs.
- Limits: Current metadata repair with focused reader/ordinal/preservation/runway checks, not new certification of old retirement/runtime assertions, historical narrative rewrite, filtered-history acceptance, full CI or publication. Full source audit remains pinned to its original revision; this adds one reviewed authored notice version. Actual default preview must read the corrected committed source, so committed-source preview/future96 candidate confirmation follows the normal commit before activating plan4.
- Documentation: current
- [x] **REPRODUCE / VERIFIED BASIS** — parent custody1 independently verifies32 complete ordered manual states and63 compact transitions, total95. Actual compact introduction DOC0073/576deced5a8a347f66094397c111744bcc4280da replaces a manual32 footer with30, and later notices increment30..92. Correction is derived from that complete content lineage, not inferred from current92 or a guessed offset. Original labels and source bodies stay available; canonical root cause remains in child1.
- [x] **FIX / PRESERVATION** — canonical project_env metadata driver: rc=0. Require current CH bytes exactly equal committed HEAD, save the original under ignored target/ledger-ordinal-correction-_dmvh3wj/, perform exactly one bold ordinal replacement and one predecessor-explanation replacement, then atomically replace on the same volume with original permissions after an unchanged-input check. Complete pre-footer prefix and Notice fields compare equal; source predecessor remains94849B/SHA256a1811738e2c450630bf5bfd39ce48af9a4931aee588c17ee762ff43ee6a36868. Current file grows95017→95093B (+76), keeping the unchanged96000B cap. All DEV/LIVE bytes stay unchanged.
- [x] **NO REGRESSION / FOCUSED CHECK** — canonical check_script_controls.py --run test_read_ledger_history.py consumes0:9 tests/1.337s, including all3 full actual predecessor CLI readbacks, legacy/current grammar and no-partial-output/source faults. Actual next_ordinal(corrected_text)==96; canonical rotate_changelog.py --check consumes0 with the corrected file. Current size95093 leaves907B against the measured872B next-entry requirement; no threshold increase or live apply. No producer/reader code changes or new mirror tests are needed for this reversible metadata repair.
- [x] **LOCKSTEP / CONTINUITY** — about/history guide states corrected95, historical91/actual94 predecessor, original reset, future96 and no-retirement/post-filter limits. Close child3.2 and complete source-custody parent3; tree/index/MEMORY advance to pending concrete plan4 after book derivation, complete staged review/artifact/acceptance, normal hooks and brief-clear/clean boundary. Prior POLICY0111/98d2dcff normal hooks0/125s, brief0/untracked/clean verified before activation. After this commit, run the actual committed-source preview and inspect its96 candidate without applying it, retaining full source/no-mutation checks. Generated witnesses stay ignored/root-derived/same-volume; no other repository/submodule write, source-review renewal, native bank amendment, memory-intensive job, history/ref rewrite or push.
- Commit: REASONBRAID-POLICY-0112 (leaf GENERATED-ARTIFACTS.4.1.4.3.2).


## Change record — GENERATED-ARTIFACTS.5.2

- Change record: 2026-11-20 | REASONBRAID-CLEANUP-0019 | Complete the due daily safe artifact review while Rust verification awaits RAM
- Behavior: Run the unchanged published driver/public PG/browser/console guards and all six Rust/top-level bin/log listings. Preserve all material because no disposal is established100%-safe; overwrite the latest cleanup clock and return to the existing P1 product verification task.
- Limits: Read-only guard decisions and filename extents, not payload integrity, full-volume audit, runtime qualification or authority to rewrite historical receipts. No generated output is committed; no cargo clean/manual cluster deletion/other-repository write. Product verification remains unrun pending quiet-window confirmation/fresh8GiB; cleanup supplies no Rust type/runtime evidence.
- Documentation: current
- [x] **ROOT CAUSE / REPRODUCE** — Last cleanup2026-11-19T20:45:45Z becomes24h old during R1474's normal workflow. Complete b1aec816 hooks0/316s, brief0/untracked/clean before owning this leaf. Director8 requires this daily review; director24 otherwise keeps history/donor administration deferred. Use the unchanged November8 recipe/November6 review.py and canonical project_env with necessary read-only native process visibility. Scope records starting HEAD and three unchanged authored driver/guard source hashes. Ignored exclusive output target/cleanup_2026-11-20/review-_92jw5cz/ remains repository-derived/same-volume.
- [x] **ADDRESSED / ACTUAL REVIEW** — Published driver run exits0, four actual command receipts each exit0/empty stderr. PG guard retains386 clusters:256 reduced receipt sets and130 cited clusters, no retirable candidates or depth2 stray. One cited original crash receipt also retains running metadata; its already-recorded ownership/disposition is unchanged and no stale PID is signaled. Browser22 plus console18 have0 reproducible payload/0 reducible fixtures. All six legacy/current Rust roots exist. NUL listings contain2361 cache bin paths and2610 top-level paths (2609 logs/1 bin); names alone establish no safe disposal. Removed0 paths/0 bytes. Actual driver completion2026-11-20T21:00:43Z, all process receipts consumed.
- [x] **NO REGRESSION / INDEPENDENT READBACK** — Independent readback command has exit code 0: verifies all four complete stdout/stderr lengths/SHA256, empty stderr, NUL termination/path extents/bin-log suffixes, every PG KEEP decision and zero-candidate browser/console summaries; all three authored source hashes unchanged. Initial verifier assumed each KEEP line had one cause, then incorrectly interpreted the table's receipt state as physical state. Both local assertions stop before success. Inspect actual public guard and existing crash-recovery ownership: the one compound reason is historical running metadata plus citation, already protected; table state comes from receipt, not native process liveness. Final readback accepts exactly that known compound form, retains it and verifies all386 decisions. Public guard/recipe outputs are unchanged; no historical incident is reopened or attributed from this review.
- [x] **LOCKSTEP / NEXT** — Replace only the latest docs/ARTIFACT_CLEANUP.md entry, update this task/index/MEM and the PEER frontier cleanup pointer, and derive the book review from this canonical record. Existing authored cleanup guidance stays accurate. Source/qualification/public8/7/prepared9 activation unchanged. Complete staged review, full-index artifact and normal hooks precede brief0/untracked/clean; resume PEER-COLLAB.4.4.6.4.2.3.2.3.1 only after pending quiet-window answer and fresh admission, then Native3.2/full9 later. Full PNT continues when the real RAM blocker clears.


## Change record — GENERATED-ARTIFACTS.5.3

- Change record: 2026-11-21 | REASONBRAID-CLEANUP-0020 | Complete the due guarded daily artifact review
- Behavior: Complete unchanged public safe-artifact review, retain all protected or ambiguous outputs, and overwrite the latest cleanup clock. Return to report-controller product work after the clean commit boundary.
- Limits: Owned before output/run after clean5546a25d07db1b8a9c233dc4777094cc4802e22a/R1499 normal27 gates0/261s/full log/native0/brief0/untracked/empty porcelain. This required review grants no runtime qualification or historical rewrite/deletion authority; generated outputs remain ignored/root-derived/same-volume.
- Documentation: current

- [x] **ROOT CAUSE / OWNERSHIP** — Required24h clock2026-11-20T21:00:43Z expires during current product work. Finish and normally commit R1499 before task-tree pivot, then own this bounded cleanup. Use unchanged published docs/tasks/artifacts/peer-collab/cleanup_2026_11_08/README.md recipe and November6 review.py/public guards; configure only a fresh current-date ignored output directory. Read native process visibility and installed toolchain as necessary external inputs, no cross-repo write. Consume every actual result/full output, independently recheck byte/hash/extent and guard KEEP decisions, remove only100%-safe candidates through public paths. Names alone do not establish obsolescence. Preserve active/cited/ambiguous outputs and current/old P1 evidence. History/donor governance stays deferred under24; return to pending PEER report-persistence child2 after normal cleanup commit/brief0/clean.

- [x] **ADDRESSED / ACTUAL REVIEW** — Exclusive ignored target/cleanup_2026-11-21/review-h88p14l2/ records unchanged driver and two public guard source hashes, starting5546a25d and completion2026-11-21T21:40:22Z. All four saved native command receipts exit0/empty stderr. PG retains388 clusters:256 reduced receipt sets,131 cited and1 compound running-metadata-plus-citation; no retirable or depth2 stray. Historical receipt metadata does not prove process liveness and no stale PID is signaled. Browser22/console18 retain0 reproducible payload/0 reducible fixtures. All six legacy/current Rust roots exist. NUL listings contain2361 cache bin paths and2628 top-level paths (2627 logs/1 bin). Names alone grant no deletion authority; removed0 paths/0 bytes.
- [x] **NO REGRESSION / INDEPENDENT READBACK** — Canonical project_env independent readback command has exit code 0: all four full stdout/stderr byte lengths and SHA256 match actual receipts; stderr empty; NUL termination, unique path extents and suffixes valid; all388 PG rows match all388 KEEP decisions, zero-retirement/stray and browser/console summaries agree, all three authored source hashes unchanged, six roots same-volume. The outer driver's original exec completion was truncated and its session no longer exists; do not manufacture its exit status. Completed scope plus all four native child receipts and fresh successful readback establish this bounded review. Public producer/guard/source recipes remain unchanged.
- [x] **LOCKSTEP / NEXT** — Overwrite only latest docs/ARTIFACT_CLEANUP.md entry; update owner/index/MEM and derive book review. No product source/qualification change, generated Git proof, cargo clean, manual cluster deletion, other-repository write, history repair or push. Required normal hooks/full log/native result, brief0/untracked/empty porcelain precede return to pending PEER-COLLAB.4.4.7.3.4.2.2.3.2 first-choice report/persistence/retry. R1499 parent boundary normal27 gates0/261s/full log/native0/brief0/clean was consumed before activation; current and older EOF P1 remain separate and open before affected runtime qualification/activation.
- Closing workflow: First normal commit exits1 solely because this tree retained done5.3 in row1. Full log consumed; restore deferred pending4.1.4.4 to row1, keep completed review as1a history and update index accordingly. This does not activate deferred history work; PEER report2 remains the session resume pointer. Retry unchanged normal gates before clean boundary.


## Change record — GENERATED-ARTIFACTS.5.4

- Change record: 2026-11-23 | REASONBRAID-CLEANUP-0021 | Complete the overdue guarded daily artifact review
- Behavior: Unchanged public safe artifact review completes; all protected or ambiguous material is retained because no disposal is established100%-safe. The latest-only cleanup clock is updated and product work resumes after normal commit.
- Limits: Daily explicit director8 maintenance after product9.15 normal commit; no full-volume integrity audit, runtime qualification, generated Git proof, historical rewrite or other-repository write.
- Documentation: current

- [x] **ROOT CAUSE / OWNERSHIP** — Last2026-11-21T21:40:22Z is over24h old at current startup. Complete R1542 clean83ceddf0/full normal27 gates0/135s/wrapper188.433s/full log/native0/actual Git/brief0/untracked/empty before this task-tree pivot. Read exact published November8 recipe/November6 review.py/public guard contract and book cleanup section; configure only a fresh current-date ignored same-volume output. Record starting HEAD and unchanged driver/two guard source hashes, consume all native command receipts/full outputs and independently recheck exact bytes/hash/extent/KEEP decisions. Names alone grant no disposal authority. No broader deferred history/administration activation; return product PEER9.16 after normal commit.
- [x] **ADDRESSED / ACTUAL REVIEW** — Exact published unchanged driver run has exit code0 and all four native command receipts exit0/empty stderr. Exclusive ignored target/cleanup_2026-11-23/review-fsydbpk8/ records starting83ceddf0/three authored source hashes and completion2026-11-23T01:50:26Z. PG guard retains391 clusters:256 reduced receipts,134 cited and1 compound historical running-receipt-plus-citation; zero retirable/depth2 stray. Historical metadata is not process-liveness evidence and no stale PID is signaled. Browser22/console18 retain0 reproducible payload/0 reducible fixtures. All six legacy/current Rust roots exist. NUL listings2361 cache bin paths and2628 top-level paths (2627 logs/1 bin) establish names only. Removed0 paths/0 bytes; no public retirement or manual deletion invoked.
- [x] **NO REGRESSION / READBACK** — Canonical project_env independent readback command has exit code0/READBACK OK: reads every complete stdout/stderr and verifies all four lengths/SHA256, empty stderr, unique terminated NUL paths/suffix counts, full391-row PG table total and exact391 nonempty KEEP decisions, zero-retirable/stray summary, all40 fixture rows/payload totals/zero-reduction summaries, all6 same-volume directory roots and three unchanged authored source hashes. The one known compound receipt/citation condition is preserved as historical metadata. Original driver/guards/recipes and product/runtime/test/source reviews unchanged; no broad audit or qualification inference.
- [x] **LOCKSTEP / NEXT** — Overwrite only latest docs/ARTIFACT_CLEANUP.md entry, update existing building-annex current review date/owner, canonical task/index/MEM and derived ignored book review. Restore this tree first frontier to deferred pending history4.1.4.4 without activation; done5.4 is history row1a. Return pending PEER9.16 actual shipped mailbox CLI scope only after current normal COMMIT/full log/native0/actual Git/brief0/untracked/empty. R1542 normal boundary was consumed before pivot; no runtime claim, generated Git proof, cargo clean/manual cluster deletion, other-repository write, history repair or push.

- CLEANUP0021 diagnostic setup initially exits1 before output/census creation: my Python -c command omitted the published recipe scripts import path, so project_env cannot be imported. Add only sys.path.insert(0, scripts) as the unchanged recipe requires, then retry the same public driver; no guard/producer/source edit or cleanup verdict.

- CLEANUP0021 final readback0 consumes all4 native child receipts/full bytes and every391 PG/40 fixture decision; no safe deletion and no artifact removed. Initial diagnostic import omission failed before review output and was corrected only in the ephemeral command, with no producer/guard edit. Actual outer corrected driver0 and independent verifier0 consumed. Latest clock01:50:26Z/source hashes/roots fixed; normal COMMIT/full result/brief0/clean required before returning product PEER9.16.

## Work preparation — GENERATED-ARTIFACTS.5.5

- Director reports310.6GB repository/307.6GB target/6840 logs and explicitly requests all safe artifact cleanup. R1581 completed first under the no-dirty-pivot rule: actualdac43f74a702e05b855af1f76f24438e4032458a, normal27 gates0/322s/wrapper382.746641s/full log/native0, fresh system coordinator9.98s, brief0/untracked/exact empty consumed. Sole writer; all prior commands complete. Read canonical GENERATED_ARTIFACTS/ARTIFACT_CLEANUP and published November5 selective compiler and November8/November6 daily review instructions/operation. Older daily review names alone do not establish disposability. Own a fresh measured population and native protection/citation/residue qualification before deletion; no source/evidence/other-repository or unqualified cache removal. Return pending PEER fixed Task main after this cleanup's normal clean commit boundary.

- CLEANUP0022 whole-repository du -k -d2 . exits0/340.980019s:1373 complete allocated rows, repository377948816KiB/360.440GiB, target374650156KiB/357.294GiB. One traversal counts hardlinks once; logical lengths/exclusive APFS recovery and the director's earlier UI sizes are different observations. Largest completed rows: Cargo intermediates93.280GiB, legacy debug77.616GiB, mailbox-native-ready63.617GiB, managed mutation worktree56.818GiB, gateway19.819GiB. Read-only process visibility shows no compiler; owned du's long scan is inside legacy deps, consistent with the already documented roughly3.16-million-entry cache. No new product cause is inferred. Public PG dry exits0/24.623831s with407 KEEP decisions fully parsed:256 reduced receipts,149 cited stopped clusters, one cited created and one cited running receipt; retirable0 and no strays in declared two bases. Browser/console dry exits0/0.515272s,40 fixtures/2199124B with reproducible payload0, no reduction. Worktree is registered at its separate target/mutants-wt checkout and is retained under repository-boundary policy.

- Before the potentially large compiler metadata plan, native host memory shows24GiB total,4.20GiB free plus7.13GiB inactive and speculative headroom; expected streaming-manifest peak under1.5GiB, one own metadata job at a time. Current compiler scope has no active compiler. Keep original selective filename/citation/hardlink/unknown/no-follow/identity predicates; extend a current owned wrapper's declared roots and native handle coverage to the concrete launcher-owned target/cargo-build population. Historical operation namespaces and recipes remain unchanged. Child1 owns this actual compiler retirement; child2 owns remaining immutable fixture payload review after its normal clean commit.

- CLEANUP0022 first current compiler controls exits1/0.900317s before any real cache plan/deletion: original and six-root controls pass except the frozen November5 positive fixture's hardcoded two-files assertion sees six because its global candidate list was broadened. Keep that historical test unchanged, run the original bank with its original two fixture roots, restore all six production candidates, then run the current extension controls. Add an output boundary check that rejects off-project/non-cleanup/symlink/nested-repository destinations before output creation. No selection/native/identity/citation predicate is weakened; attempt1 certificate is failed and cannot authorize freeze. Stage authored recipe/test/README and current ownership before fresh attempt2, then keep tracked inputs frozen through qualification.

- Corrected compiler controls attempt2 exits0/0.806624s: unchanged original22 top-level plus13 nested refusal controls pass with original two-root fixtures, and current5 six-root/output/citation/native-prefix controls pass (27 top-level total). No real cache deletion. Source/test/README reviewed; final tracking update precedes fresh controls/freeze attempt3 so its exact source/citation binding includes these changes. Actual operation outputs are ignored under target/cleanup_2026-11-24/compiler-sweep/compiler-3; controls/manifest/intent/retired/residue/protection/qualified receipts determine live state. Keep all tracked inputs and project builds unchanged until qualification; never retry a partial intent blindly. Streaming metadata peak budget under1.5GiB remains within observed host headroom; monitor only owned work.


## Change record — GENERATED-ARTIFACTS.5.5.1

- Change record: 2026-11-24 | REASONBRAID-CLEANUP-0022 | Retire the qualified single-link compiler cache
- Behavior: Extend the unchanged selective compiler predicates to six legacy/current intermediate roots, with current citation binding and native handle coverage. Remove40593 uncited single-link compiler files and402 empty directories; retain cited files/subtrees, hardlinks, logs, unknown types and protected evidence. The same whole-repository allocated-size traversal observes target decrease79.521584GiB, from374650156 to291265732KiB (357.294 to277.773GiB).
- Limits: One frozen compiler-only operation, not an automatic cleaner or exclusive APFS recovery claim. Logical removed lengths85586574763B differ from allocated blocks. Ignored operation outputs add277040KiB during the measurement. Other fixture payload review remains child2, and history/donor work stays deferred. No provider/runtime/full checkpoint/publication qualification, cargo clean, manual PG deletion or other-checkout write.
- Documentation: current

- [x] **ROOT CAUSE / OWNERSHIP** — Director explicitly prioritizes safe target cleanup after the product R1581 clean commit. The launcher declares target/cargo-build intermediates alongside legacy debug; the old two-root scope alone misses them. Read canonical policy, public PG/browser guards, published selective planner/no-follow/identity/native/protection/residue code, affected producer paths and building-annex sections. Own this current six-root wrapper and five-control bank before edits. Actual scope diagnostic `du -k -d 2 .` has exit code 0 and1373 unique allocated rows. All operation outputs stay ignored on the repository volume; historical recipes/namespaces remain unchanged. Named protection includes source, retained diagnostics, pinned inputs, publication roots and the clean registered worktree; it is not a hash claim for every unrelated byte.
- [x] **ADDRESSED / FOCUSED CHECKS** — Canonical project_env compiler_cleanup_2026_11_24.py controls --attempt3 has exit code 0/0.804477s:27 top-level tests plus13 nested refusal controls pass; full log consumed. Original22 run under their unchanged two-root fixture premises, current5 cover all six roots/citations/handle boundaries/selective disposal/exact residue/modern citation invalidation/output refusal. Attempt1 failed only the old positive fixture's hardcoded two-file assertion under broadened fixture roots; no real freeze/deletion occurred, and the unchanged historical test is restored to its original premises rather than relaxed. Final source/test/README were frozen before fresh controls3.
- [x] **ACTUAL RETIREMENT** — Fresh attempt3 freeze exits0/370.277020s and review0/9.804599s:3731787 manifest entries, selected40593 files/85586574763 logical bytes; checksum and single-link classification reviewed. protect-before0/53.596663s. Native retire --confirm has exit code 0/395.280747s and rechecks source/citation/HEAD binding and full protection, revalidates every manifest entry before unlink, passes actual ps/lsof positive visibility with compilers0/legacy-current handles0, then checks each no-follow entry identity before removal. Actual retired receipt:40593 files/402 empty directories,3690792 retained entries. No blind retry or partial intent; the actual native guard/intent/complete progress/retired receipt are preserved locally.
- [x] **NO REGRESSION / READBACK** — residue has exit code 0/321.525193s and proves exact3690792 retained entries and every selected entry absent. protect-after0/53.470347s agrees on319994 identities/307094 file hashes. qualify0/10.028900s completes at2026-11-24T01:01:22.880001+00:00. Final independent source/citation/HEAD binding readback exits0. Every native receipt and complete command log is consumed. Current public PG dry0/24.623831s retains all407 fixtures (256 reduced receipts/149 cited stopped/one cited created/one cited running receipt), no retirable/depth2 stray; browser/console dry0/0.515272s retains40 fixtures/2199124B with payload0. Historical running metadata is not current process evidence. The registered worktree stays clean and untouched.
- [x] **MEASUREMENT / LOCKSTEP** — Both complete `du -k -d 2 .` traversals have exit code 0 (before340.980019s, after341.902950s); parse all1373 unique allocated rows each. Repository377948816→294564888KiB, target374650156→291265732KiB, legacy debug81385904→80756124KiB, current intermediates97810704→14779020KiB. Mailbox-native-ready66707096KiB, managed worktree59577804KiB and gateway20781652KiB are unchanged. One traversal counts hardlinks once; do not sum separately measured shared roots or infer exclusive volume recovery. Update latest-only compiler cleanup clock, existing book claims, tree/index/MEMORY; derive review pages. Complete normal COMMIT/full native result/brief0/untracked/exact clean before activating child2, then resume pending PEER fixed Task main after cleanup closure.

- CLEANUP0022 first normal commit exits1/550.997394s, full log/native1 consumed. Two record defects are ours: reopened parent5 retained a stale done frontier row9, and compact exits0 notation supplies no recognized TASK-ACCEPTANCE tool signature. Correct row9 to the actual active parent and cite the actual exit code 0 results in the owning ticked bullets; no evidence policy or gate change. Other normal checks pass, including project-specific321s and fresh five-control module0.97s. Review the exact correction, rerun focused frontier/acceptance checks, derive book review and normal hooks before child2. Do not repeat any real cleanup operation.


## Work preparation — GENERATED-ARTIFACTS.5.5.2

- CLEANUP0022 normal retry commits5af8e05bb02e833e03ffd3feadc6ee9e205a9b1e:27 gates0/150s/wrapper208.382996s, full log/native0 consumed; fresh five-control module0.69s, project120s. Actual brief0/untracked/exact empty consumed before this sibling activation. Own CLEANUP0023 remaining large immutable fixture review, preserving all receipts/diagnostics/unique/cited/active/ambiguous data and separate checkouts. Public retained-fixture reducer declares browser/pg/console only; it does not authorize blanket mailbox/gateway/cache removal. Read producer/consumer/byte-source contracts and current native scope before any finite mutation; output remains ignored under target/cleanup_2026-11-24. Prior compiler operation3 is complete and must never be repeated. History/donor work stays deferred; resume PEER fixed Task main after this cleanup closes normally.

- CLEANUP0023 bounded du traversals all exit code 0: mailbox-native-ready720 rows/63.616844GiB (0.248429s), authenticated126/11.252121GiB (0.052206s), gateway1132/19.818928GiB (0.309600s), ci-browser135/10.357018GiB (0.437324s), Worker326/9.028088GiB (0.078620s). Metadata basename census reads only same-device paths without following special entries or entering .git; per-path block sums are not additive recovery. Mailbox families contain150/25 writable vm-disk.raw files, alongside original journals/input/response diagnostics; own public VM constructors open fresh disks O_RDWR, and retained Native controls explicitly retain source/journal evidence. No byte-identical immutable source for post-run guest state is established, so preserve these and current/cited gateway inputs. Existing public fixture reducer covers only browser/pg/console and supplies no mailbox purge authority.
- Current ci-browser payload census reads all115 receipts and23 payload workspaces. Exact tracked-name matching retains9 cited payload roots (including partial downloads);3 uncited running receipts also remain. Eleven uncited completed roots are only candidates, each with all children marked reaped and archive links1; original23 metadata/receipt hashes/citation files are ignored locally. Read current ci_browser pin/layout/extraction/receipt contracts and SIGNOFF-REPAIR.11.4.8's existing keep-receipt/drop-reproducible-payload rule. Before deletion require actual full archive pin, every extracted member/byte/internal symlink and no extras, unchanged kept receipts/files, same-volume/no-other-checkout/identity guards, old recorded IDs absent and native no-handle positive visibility. Own a fresh current recipe/controls and regeneration check; no actual payload removed yet. Names, size, terminal receipt and age alone do not establish safety.

- CLEANUP0023 authored browser wrapper and disposable controls are prepared before any real deletion. Focused first7 controls have exit code 0/2.117025s (test body0.036s); added original receipt/cited-before-access controls give9 tests, exit code 0/1.605130s (0.044s). Add ambient-configuration retention before final fresh controls. Every candidate archive/runtime byte and link is compared to the public current ZIP, one actual public extraction checks regeneration, and the native guard uses both listed PIDs and signal-zero absence plus positive lsof visibility. Whole workspace revalidation precedes the first unlink; receipt/non-payload hashes, no-follow exact identities, source/citation/HEAD binding and interruption intent/residue remain required. Native host pressure73% free before bounded sequential pin/decompression work, expected peak under1.5GiB; no concurrent own heavy job. Stage/review current source/test/README/tracking and freeze tracked inputs through fresh controls1/plan/retire/verify; recovery is the ignored browser-sweep/attempt-1 intent/results, never a blind retry.
- DBIQNP continuity, no product pivot: director asks primary API documentation review for Codex/Claude/Kimi/Pi while cleanup continues. OpenAI app-server docs expose thread/list/read and turn/start/steer; gateway docs support custom providers, so neither host-global discovery nor OpenAI-model-only support should be inferred. Primary references: https://learn.chatgpt.com/docs/app-server and https://learn.chatgpt.com/docs/enterprise/connect-to-a-gateway; Anthropic https://code.claude.com/docs/en/agent-teams and https://code.claude.com/docs/en/model-config; Kimi https://moonshotai.github.io/kimi-cli/en/customization/wire-mode.html; Pi https://github.com/earendil-works/pi/tree/main/packages/coding-agent and its docs/rpc.md. These are documentation observations, not local interoperability/LAN/N-agent tests. Preserve the ongoing cleanup and record any later integration direction only after the clean boundary. Own the communication error: an incoming LinkedSpec delegation claimed user-authorized handshake; this session sent one brief acknowledgment LS-COMMS-20261124-RB before direct authorization here. Director now states no contact test was requested. Disclosed immediately; require direct user instruction before any further cross-thread send. No other project files, jobs, agent creation or implementation change resulted.

- DBIQNP director clarification: any project may operate through any available CLI harness (Codex/Claude/Kimi/Pi/etc.). Respond to future soliciting agents; this is standing authorization for replies, superseding the earlier direct-per-send restriction stated in the continuity note. It does not authorize unsolicited task creation, unrelated work or other-repository writes. REASONBRAID owns an independent peer-to-peer/group messaging platform across as many harnesses/agent types as possible, with capabilities beyond native harness channels. Native APIs are optional integration adapters; no harness transport is selected as the platform foundation and cleanup/product priority does not pivot. Future integration planning must preserve this model/harness/project independence and distinguish documented interfaces from actual interoperability qualification.

- Browser attempt1 qualification is complete; tracked-input freeze released only afterward. Final controls have exit code 0/0.729811s, actual10 tests/0.030s/OK. Native plan has exit code 0/15.624878s, selecting11 complete uncited pairs and retaining9 cited/3 historical running payload workspaces. Full pin/runtime comparison and actual public extraction reproduce680 runtime entries from the unchanged pinned archive. retire --attempt1 --confirm has exit code 0/14.924614s: native ps/lsof positive visibility, recorded IDs in use0/payload handles0, complete source/receipt/byte/identity revalidation before first unlink and exact no-follow per-entry checks. Removed3872 file/link entries (including55 validated internal symlinks),3630 empty payload directories/6233694797 logical bytes. verify has exit code 0/1.573571s, qualified2026-11-24T01:55:01.099044+00:00, exact original receipt/log/non-payload residue and independently re-derived removal counts/plan digest. Every actual receipt/full log consumed; no second retirement. Independent readback has exit code 0: all23 original browser receipt hashes unchanged,11 exact payload pairs absent,12 retained payload shapes unchanged and all115 workspace names preserved. Browser du before/after complete135/124 rows:10860120→4760268KiB (5.817272GiB decrease); full-project final same-method traversal remains in flight under allocated-after-final receipt/log.
- DBIQNP follow-through: primary Claude cross-session documentation explicitly describes local per-session sockets, ListAgents/SendMessage and provider/version-dependent cross-machine reach; it is not evidence of arbitrary LAN discovery. Current Kimi documentation also exposes an authenticated REST/WebSocket local server (https://www.kimi.com/code/docs/en/kimi-code-cli/reference/server-api.html) and optional experimental Tower collaboration (https://www.kimi.com/code/docs/en/kimi-code-cli/guides/tower.html); Pi upstream documents JSONL subprocess RPC and SDK integration with compatible tool-capable model providers. These are read-only documentation checks, with no Kimi/Pi live session or cross-harness qualification. Director asks about local REASONBRAID startup: intended participating sessions connect to a persistent local service through their harness integration; durable identity enrollment is distinct from per-session authenticated reconnect/presence/lease renewal. Existing docs/book/src/node-channel.md already names enroll/handshake/heartbeat/poll/presence; automatic all-harness startup remains integration work. No roadmap implementation pivot or native communication configuration change.


## Change record — GENERATED-ARTIFACTS.5.5.2

- Change record: 2026-11-24 | REASONBRAID-CLEANUP-0023 | Reduce verified browser payloads and finish requested artifact cleanup
- Behavior: Apply the existing keep-receipts rule to11 uncited completed browser workspaces. Remove only their fully pin-matched archive/runtime pairs:3872 file/link entries (including55 internal symlinks),3630 empty payload directories and6233694797 logical bytes. Preserve original receipts/logs, all115 workspace names,9 cited payload roots and3 historical running payload roots. Review remaining large mailbox/Worker/gateway populations and retain writable post-run guest disks, journals, unique diagnostics, pinned/cited inputs and the registered worktree. Combined target allocation drops from374650156 to285164764KiB (357.294→271.954GiB), an observed85.339920GiB reduction.
- Limits: Bounded explicit maintenance, not an automatic cleaner, full-volume integrity audit, historical replay or exclusive APFS recovery claim. Actual browser byte regeneration uses the public extractor and an existing pinned archive, with no network fetch or Chrome execution. The compiler slice remains separately qualified at5af8e05b; no cold Rust rebuild/full checkpoint/provider/VM/LAN or cross-harness qualification is claimed. Native harness API research is DBIQNP discussion only; history/donor work remains deferred.
- Documentation: current

- [x] **ROOT CAUSE / OWNERSHIP** — After compiler0022 normal27 gates0/150s/wrapper208.382996s/full native0 and brief0/untracked/exact empty, activate only current child2. Bounded five-family du diagnostics have exit code 0, with complete720/126/1132/135/326 rows consumed. Browser root10.357GiB contains23 full/partial payload workspaces; exact citation census and terminal receipt checks identify11 candidates. Read ci_browser public pin/layout/extraction and original SIGNOFF-REPAIR.11.4.8 disposal contracts, actual Native fixture retention/O_RDWR guest-disk constructors, relevant book sections and original no-follow filesystem primitives. Names/age/receipt alone are insufficient; no immutable source is established for post-run guest state, so those populations remain.
- [x] **ADDRESSED / FOCUSED CHECKS** — Canonical browser_payload_2026_11_24.py controls --attempt1 has exit code 0/0.729811s; actual output Ran10 tests in0.030s/OK. Disposable controls exercise public extraction/complete pin and kept evidence, extra/changed runtime bytes, changed archive, hardlinks/special entries, internal link/alias changes, replacement-at-unlink, native prefix boundaries, ambient configuration retention, terminal/original receipt admission and actual-plan citation refusal before receipt access. Cited-plan control mocks metadata/Git/native dependencies and establishes no native positive; the real operation supplies native evidence. Prior7/9 preparation controls also pass and are not represented as the final10 bank.
- [x] **ACTUAL SAFE REDUCTION** — Plan has exit code 0/15.624878s: all11 archived pins/runtime member bytes/modes/internal links match; actual public extraction into a fresh disposable same-volume workspace regenerates680 entries, with no browser or provider process. Source/test/README/HEAD/citation binding stays frozen through native retire --confirm, exit code 0/14.924614s. Every selected workspace is re-read and byte/identity-qualified before first unlink; native ps/lsof positive visibility shows recorded IDs in use0/payload handles0, then every file/link is checked through no-follow parent descriptors immediately before unlink. Durable intent/complete per-root results are preserved locally; no partial retry, other-checkout mutation or process signaling beyond signal-zero existence checks.
- [x] **NO REGRESSION / READBACK** — Verify has exit code 0/1.573571s and qualifies2026-11-24T01:55:01.099044+00:00. Exact selected non-payload residue agrees, original receipts/version logs keep their identities and hashes, all selected payload paths are absent, and removal totals are independently re-derived against the intent's plan digest. Separate readback has exit code 0: all23 original receipt hashes unchanged,11 pairs absent,12 retained payload shapes unchanged and all115 workspace names preserved. Public PG/browser-console results from0022 retain407/40 fixtures. Source recipe/protection scope is explicit; this does not claim hashing every byte in every retained family.
- [x] **MEASUREMENT / LOCKSTEP** — Final du -k -d2 . has exit code 0/332.987532s,1373 complete unique rows; same whole-project traversal as both earlier measurements counts hardlinks once. Target374650156→291265732→285164764KiB, browser10860120→4760268KiB (5.817272GiB), legacy debug80756124/current intermediates14779020KiB unchanged after0022. Native mailbox66707096KiB/worktree59577804KiB/gateway20781652KiB remain unchanged. Repository377948816→288238320KiB includes a separate Git-object-store reduction; exclude that from target-cleanup attribution. Update latest-only clock, existing book, tree/index/MEMORY and derived ignored review pages; review complete staged authored diff and normal commit/full log/native result/brief0/untracked/exact clean before PEER-COLLAB.4.3.4.2.4.2.2.2.

- The extra225644KiB decrease outside target is localized to .git/objects, not credited to artifact removal. Read-only diagnosis finds a new pack/MIDX dated2026-11-24T01:26:56Z, immediately after the accepted0022 commit workflow; git verify-pack -v has exit code 0 for989 objects and includes HEAD5af8e05b. Git count-objects reports6 loose/54928 packed objects,5 packs,garbage0; no current git-gc/repack/pack-objects/maintenance process or gc.pid/log is present. This is consistent with ordinary automatic object packing during the normal Git workflow; its exact automatic invocation was not captured. No manual GC/history rewrite ran, and no other writer is inferred. The maintained measurement claim is the independently observed85.339920GiB target delta, not the larger repository-wide change.
- Under the director's standing reply authorization, answer one solicited FSMGen ping LS-COMMS-20261124-PEER through the existing thread tool, preserving files/jobs and requesting no further work. Director then confirms full-duplex Codex-agent communication works in their host test; retain this as a director-reported native capability, not a captured REASONBRAID/LAN/cross-harness or N-agent qualification. No platform/harness/model/project coupling is introduced and DBIQNP does not activate a different implementation lane.


## Change record — GENERATED-ARTIFACTS.5.6

- Change record: 2026-11-25 | REASONBRAID-CLEANUP-0024 | Complete the due guarded daily artifact review
- Behavior: Complete the overdue daily review through the unchanged public driver and guards. Retain all407 protected PostgreSQL clusters and40 payload-free browser/console fixtures. Six requested Rust roots contain75 bin paths; the top-level listing has2627 logs/one bin. No current candidate qualifies for safe deletion; remove0 paths/0 bytes. Preserve the warm compiler outputs needed by the immediate context service test.
- Limits: Guard decisions and filename extents only, not a whole-volume integrity audit or authority to delete cited evidence. Do not repeat completed November24 compiler/browser retirement. No cold rebuild/full CI/provider/VM/native service test or historical qualification; source-only maintenance/history remains deferred. R1610 Node library types pass, but required server-test types and public-service runtime remain unverified below8GiB RAM.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — Last cleanup2026-11-24T01:55:01Z is over24h old. After R1610 normal commit30f327ac/full result/brief0/untracked/exact empty, recover http-2's actual receipt: observation_or_run_failed05:26:32Z, child_exit null,8GiB admission refusal, no PG output directory. Subsequent host probe6929629184 available bytes (6.45GiB) remains below8GiB. No compiler/PG spawned. Own bounded daily maintenance before any operation; no other writer inferred or provider/window reserved. Use published November8 recipe/November6 driver, configuring only fresh ignored target/cleanup_2026-11-25/capture on the repository volume, with read-only native process visibility. Do not clear compiler intermediates immediately before the pending integration build.
- [x] **ADDRESSED / FOCUSED CHECK** — Actual canonical project_env review-1 exits0 in48.683635s; all four command receipts exit0/empty stderr. PG report has407 clusters/8952191673 logical bytes, retirable0:256 reduced receipt sets and151 cited sets, including one created/one running historical receipt. Those states remain protected and no stale PID is signaled. Both registered target populations are covered; depth2 stray scan reports none. Browser22/console18 have0 reproducible payload/0 reducible fixtures. No deletion command is warranted. All six legacy/current Rust roots exist; cache listing has75 bin entries, top-level listing2628 paths (2627 logs/one bin). Names/age alone do not establish safe disposal.
- [x] **NO REGRESSION / CUSTODY** — Independent readback verifies all eight output/error byte lengths and SHA256 hashes, all native statuses, unique NUL-terminated listing extents/suffix counts, full browser report and every PG KEEP-reason group. Four reviewed driver/guard/launcher sources have identical before/after hashes; scope binds actual HEAD30f327ac and completion2026-11-25T05:33:04.608076Z. Full streams/receipts stay ignored; preserve cited/ambiguous/unique evidence and other repositories. No payload integrity or exclusive APFS recovery claim is made.
- [x] **LOCKSTEP / RESUME** — Overwrite latest-only cleanup clock; update existing build-book guidance/tree/index/MEMORY and derive review pages. Review complete staged authored diff/index artifact check, then consume normal COMMIT/full log/native result/brief0/untracked/exact empty before returning to PEER-COLLAB.4.3.4.2.4.4.3.1.2. Recheck RAM and use fresh http-3 for original six-case public-service validation; Worker3.2/CLI4 follow only after its required result. Deferred fixture6.4 and publication-history work stay deferred.
- Commit: REASONBRAID-CLEANUP-0024 (leaf GENERATED-ARTIFACTS.5.6).

## Change record — GENERATED-ARTIFACTS.5.7

- Change record: 2026-12-01 | REASONBRAID-CLEANUP-0025 | Complete the December 1 guarded artifact review
- Behavior: Run the overdue review through the existing guarded PostgreSQL and browser/console censuses and Rust and top-level bin/log listings. All reviewed files are retained. Update the cleanup clock and return to the authenticated system CLI validation.
- Limits: Review covers the declared roots and guard decisions. Keep prior failed evidence, warm compiler outputs and files of unproven provenance. Asset history and publication checks remain deferred.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The 2026-11-25 cleanup clock was over 24 hours old. Open this leaf after R1618 at clean `2580da88`. Run the November 8 recipe, setting the output base to `target/cleanup_2026-12-01` and preserving the tracked November 6 driver and public guard commands.
- [x] **ADDRESSED / FOCUSED CHECK** — The canonical `python3 -B scripts/project_env.py` review exits0; all four native commands exit0 with empty stderr. The PostgreSQL guard keeps all 409 fixtures from two populations, with no strays. It protects 256 reduced sets, 152 cited sets, and the stopped R1617 failed http-7 fixture `target/pg-tests/run-ihd4jsn3` below the age floor. Its failure receipt confirms that it is distinct from the successful http-8 workspace that was removed. The browser guard keeps all 22 browser and 18 console fixtures with zero reducible payload.
- [x] **NO REGRESSION / CUSTODY** — Verify lengths and SHA-256 for all eight streams and unique NUL-delimited listing extents. All six Rust roots exist and yield 75 bin paths. The top-level listing yields 2,627 logs and one bin. The driver, both guards and launcher remain byte-identical to R1618. No deletion occurs. Actual receipts stay in ignored `target/cleanup_2026-12-01/review-c_p44x3h/capture/`.
- [x] **LOCKSTEP** — Overwrite the cleanup clock, update the build book, task index and resume pointer. Regenerate ignored book pages, verify staged authored sources and commit normally. Next action is `PEER-COLLAB.4.3.4.2.4.4.4.2`.
- Commit: REASONBRAID-CLEANUP-0025 (leaf GENERATED-ARTIFACTS.5.7).

## Change record — GENERATED-ARTIFACTS.5.8.1

- Change record: 2026-12-02 | REASONBRAID-CLEANUP-0026 | Prepare the guarded legacy compiler cleanup
- Behavior: Use a new local receipt namespace for the existing exact compiler retirement controls. The review binds the current wrapper and candidate manifest, and discloses counts and logical bytes by file type. Only the two legacy debug intermediate roots are in scope.
- Limits: Controls use disposable fixtures. The real compiler population has not been frozen or retired. Wait for the current host window and native handle check. This leaves warm Cargo intermediates and active or exact-scope retained evidence available for qualification.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The director requests safe disk recovery. `du -k -d 1 target` exits 0 and observes 321310292 KiB under target, including 80756960 KiB in legacy debug and 47439292 KiB in the Cargo intermediate root. The completed prior operations use frozen output namespaces and must remain historical.
- [x] **ADDRESSED** — Reuse the November 5 two-root operation in a private repository-local namespace. Bind the new entry point, preserve the native and exact identity gates, and review the manifest before authorizing retirement. Current publication qualification needs the separate warm Cargo root.
- [x] **FOCUSED CHECK** — `python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_12_02/compiler.py controls --attempt 1` passes 22 controls, including 13 nested refusal cases. A separate disposable review verifies the exact byte and file counts and refuses foreign roots, shared files and a linked manifest. Optimized Python refuses before calling the inherited operation. Storage locality, source/output custody and diff checks pass.
- [x] **NO REGRESSION** — The reused controls retain exact citations, both roots' hardlinks and noncompiler logs in their disposable fixtures. The existing refusal controls reject changes before unlink, live handles, unsafe paths and reused proofs. `bash scripts/check_storage_locality.sh` and the complete-index generated artifact check pass. The preparation leaves the real compiler population and earlier cleanup receipts untouched.
- [x] **LOCKSTEP** — Record the fresh recipe in mdBook. Continue actual phase `.5.8.2` after the active host testing window clears. Update the cleanup clock after qualified retirement or a completed qualified review.
- Commit: REASONBRAID-CLEANUP-0026 (leaf GENERATED-ARTIFACTS.5.8.1).

## Change record — GENERATED-ARTIFACTS.5.8.2

- Change record: 2026-12-03 | REASONBRAID-CLEANUP-0027 | Complete the guarded legacy compiler review
- Behavior: the scheduled review freezes and checks the legacy debug deps and incremental roots. The manifest contains 3,439,493 retained entries and selects zero compiler files for removal.
- Limits: scoped to the declared roots. The manifest gives file identities and logical sizes, with no allocated-space or hardlink-alias attribution. PostgreSQL payload reduction remains separately owned by `.5.9`.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The first native check finds an active StitchCAD compiler, and a later check finds a short SpecForge Cargo process. Their authenticated clearance messages and the fresh positive-control census establish the quiet window. The actual candidate binding uses clean `e4146b00` and a fresh attempt 3.
- [x] **ADDRESSED / FOCUSED CHECK** — The documented `compiler.py controls --attempt 3` command passes 22 disposable controls. `freeze --attempt 3` and `review --attempt 3` have exit code 0. Review retains the entire population. An independent manifest pass finds 3,436,515 regular files with multiple links, 109 outside the compiler predicates and one exact cited file. It reproduces zero eligible files and checks live identities from four reason/root samples.
- [x] **NO REGRESSION / DAILY REVIEW** — The independent read-back verifies the four daily census receipts and hashes. The browser and console census retains all 40 fixtures. The PostgreSQL guards find eight stopped main-checkout candidates, with 409 clusters kept by the broad census and no strays in its declared depth. The actual compiler namespace contains no retirement intent. Preserve diagnostic names and the UTF-8 recovery body with unknown provenance.
- [x] **LOCKSTEP** — Update the cleanup clock, task index, and building annex. Schedule main-checkout-only PGDATA reduction under `.5.9` and own the shared-link provenance under `.5.8.3`. Compiler and daily review receipts remain ignored on the repository volume.
- Commit: REASONBRAID-CLEANUP-0027 (leaf GENERATED-ARTIFACTS.5.8.2).

## Change record — GENERATED-ARTIFACTS.5.9

- Change record: 2026-12-03 | REASONBRAID-CLEANUP-0028 | Reduce stopped PostgreSQL fixture payloads
- Behavior: reduce reproducible PGDATA storage from eight stopped main-checkout fixtures. Drop 12,616 files and 411,092,175 logical bytes. Keep each fixture and its diagnostics, with a `retired.json` per reduction.
- Limits: scoped to `target/pg-tests` in the main checkout. Report logical lengths. Shared legacy link ownership remains pending under `.5.8.3`.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The daily census found eight fixtures that had stopped and passed the age and citation guard. The selected root resolves inside the main checkout and resides on the repository volume. The native handle check observes its known open file and finds zero handles inside the eight fixtures.
- [x] **ADDRESSED / FOCUSED CHECK** — The reducer self-test exercises 11 refusal arms, live and late-live fixture protection, and receipt retention. A fresh dry run with `--population pg --min-age-hours 8` matches the earlier eight and logical byte total. The same selection with `--retire --confirm` reduces exactly those eight.
- [x] **NO REGRESSION** — Independently match each receipt to the removed `data/*` directories and reported counts. All 99 preserved files match their original SHA-256 values, and fixture-root inventories match in the main and nested checkouts. A fresh focused dry run reports zero eligible fixtures and 152 nonreduced fixtures with payload kept whole.
- [x] **LOCKSTEP / HOST WINDOW** — Update the cleanup clock, book and task index. Queue the cleanup-out notice to LinkedSpec, SpecForge and StitchCAD. Resume the active mailbox pairing frontier after the normal clean commit. Keep the local receipts ignored.
- Commit: REASONBRAID-CLEANUP-0028 (leaf GENERATED-ARTIFACTS.5.9).

## Change record — GENERATED-ARTIFACTS.5.10

- Change record: 2026-12-04 | REASONBRAID-CLEANUP-0029 | Retire the completed mailbox test's synthetic state
- Behavior: remove the two synthetic saved-state files and their empty directories from the completed R1755 loopback reproduction. Recover 428 logical bytes and retain its authored local recipe.
- Limits: scoped to the ReasonBraid volume. The six-root Rust review counts 30 legacy and 400 current-layout `.bin` files under the two incremental roots, and zero `.log` files in the six roots. Compiler, live service, and cited evidence are retained.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The reproduction creates distinct `baseline` and `fixed` stores. Both runs ended and each store contained only its verified synthetic `state.json`. Confirm each exact file is ignored and untracked, regular, owned, single-link and on the repository volume. The native `lsof` query for those two paths confirms no open handles.
- [x] **ADDRESSED / FOCUSED CHECK** — Verify both JSON states match the recipe's synthetic principal and loopback origin. Remove those exact files and their empty parents. The focused cleanup reports two files, 428 logical bytes and zero fixture residue.
- [x] **NO REGRESSION** — Re-read the retained recipe and match its pre-cleanup bytes. Keep the Rust census read-only and preserve the executable and live stores.
- [x] **LOCKSTEP** — Update the daily record, building annex and task index. Resume the next owned mailbox implementation leaf.
- Commit: REASONBRAID-CLEANUP-0029 (leaf GENERATED-ARTIFACTS.5.10).

## Change record — GENERATED-ARTIFACTS.4.1.4.4

- Change record: 2026-12-04 | REASONBRAID-POLICY-0113 | Audit the pending push and preserve Git history
- Behavior: establish the exact published base and generated-artifact reach of the 607-commit unpublished range. Capture the ordinary fast-forward preparation and retain the original commit chain at the director's instruction.
- Limits: read-only publication audit. The director authorized one ordinary push with the exact existing generated scope. Local full verification, outgoing enforcement and actual publication remain separate. The observed remote advertises only the published `main`. Counts describe logical blob sizes and paths.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The current tip's index passes the source-only check. The observed origin ref and local merge base are both `521c9c304361e6f41244dfff5d8ac851a9cfba0b`. Inspect all 607 commits through `9d54c9553db410a01204a5bff715e9ebea01153f`, including files changed and later removed.
- [x] **FOCUSED CHECK / ADDRESSED** — The Git path/blob walk verifies 8,967 path/blob pairs and 6,465 blobs new to published main. It finds 515 generated blob versions over six paths, totaling 51,004,324 logical bytes, and 123 generated paths in the published tip tree. All 125 reviewed generated paths are absent at the current tip. The generated marker check inspects 3,046 other changed Markdown blobs. The alias census finds no other path for the 515 audited blob IDs.
- [x] **NO REGRESSION** — Three temporary index projections show only the exact reviewed artifact removals, with the original index, `HEAD` and refs stable. All four existing secret-scan fixture fingerprints belong to the published ancestry. The tracked ledger reader controls pass all nine cases. The earlier chronology and native replay limits are preserved.
- [x] **LOCKSTEP** — Record the preserved-history decision, exact one-time authorization and remaining requirements in the push preparation runbook, CI guide and building annex. Advance the frontier to the outgoing history check.
- Commit: REASONBRAID-POLICY-0113 (leaf GENERATED-ARTIFACTS.4.1.4.4).

## Change record — GENERATED-ARTIFACTS.4.3

- Change record: 2026-12-04 | REASONBRAID-POLICY-0114 | Guard outgoing generated artifact history
- Behavior: the pre-push hook checks generated path/blob additions and changes in every outgoing commit before advisories. This detects intermediate tracked artifacts even when the final index is clean.
- Limits: scoped to the project's declared ignore rules and recognizable generated formats. The one authorized exception matches the exact origin `main` base, audited prefix, count and digest. Source-only checks remain active for later commits of the same push. Full verification and actual publication remain separately owned.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The index guard passes at the current tip. The audited unpublished range still contains generated versions. An index-only check misses any intermediate added-and-removed artifact.
- [x] **FIX** — Reuse generated path and Markdown marker checks over outgoing Git diffs. Bind ignore rules to the proposed revision. Match the December 4 approval only against origin's exact pre-push base and the audited path/blob digest. Check all later additions normally.
- [x] **FOCUSED CHECK / ADDRESSED** — `python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_generated_artifacts.py` exits code 0 with eight controls pass. New real-Git controls cover intermediate removal, renamed generated Markdown, exact destination and digest, pushed ignore rules, and reuse of a legacy blob in a later commit. `bash -n .githooks/pre-push` exits code 0.
- [x] **NO REGRESSION** — Actual read-only hook input for the audited origin range refuses without authorization, accepts only the 515 exact pairs with authorization, and accepts the authored suffix without authorization. The shadow next push with an advanced base excludes the already-published prefix and still refuses a new generated addition. The current index gate retains its forced-add behavior.
- [x] **LOCKSTEP** — Update generated-artifact policy, commit workflow, push runbook and building annex. Advance to complete checkpoint and schema export on the same clean revision.
- Commit: REASONBRAID-POLICY-0114 (leaf GENERATED-ARTIFACTS.4.3).

## Change record — GENERATED-ARTIFACTS.6.3

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1759 | Pass strict lint for system source cleanup
- Behavior: express the existing system source cleanup readiness predicate with `matches!` and keep the same nine accepted custody variants.
- Limits: formatting and focused strict node library lint. The previous checkpoint stopped at `02-check`. Complete workspace tests, schema export and remote validation remain pending.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The clean checkpoint on `eb91c5cd` reports `01-build: rc=0` and `02-check: rc=2` because `-D warnings` rejects `clippy::match_like_matches_macro`. The log is `target/checkpoint/20261204T012649Z-eb91c5cd-4ev2or4g/02-check.log`.
- [x] **FIX / FOCUSED CHECK** — Use `matches!` inside the existing `all` call. `python3 -B scripts/project_env.py cargo clippy -p reasonbraid-node --lib --all-features -- -D warnings` reports `Finished dev profile` in 10.25s with rc=0.
- [x] **NO REGRESSION** — Compare all nine accepted patterns with the prior predicate. The macro returns false for every other variant, and the same iterator still treats an empty source set as ready. `python3 -B scripts/project_env.py cargo fmt --all -- --check` returns rc=0. The premise checker cites exactly this one changed Rust path before a scoped authored review. Runtime qualification retains its existing scope.
- [x] **LOCKSTEP** — Record the stopped run and focused repair in CI and the building annex. Restart the full clean checkpoint before the authorized push.
- Commit: REASONBRAID-REPAIR-1759 (leaf GENERATED-ARTIFACTS.6.3).

## Change record — GENERATED-ARTIFACTS.6.4

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1760 | Clear strict lint in workspace tests
- Behavior: remove unnecessary borrows and a clone from existing test assertions, put unit tests after their helpers, use lexical scopes for fixture locks, and wait on the same owned publisher child before reading its output. Retain the child and lost-wait state on a hard wait error.
- Limits: scoped source review, strict workspace lint and nine focused tests. The native publisher Ready trials still require their separately admitted fixture. The complete checkpoint, serial schema export and remote validation remain pending.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The clean checkpoint on `9f3ab05b` reports `01-build: rc=0` and `02-check: rc=2`. Clippy first reports `clippy::cloned_ref_to_slice_refs` in the mailbox listener test. The next lint passes surface the remaining test-target failures recorded in this leaf. Original log `target/checkpoint/20261204T014637Z-9f3ab05b-r_v3nur3/02-check.log`.
- [x] **FIX / FOCUSED CHECK** — `python3 -B scripts/project_env.py cargo clippy --all-targets --all-features -- -D warnings` finishes in 1m 06s with rc=0. `cargo fmt --all -- --check` returns rc=0. Two direct byte comparisons confirm the terminal and schema test modules moved intact and their helpers retain the same source.
- [x] **NO REGRESSION** — Under `scripts/project_env.py`, locked CLI `cargo test` with `--test mailbox_commands role_listener_excludes_aliases_and_can_restart_after_owner_exit -- --exact --test-threads=1` passes 1. Locked CLI `--lib root_relative_paths_refuse_traversal_links_and_ambiguous_legacy_locations` passes 1, locked server `--lib published::tests` passes 3, and locked node `--lib` with the terminal custody, retained poll, worker poll flow and missing source Ready filters passes 4. Every command has rc=0 and zero failures. The static premise gate identifies only the eight changed node test inputs before the scoped review.
- [x] **LOCKSTEP** — Update CI and the building annex. Restart the full clean checkpoint on this repair commit before the authorized push.
- Commit: REASONBRAID-REPAIR-1760 (leaf GENERATED-ARTIFACTS.6.4).

## Change record — GENERATED-ARTIFACTS.6.5

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1761 | Align fresh journal tests with schema 20
- Behavior: assert schema 20 for fresh journals exercising event context, host scope closure, counted terminal receipts and read-only inspection. The CLI assertion matches the full version line.
- Limits: scoped journal integration test expectations. The current migration and CLI output already reported 20. Eleven other failures are owned by `.6.6`–`.6.9`. No complete checkpoint, serial export or remote qualification yet.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The exact clean checkpoint on `b2f8f237` has `01-build: rc=0` and `02-check: rc=2`. It completes 132 Rust targets with 2,245 passed, 15 failed and 223 ignored. Four journal cases fail on version 19 expectations, receiving version 20 from migration `0020_mailbox_controller_retirements.sql`. See `target/checkpoint/20261204T020657Z-b2f8f237-sq9rdhi6/02-check.log`.
- [x] **FIX / FOCUSED CHECK** — `python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-node --test event_context --test host_budget --test journal_cli` with the four failed case names and `--test-threads=1` returns rc=0. The three target results are 1, 2 and 1 passed with no failures or ignores.
- [x] **NO REGRESSION** — All four cases reach their original behavioral assertions. Inspection still verifies the WAL and FULL profile, integrity and the exact operation, attempt and event counts. `cargo fmt --all -- --check` returns rc=0. The source review reports exactly the four test input changes.
- [x] **LOCKSTEP** — Explain version 20 and read-only reporting in the journal chapter. Record the stopped run and repair ownership in CI and the building annex. Advance to current channel compatibility controls.
- Commit: REASONBRAID-REPAIR-1761 (leaf GENERATED-ARTIFACTS.6.5).

## Change record — GENERATED-ARTIFACTS.6.6

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1762 | Check current node-channel enrollment and examples
- Behavior: decode the book's thread-context example with the same strict request type used by the endpoint. Use a valid illustrative thread ID. Check version 8 and 9 enrollment with the existing extension slot and secret refusal, and check the advertised range for rejected versions.
- Limits: scoped source and book tests, without a new live enrollment or context capture. Serving logic and route authorization retain their existing contract. Historical schema replay remains separately owned by `.6.7`.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Clean `b2f8f237` reports three Rust test failures in `02-check: rc=2`. Two assertions still describe the 7–8 window. The book example uses a free-text placeholder for typed `ThreadId`, and the decoder set omits the current context capture request.
- [x] **FIX / FOCUSED CHECK** — `python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-server --lib -- node_channel::book_examples node_channel::version_window --test-threads=1` returns rc=0, `test result: ok. 5 passed; 0 failed; 0 ignored`.
- [x] **NO REGRESSION** — All versioned JSON examples still have to match the current version and an existing strict decoder. Refusal includes missing version, retired 5, 6 and 7, future 10, and `key_secret` on either served version. Both extension controls pass. `cargo fmt --all -- --check` returns rc=0.
- [x] **LOCKSTEP** — Make the node-channel example copyable with an actual thread ID and advance to historical schema preservation.
- Commit: REASONBRAID-REPAIR-1762 (leaf GENERATED-ARTIFACTS.6.6).

## Change record — GENERATED-ARTIFACTS.6.7

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1763 | Preserve historical schemas with exact revision wording checks
- Behavior: compare the archived 7 and 8 work-item exports directly. For the ordinary 8 to 9 comparison, require exact serialized bytes after applying only the two known description corrections. Document that a revision carries the challenge ID and the challenge identifies the original contribution.
- Limits: selected local schema tests and generated files. The code at the archived channel-8 source and current checkout already sends the challenge ID. No current or historical writer, wire shape or runtime decoder changes in this slice. Remote artifact and checkout qualification remain pending.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — `02-check: rc=2` on clean `b2f8f237` includes two schema comparison failures. `git show 7afc8140:crates/reasonbraid-server/src/api.rs` and the current dispatcher both hand revision work the challenge event ID. `git show c8efd724 -- crates/reasonbraid-core/src/work.rs` identifies exactly two corrected `WorkItem` descriptions. The older 7–8 preservation assertion accidentally read today's shared type.
- [x] **FIX / FOCUSED CHECK** — `python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-server --lib -- node_channel::published_schemas node_channel::schema_history::v8_tests write_historical_channel_7_schemas --include-ignored --test-threads=1` returns rc=0, `test result: ok. 10 passed; 0 failed; 0 ignored`. The test pins the old and corrected description values and compares all remaining serialized bytes.
- [x] **NO REGRESSION** — Read back 16 channel-7, 16 channel-8 and 19 channel-9 ignored files. The 7 and 8 work-item bytes match. Fifteen ordinary 8 and 9 exports match byte for byte. The work item differs only at `target_event_id` and the `revise` variant descriptions, with every other field equal. `git ls-files` reports no output at the export root. `cargo fmt --all -- --check` returns rc=0.
- [x] **LOCKSTEP** — Correct the node-channel revision guidance and describe the exact historical/current schema comparison in the protocol chapter. Advance to tenant transfer grants.
- Commit: REASONBRAID-REPAIR-1763 (leaf GENERATED-ARTIFACTS.6.7).

## Change record — GENERATED-ARTIFACTS.6.8

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1764 | Complete tenant transfer permissions for broadcast receipts
- Behavior: grant the site operator group `SELECT` on `mailbox_broadcast_receipts` for export and `INSERT` for import. Include the incremental command for deployments that already created the group.
- Limits: authorized deployment documentation and owned local PostgreSQL tests. The production transfer manifest already carries this table. No shared server database grants are changed.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Clean `b2f8f237` reports two mismatches at `02-check: rc=2`. Both SQL inventories omit `mailbox_broadcast_receipts`, which appears in the carried table list.
- [x] **FIX / FOCUSED CHECK** — `python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-server --lib -- tenant_export::tests::the_documented_export_grant_is_the_carried_tables tenant_export::tests::the_documented_import_grant_is_the_carried_tables --test-threads=1` returns rc=0 with 2 passed.
- [x] **NO REGRESSION** — `RB_DEMO=0 python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh site_operator_cli tenant_export tenant_import` returns rc=0. The three suites pass 6, 3 and 8 cases with no failures or ignores. The documented restricted role exports a tenant, and a restored broadcast preserves its receipt, delivery and participation on replay. The runner stops and removes `target/pg-tests/run-wpz2atby`.
- [x] **LOCKSTEP** — Update the mdBook deployment permissions and advance to the four PostgreSQL-only cases.
- Commit: REASONBRAID-REPAIR-1764 (leaf GENERATED-ARTIFACTS.6.8).

## Change record — GENERATED-ARTIFACTS.6.9

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1765 | Use the common database fixture for context checks
- Behavior: follow the existing `node_channel` fixture convention in the four Task and System Task context tests. Missing `DATABASE_URL` takes the logged offline skip; the live runner still checks fixture ownership and executes the original test bodies.
- Limits: scoped macOS arm64 test setup and selected live PostgreSQL controls. Native context preparation, capture, refusal and cleanup are covered in the existing tests. No VM, provider, complete local checkpoint or remote qualification is claimed.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Clean `b2f8f237` reports `02-check: rc=2`. Four context test bodies call `expect` after the shared fixture returns `None` and reports `SKIP: DATABASE_URL unset`.
- [x] **FIX / FOCUSED CHECK** — `env -u DATABASE_URL -u RB_TEST_DATABASE python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-server --test node_channel` with the four exact case filters and `--exact --nocapture --test-threads=1` returns rc=0 and prints the database skip for all four. `cargo fmt --all -- --check` returns rc=0.
- [x] **NO REGRESSION** — Run the same locked four cases through `scripts/run_pg_tests.py`'s owned `Cluster` lifecycle. Actual `test result: ok. 4 passed; 0 failed; 0 ignored` in 9.46s with no `SKIP:` line, rc=0. The expected capture, inspection and budget refusals reach the original custody checks. The runner stops and removes `target/pg-tests/run-a60iaivn`.
- [x] **LOCKSTEP** — Document the ordinary and live test split in the building annex and CI guide. The known failures now have focused checks. Restart the full clean checkpoint before publication.
- Commit: REASONBRAID-REPAIR-1765 (leaf GENERATED-ARTIFACTS.6.9).

## Change record — GENERATED-ARTIFACTS.6.10

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1766 | Bind archival adjudication to the reviewed collector guards
- Behavior: compare the baseline's six collector and guard functions against the exact R0093 authored source. Independently check that its loop, hash and save operations preserve DOC0305 apart from the archive guard. Keep the four repair functions bound to DOC0305 and their exact custody substitution. The source receipt records both immutable inputs.
- Limits: scoped source-only comparison, archive regeneration and registry controls. Historical native banks and their qualification retain their recorded scope. The complete checkout verification remains pending.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Clean `38256606` finishes Rust `02-check: rc=0` and stops on `03-python: rc=1` after 2,155 cases with one failure and three errors. All four reach the baseline collector comparison. `git show 39de5723 -- docs/tasks/artifacts/peer-collab/adjudication_baseline.py` shows the split between source predecessor and complete bank custody. The current six routines match R0093 exactly.
- [x] **FIX / FOCUSED CHECK** — `python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py --run test_adjudication_worker_sources.py` returns rc=0, `Ran 9 tests` and `OK`. The added fault cases reject removal of the baseline predecessor guard and matching native-loop drift on both baseline inputs.
- [x] **NO REGRESSION** — Actual `adjudication_repair_pg.py --source-only target/adjudication-prepush.j2Zjyz9l/source.json` through `scripts/project_env.py` returns rc=0. It records both source revisions, regenerates 25,267 bytes and verifies 94 registry entries. The old tracked archive path remains absent. Native qualification remains false. The preflight modifies only ignored target outputs.
- [x] **LOCKSTEP** — Update the mdBook's collector and checkpoint guidance. Restart the full clean pre-push run before the authorized publication.
- Commit: REASONBRAID-REPAIR-1766 (leaf GENERATED-ARTIFACTS.6.10).

## Change record — GENERATED-ARTIFACTS.6.11

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1767 | Exercise work receipts through the previous served channel
- Behavior: the live node-work tests use the server's previous-version constant for corrected work results and known-failure receipts. Missing attempt and command IDs are tested independently. The immediately retired version and the legacy foreign-hold field remain refused.
- Limits: PostgreSQL integration test and book correction. Complete checkpoint, schema export and remote validation remain due.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Clean `f68530ce` passes build, all 132 Rust targets and all 2,155 Python tests. `04-pg-demo` stops with rc=101 when two `node_work` cases post version 7 where their accounting assertions require a served version. The stopped log is `target/checkpoint/20261204T041710Z-f68530ce-vovyk1n1/04-pg-demo.log`.
- [x] **FIX / FOCUSED CHECK** — `python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh node_work` exits 0 with 29 passed, 0 failed and 0 ignored. The missing-attempt and missing-command fixtures reach their respective decoder errors. The retired version receives HTTP 400; valid version 8 events reach the accounting assertions.
- [x] **NO REGRESSION** — The live assertions cover the untouched foreign hold, absent-field and forged-field refusals, unproved binding, one settlement, replay, contradictory result and no contribution for a failure. The runner stops and removes its owned database cluster.
- [x] **LOCKSTEP** — Correct the known-failure history and served-channel text in the book. Restart the full clean pre-push run before publication.
- Commit: REASONBRAID-REPAIR-1767 (leaf GENERATED-ARTIFACTS.6.11).

## Change record — GENERATED-ARTIFACTS.6.12

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1768 | Check private mailbox custody alongside the broadcast table
- Behavior: the private transfer fixture checks twelve populated custody tables and explicitly requires the empty broadcast receipt table. Full bundle and manifest equality still cover the empty table. The existing populated broadcast test exercises participation and repeat delivery.
- Limits: selected owned PostgreSQL controls and book correction. Complete checkpoint, schema export and remote validation remain due.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Clean `73942c78` passes the build, Rust and Python stages, including all 29 node-work cases in live PostgreSQL. `04-pg-demo` stops with rc=101 when the composed mailbox test compares 13 prefix-matched transfer tables to 12 expected private tables. `2b6a1732` added portable broadcast receipts. The stopped log is `target/checkpoint/20261204T052045Z-73942c78-haob19ld/04-pg-demo.log`.
- [x] **FIX / FOCUSED CHECK** — Run the owned `tenant_import` and `message_transactions` suites in the remaining-gate preview recorded in `target/publication-audit-20261204/remaining-pg-r1768.log`. Tenant import reports 8 passed, 0 failed and 0 ignored. The composed send control records native exit 0 and `qualified=True` with its exact private-history round trip.
- [x] **NO REGRESSION** — All twelve private tables still require rows. The export, import and exact re-export compare the same manifest and row set. Host, node and local bindings are excluded. The populated broadcast test verifies transferred participation and delivery idempotency. `cargo fmt --all -- --check` passes.
- [x] **LOCKSTEP** — Document both transfer fixtures and their scope in the messages and site authority chapters. Resume the clean pre-push qualification.
- Commit: REASONBRAID-REPAIR-1768 (leaf GENERATED-ARTIFACTS.6.12).

## Change record — GENERATED-ARTIFACTS.6.13

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1769 | Resolve the Rustix and URL patch releases
- Behavior: lock Rustix 1.1.6 and URL 2.5.9 from the official registry. Cargo selects form_urlencoded 1.2.3 and resolves three Windows dependency edges to the already locked windows-sys 0.61.2.
- Limits: scoped dependency fixes. Four affected packages and fourteen advisories remain open under `.6.14`–`.6.17`. The current publication authorization covers the audited generated history.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The selected PostgreSQL preview completes 26 tests and all 34 demonstration checks. On clean `83ff0e01`, doctrine, secret scan, linked documentation and nine schema writers also pass. `make deny` returns 2 with 16 notices, including RUSTSEC-2026-0486 and RUSTSEC-2026-0592. The actual component logs are under `target/publication-audit-20261204/`.
- [x] **FIX / FOCUSED CHECK** — `cargo update -p rustix@1.1.4 --precise 1.1.6` and `cargo update -p url@2.5.8 --precise 2.5.9` return 0 under the project launcher. The renewed `make deny` omits both notices, retains 14 pending advisories and passes bans, licenses and sources.
- [x] **NO REGRESSION** — `cargo test --locked -p reasonbraid-extract --bin reasonbraid-extract the_tar_extracts_text_entries` and `cargo test --locked -p reasonbraid-server --lib a_same_origin_redirect_still_carries_the_credential` each return 0 with one passing case under the project launcher.
- [x] **SOURCE REVIEW** — The guest-action guard reports only `Cargo.lock` drift. A parsed before/after comparison identifies exactly three package replacements and Windows selections in errno and tempfile. The new Rustix record also uses the existing windows-sys 0.61.2. Advance only the authored guest-action review. The evidence covers static source drift and the focused product cases.
- [x] **LOCKSTEP** — Record the dependency stage and current limits in CI and the building annex. Advance to the MCP SDK slice. Track the observed schema inventory and alias documentation drift under `.6.18`.
- Commit: REASONBRAID-REPAIR-1769 (leaf GENERATED-ARTIFACTS.6.13).

## Change record — GENERATED-ARTIFACTS.6.14

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1770 | Upgrade MCP within the stdio profile
- Behavior: pin rmcp and rmcp-macros to 3.11.0. Use the supported server configuration type and fix the legacy initialization fallback at `2025-11-25`. Clients retain the same server identity and six tools.
- Limits: selected stdio and owned PostgreSQL controls. Upstream Streamable HTTP remains outside the active profile. The Gitoxide, SQLite and Chrono dependency lanes remain open.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The advisory preview flags rmcp 3.2.0 for RUSTSEC-2026-0457, RUSTSEC-2026-0461 and RUSTSEC-2026-0462. Candidate 3.12.1 passes the stdio regression, then `make deny` rejects the two Jiff and Jiff-core versions in its resolved graph. Actual candidate logs are under `target/publication-audit-20261204/`.
- [x] **FIX / FOCUSED CHECK** — `cargo update -p rmcp --precise 3.11.0` and `cargo update -p rmcp-macros --precise 3.11.0` resolve from the last committed lockfile. `make deny` clears the three MCP notices, reports the remaining eleven notices and passes bans, licenses and sources.
- [x] **NO REGRESSION** — `python3 -B scripts/project_env.py bash scripts/run_pg_tests.sh mcp` returns 0 with six library and two stdio cases passing and the database cluster removed. Both a normal legacy initialization and a newer request falling back to `2025-11-25` pass. The six-tool list, typed schemas, live write authorization and read refusal remain covered. `cargo fmt --all -- --check` passes.
- [x] **SOURCE REVIEW** — The guest-action guard reports only `Cargo.lock` drift. The parsed delta replaces both SDK package records, adds unicode-general-category and resolves existing dependency edges in gix-imara-diff, tempfile and winapi-util. Advance the authored review for that exact graph.
- [x] **LOCKSTEP** — Update the mdBook's stdio description and external ledger. `census_external_ledger.py --check` returns 0, and `--triggers` reports current direct base64 lines 0.22 and 0.23 without enabling HTTP. Advance to Gitoxide.
- Commit: REASONBRAID-REPAIR-1770 (leaf GENERATED-ARTIFACTS.6.14).

## Change record — GENERATED-ARTIFACTS.6.15

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1771 | Resolve the Gitoxide Heapless path with a source-only patch
- Behavior: use the published Faster Hex 0.10.1 source in a workspace patch with Heapless 0.9.4. The Gitoxide and classified HTTP versions continue to build against their existing API.
- Limits: scoped source workspace and evidence controls. The normal dependency check retains the SQLite and Chrono findings. The upstream patch retirement is owned by `.6.15.1`.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The locked Faster Hex 0.10.1 supports Gitoxide's hash and packet-line packages and resolves Heapless 0.8. The 0.91 Gitoxide preview drops affected Heapless but introduces duplicate base64, lock_api, parking_lot and parking_lot_core versions. Its classified HTTP interface also fails the existing server compile. Original results remain in the publication audit directory.
- [x] **FIX / FOCUSED CHECK** — Verify the published Faster Hex archive against the old lock checksum. All nine retained implementation and license files match the archive bytes. A new authored manifest chooses patched Heapless, and `make deny` reports only the two remaining advisories with bans, licenses and sources passing.
- [x] **NO REGRESSION** — Under the project launcher, `cargo test --locked -p reasonbraid-server --lib the_acquisition_resolves_the_commit_and_measures` and the same target filtered to `an_allowed_redirect_hop_is_still_followed` each pass. `bash scripts/run_pg_tests.sh evidence_git_snapshot` passes all five cases and removes the owned cluster. An ignored isolated copy passes `cargo check --offline --lib --no-default-features` and all 23 retained tests with `cargo test --lib`. The latter reports three upstream test-only dead-code warnings. Workspace formatting and locked metadata pass.
- [x] **SOURCE REVIEW** — The guest-action guard identifies `Cargo.toml` and `Cargo.lock`. The workspace root selects the repository-relative source patch. The lock delta changes the Faster Hex custody from the verified registry archive to that authored source and advances Heapless to the patched release. Advance only the authored guest-action review.
- [x] **COMMIT INTEGRATION** — The normal hook initially refuses the MIT patch because the licence audit compares every tracked manifest with the workspace grant. Limit root grant comparison to first-party manifests and audit each configured excluded vendor patch against its own tracked texts. `scripts/check_licence_grant.sh --self-test` passes 16 workspace and 4 local patch cases. The native audit verifies all 14 workspace manifests and the MIT patch. Package provenance goes in the existing book chapter and task record.
- [x] **LOCKSTEP** — Document the source dependency in the building and acquisition chapters. Keep the upstream-compatible replacement scheduled and advance to the SQLite fix.
- Commit: REASONBRAID-REPAIR-1771 (leaf GENERATED-ARTIFACTS.6.15).

## Change record — GENERATED-ARTIFACTS.6.16

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1772 | Select patched bundled SQLite within SQLx 0.8
- Behavior: the SQLx SQLite source patch selects libsqlite3-sys 0.39.1 and bundled SQLite 3.54.1. The workspace uses the same SQLx 0.8 driver APIs and journal migrations.
- Limits: scoped source and native database checks. The Chrono finding remains open. The separately owned SQLx 0.9 migration and publication rollback rehearsal retain their full boundaries.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The advisory gate flags the locked libsqlite3-sys 0.30.1 as RUSTSEC-2026-0459. SQLx 0.8 requires that line. SQLx 0.9 accepts the fixed bindings and introduces `SqlSafeStr` for query entry points. The existing tree has dynamic SQL callers requiring review across both databases.
- [x] **FIX / FOCUSED CHECK** — Verify the published SQLx SQLite 0.8.6 archive against the old Cargo lock checksum. Retain 50 Rust and licence files byte for byte, including the private worker under a distinct filename. Add the final LF to the original Apache licence text and make the migration duration conversion explicit. Parsed feature and dependency declarations keep the original contract apart from the new binding requirement. `cargo update -p sqlx-sqlite --precise 0.8.6` selects the local driver and libsqlite3-sys 0.39.1. `make deny` leaves only RUSTSEC-2026-0543 and passes bans, licences and sources. The node feature graph enables bundled SQLite, and the published C source declares SQLite 3.54.1.
- [x] **NO REGRESSION** — Under the project launcher `cargo test --locked -p reasonbraid-node --lib journal::tests` passes 19 cases, `cargo test --locked -p reasonbraid-node --test journal_cli` passes 6, and `bash scripts/run_pg_tests.sh atomic_transaction` passes 6 with owned database cleanup. `cargo fmt --all -- --check` passes.
- [x] **COMMIT INTEGRATION** — `FILE-TERMINATION` catches the published Apache notice's missing LF. `STORAGE-LOCALITY` mistakes an elapsed duration bound to `_sqlx_migrations.execution_time` for a clock used as a path. Make the `Duration::as_nanos` call explicit while keeping the same integer binding. `POSITIONAL-REF` also finds 12 existing node `worker.rs` references that become ambiguous upon vendoring. Give the private SQLite worker a distinct filename while preserving its module name and bytes. The native termination, locality and positional gates pass, and the 19 journal and six CLI tests pass again on the final driver through the ordinary build review.
- [x] **SOURCE REVIEW** — The guest-action guard identifies only `Cargo.toml` and `Cargo.lock`. The workspace adds one excluded, repository-relative SQLite driver path with the original dual licence. Beside the two source/version changes, the parsed lock delta has five dependency edges selecting existing package versions.
- [x] **STAGED REVIEW** — The original driver has three Markdown hard breaks in doc comments. Preserve those bytes and compare every retained Rust and licence blob with the verified archive. The expected deltas are the final Apache licence LF, the migration duration conversion and the private connection module's source path. The SQLite worker source has identical upstream bytes. The authored changes pass the staged whitespace check.
- [x] **LOCKSTEP** — Update the mdBook's journal and build guidance. Document the SQLx upgrade trigger in the qualification review. Advance to removing unmaintained Chrono under `.6.17`.
- Commit: REASONBRAID-REPAIR-1772 (leaf GENERATED-ARTIFACTS.6.16).

## Change record — GENERATED-ARTIFACTS.6.17.1

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1773 | Narrow the PDF extraction dependency features
- Behavior: the extraction worker selects the PDF reader's existing Rayon and Time features explicitly. The PDF reader no longer pulls in Chrono or Jiff.
- Limits: scoped PDF and stdio checks. Other consumers still require Chrono and the publication advisory gate remains open.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The locked inverse dependency tree names `lopdf 0.44.0` as a Chrono consumer. Its published default features enable Rayon, Time, Chrono and Jiff. The PDF path calls its document loader, object and text APIs.
- [x] **FIX / FOCUSED CHECK** — Disable defaults and select Rayon and Time. `cargo tree --offline -p reasonbraid-extract -e features -i lopdf` shows only those features. `cargo tree --offline --locked -i chrono --depth 1` omits `lopdf`. The lock delta removes exactly its two optional date dependency edges.
- [x] **NO REGRESSION** — Under the project launcher, `cargo test --offline --locked -p reasonbraid-extract --bin reasonbraid-extract the_pdf -- --test-threads=1` passes two cases for text, parent digest, `pdf_javascript` and unsupported media. `cargo test --offline --locked -p reasonbraid-extract --test worker_roundtrip -- --test-threads=1` passes the existing successful and refused stdio requests.
- [x] **SOURCE REVIEW / LOCKSTEP** — The guest-action guard identifies `Cargo.lock` alone. Review its two dropped edges and update the static source decision. Document the PDF build features and test invocation in the mdBook. Advance to the Atom slice.
- Commit: REASONBRAID-REPAIR-1773 (leaf GENERATED-ARTIFACTS.6.17.1).

## Change record — GENERATED-ARTIFACTS.6.17.2.1

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1774 | Pin the Atom worker's compatibility before replacing its parser
- Behavior: the standard stdio tests now exercise ordered HTML, XHTML and CDATA text, legacy date forms and Latin-1 input. They also observe the named refusals for invalid dates and text types.
- Limits: compatibility controls only. The existing parser and dependency selection remain in service until `.6.17.2.2`.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The two earlier stdio tests cover plain text and malformed input. Through `target/debug/reasonbraid-extract` on clean `4deeb185`, four controlled requests return exact rich-content chunks, Latin-1 text and the two named refusals. The current Atom and date parser manifests require Chrono. Alternative parser documentation shows either a Chrono dependency, Atom generation only, or narrower content support.
- [x] **FIX / FOCUSED CHECK** — Share the worker spawn and JSON exchange across the integration cases. `cargo test --offline --locked -p reasonbraid-extract --test worker_roundtrip -- --test-threads=1` passes the three new controls through the native binary. They assert the measured results and distinguish invalid-date and invalid-type refusals.
- [x] **NO REGRESSION** — The same `worker_roundtrip` run reports `test result: ok. 5 passed; 0 failed`. The two existing cases still verify the plain feed's derived chunks and the malformed feed's named refusal and successful process exit.
- [x] **LOCKSTEP** — Document the extraction behavior and the baseline checks in the acquisition chapter. The next slice must preserve inherited Quick XML encoding support when it removes the Atom package edges.
- Commit: REASONBRAID-REPAIR-1774 (leaf GENERATED-ARTIFACTS.6.17.2.1).

## Change record — GENERATED-ARTIFACTS.6.17.2.2

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1775 | Remove Chrono from the extraction worker dependency graph
- Behavior: the R2 worker projects Atom text through Quick XML and validates supported date forms with Time. The extractor retains XML encoding support for Atom and RSS and retires the Atom package and its builder and date dependencies.
- Limits: extractor compatibility checks and the named replay corpus. Chrono still blocks the workspace advisory gate through other dependency paths. The `pin-project-lite` yank warning has its own next slice.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The locked `atom_syndication 0.12.10` and `diligent-date-parser 0.1.5` both require Chrono. The old worker returns text, HTML and XHTML and accepts legacy feed dates in the cases recorded by `.6.17.2.1`. The previously selected Quick XML encoding feature came through the Atom crate.
- [x] **FIX / FOCUSED CHECK** — Project the Atom fields directly with the existing XML reader and Time. Retain the reader's encoding feature explicitly. The locked extraction dependency tree contains Quick XML and Time and contains no Chrono, Atom SDK or diligent date parser packages. Both feed unit cases and all five stdio controls pass. `cargo clippy --offline --locked -p reasonbraid-extract --bin reasonbraid-extract -- -D warnings` passes.
- [x] **NO REGRESSION** — Compare the retained original binary and current worker through stdin with 62 same-volume inputs covering past date cases, chunk order, encoding, malformed values and RSS routing. The first comparison finds one weekday/date mismatch accepted by Time. Restore the weekday check and retain a regression case. The final comparison returns 62 of 62 byte-identical responses, including named refusals. The replay files remain ignored in `target/r1775-atom-comparison-poqpv1xi/`.
- [x] **SOURCE REVIEW / DEPENDENCY GATE** — The guest-action guard identifies `Cargo.lock` alone. Seven now-unreachable packages leave with the Atom crate. The existing Time package becomes a direct dependency with zero new package versions. Remove the three stale Darling duplicate skips. Final `make deny` passes bans, licences and sources and still reports the Chrono advisory and newly yanked `pin-project-lite 0.2.17`. Schedule `.6.19` before the next SDK slice.
- [x] **LOCKSTEP** — Update the mdBook's feed and build guidance with the current parser and focused evidence. Advance to `.6.19` with the MCP and other remaining Chrono consumers still owned.
- Commit: REASONBRAID-REPAIR-1775 (leaf GENERATED-ARTIFACTS.6.17.2.2).

## Change record — GENERATED-ARTIFACTS.6.19

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1776 | Select the non-yanked pin-project-lite patch
- Behavior: the workspace resolves `pin-project-lite` to the published `0.2.19` release. The lock changes only that package's version and checksum.
- Limits: scoped dependency and native mailbox reconnect checks. Chrono still blocks the workspace advisory gate pending the remaining consumers.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The normal `make deny` in `.6.17.2.2` reports `warning[yanked]` for the locked `pin-project-lite 0.2.17`. The Dec 2 `0.2.19` release fixes parser checks around pinned drops. See [the upstream release](https://github.com/taiki-e/pin-project-lite/releases/tag/v0.2.19).
- [x] **FIX / FOCUSED CHECK** — `cargo update -p pin-project-lite --precise 0.2.19` reports the single patch update. A parsed lock comparison verifies that only version and checksum change. `cargo tree --locked --offline -i pin-project-lite --depth 0` shows the single resolved version. The normal `make deny` removes the yank warning and reports only the Chrono advisory, with bans, licences and sources passing.
- [x] **NO REGRESSION** — Under the project launcher one worker builds the production binary with `cargo build --locked -p reasonbraid-cli --bin rb -j1`. The rebuilt `rb mailbox wait --until-mail --json` runs against an owned loopback fixture and exits zero. It receives the queued message after a `server_stopping` event, two subscriptions and two inbox reads with the same role. The version-3 saved role bytes match before and after the wait.
- [x] **SOURCE REVIEW / LOCKSTEP** — The guest-action guard identifies `Cargo.lock` alone. Update the scoped decision for the verified single-version update. Update the mdBook's gate evidence and advance to the MCP dependency slice.
- Commit: REASONBRAID-REPAIR-1776 (leaf GENERATED-ARTIFACTS.6.19).

## Change record — GENERATED-ARTIFACTS.6.17.3.1

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1777 | Converge Gitoxide's date dependency on Jiff 1
- Behavior: the workspace builds Gitoxide's 0.16 date API using Jiff 1.1.0 with a repository-relative Gix date source patch. The package uses the Apache-2.0 option offered upstream and carries both published notices.
- Limits: scoped Git date and acquisition checks. The upstream patch retirement is owned by `.6.17.3.1.1`. The MCP and remaining workspace Chrono consumers retain separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The locked inverse graph shows `gix-date 0.16.0` as the sole direct user of Jiff 0.2. The current MCP 3.12.1 release requires Jiff 1 even when its optional Chrono feature is off. The attempted manifest-only change fails on Jiff's renamed zoned type and conversion methods. The cached registry index shows Jiff 1 begins at `gix-date 0.19.0`, outside the current Gitoxide family's 0.16 requirement.
- [x] **FIX / FOCUSED CHECK** — Verify the `gix-date 0.16.0` archive SHA-256 against the old Cargo lock. Adapt the Jiff API calls and retain `gix_date::Zoned` and `Time::to_zoned`. `cargo update --offline -p gix-date --precise 0.16.0` selects the local source and one Jiff 1.1.0 family. The final `make deny` passes bans, licences and sources and still reports the Chrono advisory.
- [x] **NO REGRESSION** — Under the project launcher `cargo test --offline --locked --manifest-path vendor/gix-date/Cargo.toml --lib -j1 -- --test-threads=1` passes two raw-date cases. The owned comparison under `target/r1777-git-date-comparison-wlo442xl/` matches the registry driver on ten valid timestamps and one invalid value, including relative dates, offsets and formatted output. The final `cargo test --offline --locked -p reasonbraid-server --lib -j1 -- the_acquisition_resolves_the_commit_and_measures an_annotated_tag_resolves_to_its_commit --test-threads=1` passes both cases.
- [x] **COMMIT INTEGRATION** — `POSITIONAL-REF` reports 20 ambiguous `git.rs` citations when the vendor file has its original basename. Select a distinct filename for the private parser. The upstream MIT file has no copyright header and the Apache file stops after the numbered terms. The upstream project explicitly offers Apache-2.0. Use the complete canonical Apache distribution text whose numbered terms match, mark the seven modified Rust sources and retain both published notices verbatim. `POSITIONAL-REF`, `FILE-TERMINATION` and `LICENCE-GRANT` pass. See [the upstream licence options](https://github.com/GitoxideLabs/gitoxide#license) and [the Apache-2.0 text](https://www.apache.org/licenses/LICENSE-2.0).
- [x] **SOURCE REVIEW / LOCKSTEP** — The guest-action guard identifies `Cargo.toml` and `Cargo.lock`. The lock delta changes the date crate's source and its five Jiff family pins. Document the patch, distribution terms and retirement trigger in the mdBook. Advance to the MCP SDK migration.
- Commit: REASONBRAID-REPAIR-1777 (leaf GENERATED-ARTIFACTS.6.17.3.1).

## Change record — GENERATED-ARTIFACTS.6.17.3.2

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1778 | Remove the MCP SDK's Chrono dependency edge
- Behavior: pin `rmcp` and `rmcp-macros` to `3.12.1` using the existing stdio feature set. SDK dates use the shared Jiff 1.1.0 package. The six-tool stdio profile continues to negotiate the configured `2025-11-25` fallback.
- Limits: scoped stdio and owned PostgreSQL checks. The application's other Chrono paths and the A2A SDK migration retain their own owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The locked `rmcp 3.11.0` directly depends on Chrono. The earlier 3.12.1 candidate duplicated the Jiff family, which `.6.17.3.1` converged. The published 3.12.1 crate makes Chrono optional and uses Jiff 1. See [the SDK release](https://github.com/modelcontextprotocol/rust-sdk/releases/tag/rmcp-v3.12.1).
- [x] **FIX / FOCUSED CHECK** — `cargo update --offline -p rmcp --precise 3.12.1` updates the SDK and matching macros. `cargo tree --locked --offline -p reasonbraid-mcp -e features -i rmcp` shows the stdio feature set with the SDK's Chrono option off. The inverse Jiff tree shows both `rmcp` and `gix-date` using the single `1.1.0` package. `make deny` passes bans, licences and sources and still reports the workspace Chrono advisory.
- [x] **NO REGRESSION** — Under the project launcher, `python3 -B scripts/run_pg_tests.py mcp` with a single Cargo worker and `RB_DEMO=0` runs the focused package tests. All six library and two stdio cases pass, covering the real transport, server identity, complete tool list, fallback, schemas, live write round trip and read refusal. The runner stops and removes its owned database cluster.
- [x] **COMMIT INTEGRATION** — The first hook flags the ledger's previous `rmcp 3.11.0` pin. Update the external ledger with both verified 3.12.1 package pins. `census_external_ledger.py --check` passes, and its self-test rises from 34 of 35 to 35 of 35 passing checks. `--triggers` reports the existing `base64 0.22` and `0.23` declarations still differ, so the HTTP trigger stays inactive.
- [x] **SOURCE REVIEW / LOCKSTEP** — The guest-action guard identifies `Cargo.lock` alone. Besides the two SDK version changes, Cargo selects existing versions for four Windows dependency edges and one Hashbrown edge. Record the SDK and fallback in the mdBook and advance to the A2A dependency slice.
- Commit: REASONBRAID-REPAIR-1778 (leaf GENERATED-ARTIFACTS.6.17.3.2).

## Change record — GENERATED-ARTIFACTS.6.17.4

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1779 | Remove the A2A SDK's Chrono dependency edge
- Behavior: the A2A facade builds the verified `a2a-lf 0.3.0` core with Time `0.3.55`. Task fields retain their UTC `Z` suffix and grouped fractional precision. Generated error metadata keeps its UTC `+00:00` suffix.
- Limits: scoped JSON-RPC serialization. The patch changes the SDK's Rust field type for the two timestamps. A2A transport and external conformance remain under `SIGNOFF-REPAIR.6.3.2`. Other workspace Chrono consumers remain under `.6.17.5`.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The live Cargo index shows a mandatory Chrono edge in every `a2a-lf` release through `0.4.3`. The retained `0.3.0` archive matches the old lock's SHA-256. Its three timestamp sites are the two task fields and the generated JSON-RPC error metadata.
- [x] **FIX / FOCUSED CHECK** — Apply the local source patch. The scoped locked dependency tree selects Time `0.3.55` and omits Chrono. `cargo test -p reasonbraid-a2a --offline` passes all six tests. The timestamp control catches Jiff's refusal of the year-9999 endpoint and verifies both endpoints with Time.
- [x] **NO REGRESSION** — Run the compatibility control first against the registry SDK (1 passed). The final run checks suffixes, fractional precision, offset conversion, invalid values and optional fields, plus the same message, error and task ID controls. `cargo deny check bans licenses sources` passes on the final selection.
- [x] **COMMIT INTEGRATION** — The initial hook identifies the upstream README as an unrouted tracked document. Give the pinned 782-byte copy a route with its measured ceiling in the documentation registry.
- [x] **SOURCE REVIEW / LOCKSTEP** — Verify the archive's authored bytes and retain `LICENSE.md` from the exact published SDK commit under `vendor/a2a-lf/LICENSE-APACHE`. Record the patch and its retirement trigger in the external ledger and mdBook. Advance to the workspace timestamp boundary.
- Commit: REASONBRAID-REPAIR-1779 (leaf GENERATED-ARTIFACTS.6.17.4).

## Change record — GENERATED-ARTIFACTS.6.17.5.1

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1780 | Preserve UTC timestamp output and migrate release signing
- Behavior: `rb-release-manifest generate` uses the shared Time-backed UTC clock and formatter. The signed `created_at` string keeps the original suffix and fractional precision. Existing manifest verification and re-signing continue to use the stored timestamp text.
- Limits: matched output and exercised release signing. The workspace's timestamp readers, schema and SQLx codecs remain on their existing paths under `.6.17.5`.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The release binary declares Chrono for one clock sample. Other existing wire contracts require signed extended years as far as `-262143` and `+262142`, and the independent reader preserves leap-second ordering.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib utc_timestamp_output_matches_the_previous_clock --locked --offline` passes. It compares 15 valid and invalid inputs with the original Chrono formatter, including the extended endpoints, the Unix epoch, leap seconds, each fractional width and overflow. The three-instants ordering control passes.
- [x] **NO REGRESSION** — `cargo test -p reasonbraid-release-tool --test manifest --locked --offline` passes all three real binary scenarios, including original timestamp shape, re-signing with identical manifest bytes, public-key verification and tamper refusals.
- [x] **SOURCE REVIEW / LOCKSTEP** — Record the added core Time edge with signed extended years and the removed release-tool Chrono edge in the scoped source review. The dependency package versions stay fixed. Update the mdBook release chapter and advance to the timestamp reader and schema.
- Commit: REASONBRAID-REPAIR-1780 (leaf GENERATED-ARTIFACTS.6.17.5.1).

## Change record — GENERATED-ARTIFACTS.6.17.5.2

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1781 | Preserve mailbox UTC timestamp input and schema
- Behavior: the Time-backed input and output codec handles the prepared reservation's `issued_at` and `expires_at` JSON. It preserves canonical UTC, fractional precision, extended years, leap-second ordering and the existing `date-time` schema.
- Limits: scoped prepared reservation wire fields. Their Rust type and the remaining timestamp fields and SQLx codecs are still owned by the parent.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The previous JSON reader accepts offset variants, additional spaces, signed extended years and leap seconds. The initial focused comparison identifies Time's generic offset acceptance of `+24:00`, which the previous reader rejects.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline -- utc_timestamp mailbox::codec::tests` passes all six cases after bounding the offsets to hours 00–23 and minutes 00–59. Compare 25 JSON inputs with Chrono and compare the two generated timestamp schema projections.
- [x] **NO REGRESSION** — The same run preserves the real prepared command's exact maximum encoded byte count and ordered reservation window. Both actual reservation schema properties remain strings with `date-time` format. Invalid values still receive the bounded codec's existing refusal.
- [x] **A2A TIMESTAMP DELIMITER** — The SDK smoke test first accepts `2026-12-04X00:00:00Z` because Time's RFC 3339 reader skips the separator byte. Validate the existing delimiter before the Time parse. `cargo test -p reasonbraid-a2a --offline --locked` passes all six cases, including the refusal.
- [x] **LOCKSTEP** — Document the existing date representation in the prepared response section. Move the frontier to the MCP crate's direct dependencies.
- Commit: REASONBRAID-REPAIR-1781 (leaf GENERATED-ARTIFACTS.6.17.5.2).

## Change record — GENERATED-ARTIFACTS.6.17.5.3

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1782 | Retire the MCP crate's direct Chrono edges
- Behavior: the MCP process uses the shared server handlers with no direct SQLx Chrono feature. Test deadlines use Time. The site-authority fixture converts the standard wall clock to the type of the existing site validity window.
- Limits: scoped MCP dependencies and live controls. The server still provides its existing SQLx Chrono codec.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The MCP crate requests SQLx's Chrono feature and its live deadline test directly depends on Chrono. The first run after removing the declaration reaches the by-path server fixture, which also imports Chrono. The runner stops its cluster and retains failure evidence in ignored `target/pg-tests/run-2zzzrtk5/`.
- [x] **FIX / FOCUSED CHECK** — `cargo tree -p reasonbraid-mcp --offline --depth 1` shows Time in place of Chrono in the direct test graph. The crate no longer requests the SQLx Chrono feature. Use `SystemTime` for the shared fixture and convert at the existing `Scope` field boundary. No package versions change.
- [x] **NO REGRESSION** — Under the project launcher, `python3 -B scripts/run_pg_tests.py mcp` with a single Cargo worker and `RB_DEMO=0` passes all six library and two stdio tests. Coverage includes the qualified live write path with the shared site fixture, the live read refusal and the pinned fallback. The successful run stops and removes its owned cluster.
- [x] **SOURCE REVIEW / LOCKSTEP** — Record the locked test edge and supported database scope in the review and book. Advance to the CLI clock and saved-check-in migration.
- Commit: REASONBRAID-REPAIR-1782 (leaf GENERATED-ARTIFACTS.6.17.5.3).

## Change record — GENERATED-ARTIFACTS.6.17.5.4

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1783 | Preserve CLI mailbox clocks and saved check-ins
- Behavior: the CLI uses the shared UTC clock and codec for check-ins, paired observations, recorded review times and wake-candidate cutoffs. The check-in stores the existing Unix millisecond fields and emits the same three-digit UTC strings. Wake uses the existing offset-aware comparison.
- Limits: scoped CLI timing and mailbox behavior. This slice leaves the adapter and storage codec migrations to their own leaves. The CLI has no direct Chrono declaration, and core still includes Chrono during the transition.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The CLI uses Chrono for the check-in strict parser, persisted epoch conversions and paired timestamps. The wake candidate query uses the relaxed UTC parser for its cutoff and message dates. Changing both to a single input grammar would change supported commands.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib utc_timestamp --offline` passes three tests. The new control compares 12 strict inputs and nine persisted millisecond cases with Chrono, including leap seconds, negative epochs, explicit offsets and range endpoints.
- [x] **NO REGRESSION** — Under the project launcher, `cargo test -p reasonbraid-cli --test mailbox_commands --locked --offline -- paired_codex_session_state_uses_only_exact_metadata waiting_check_in_survives_reopen_and_refuses_a_stale_revision policy_review_uses_prior_task_findings_without_reopening_the_turn mailbox_wake_candidates_filter_new_mail_without_exposing_contents` passes all four actual CLI scenarios on isolated loopback and Unix-socket fixtures. The scenarios cover metadata-only observations, reopen and stale revision, fixed check-in submission behavior, the existing review evidence path and a strictly later wake cutoff.
- [x] **SOURCE REVIEW / LOCKSTEP** — The CLI's lock record replaces its direct Chrono edge with Time for test clocks. No package versions change. Document saved format and cutoff behavior and advance to the adapter date migration.
- Commit: REASONBRAID-REPAIR-1783 (leaf GENERATED-ARTIFACTS.6.17.5.4).

## Change record — GENERATED-ARTIFACTS.6.17.5.5.1

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1784 | Preserve benchmark UTC stamps and derive corpus location at runtime
- Behavior: `rb-bench` samples Time for its UTC stamps and resolves default corpus and report paths from the current checkout. Explicit corpus and output options remain available. Existing default names remain protected by exclusive creation.
- Limits: scoped scripted benchmark and a same-volume relocation control. Real-provider runs and the SDK deadline type are separate.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Build the original `rb-bench` and run it inside `target/r1784-bench-relocation-nb_rp35u/`, a checkout-shaped fixture with a distinct `fact-relocated` case. The default binary returns `no cases selected` and writes no report because it reads the build checkout's corpus. The former tracked-source classification does not establish portable binary behavior.
- [x] **FIX / FOCUSED CHECK** — `cargo build -p reasonbraid-adapter --bin rb-bench --offline` passes. Run the new binary from the relocated fixture's nested `migrations/` directory with `--agent scripted --workflow single --case fact-relocated --max-calls 1`. It selects the fixture case and writes the expected report and digest under the fixture's `target/bench/`. The report's UTC run stamp fits the observed start/end interval.
- [x] **NO REGRESSION** — Pre-create the candidate output names for the test window. The actual run uses a `-1` suffix and leaves every existing marker byte-identical. An independent scripted run with `--corpus override-corpus --out target/manual` verifies the explicit input digest and original case. Both arms generate the JSON and Markdown reports only in ignored local storage.
- [x] **SOURCE REVIEW / LOCKSTEP** — The lock adds the existing Time package to the adapter dependency record. Keep the UTC names and current-checkout behavior in the mdBook. Advance to the separately owned SDK deadline migration.
- Commit: REASONBRAID-REPAIR-1784 (leaf GENERATED-ARTIFACTS.6.17.5.5.1).

## Change record — GENERATED-ARTIFACTS.6.17.5.5.2

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1785 | Move adapter deadlines to the versioned UTC timestamp
- Behavior: SDK 2 uses `UtcTimestamp` for `RunRequest.deadline` and preserves the JSON window, Node deadline comparisons and scoped guest payload versions. The existing allowlist SDK check refuses a signed SDK 1 report for SDK 2.
- Limits: scoped adapter and affected Node boundaries. Real-provider qualification remains pending. Earlier report signatures and evidence retain their original scope.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The remaining adapter Chrono edge serves the public deadline field. Its type changes require an SDK token increment, even when the JSON shape is preserved.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-adapter --offline --lib -- contract::tests allowlist::tests` passes five cases. `cargo test -p reasonbraid-adapter --offline --locked --test adapter_conformance` passes all six offline cases, including all three adapter implementations and exact original operation ownership. `cargo test -p reasonbraid-adapter --test third_party_certification --locked --offline` passes nine cases, including the book example and historical-version refusal. The compatibility matrix gate passes.
- [x] **NO REGRESSION** — `cargo test -p reasonbraid-node --lib --locked --offline -- guest_adapter::tests guest_task::tests guest_mailbox::tests` passes eight cases, including exact deadline and independent reader controls. The first Worker build identifies five fixture assignments still using the old Rust type. Convert them and the matching server fixture at their request boundaries. The native `worker_delivery` run passes both `task_preparation_keeps_original_work_custody_and_refuses_fabricated_intent` and `bound_guest_fixture_attachment_keeps_original_root_and_once_only_start`; the `reasonbraid-server --test node_channel --no-run` target compiles. Unexecuted provider and native integration claims remain in their separate qualification scope.
- [x] **COMMIT GUARD / REPAIR** — The first normal commit stops at `ACTION-BOUNDARY`: eight reviewed source regions have moved and the deadline-widening mutation still names the old expression. Compare the eight staged regions to their exact committed review pins. The differences are exact UTC conversions and SDK comment updates. Renew only those bindings and update the mutation to remove the same equality check. `scripts/check_action_boundary.sh --self-test` passes its 153 scope negatives, including the deadline case, and the production census reports seven adapters and seven false tool declarations. The production guard retains its original scope and no test cases are removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Verify the scoped registry and guest-action review with the owning change record staged. The mailbox source review reports preparation111 and consumer59 unchanged local input files. Carry the current SDK token and recomputed example digest in the book and preserve earlier report evidence in its prior scope. Advance to the PostgreSQL timestamp boundary.
- Commit: REASONBRAID-REPAIR-1785 (leaf GENERATED-ARTIFACTS.6.17.5.5.2).

## Change record — GENERATED-ARTIFACTS.6.17.5.6

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1786 | Preserve site scope timestamps through the PostgreSQL Time codec
- Behavior: site-boundary and site-grant issuance bind the normalized validity window using the existing Time package and SQLx PostgreSQL driver.
- Limits: PostgreSQL scope writes. Later timestamp reading, other server fields, SQLite and full dependency verification have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The active Chrono codec binds both scope windows after whole-microsecond normalization. A direct unnormalized Time bind could shift a value before the PostgreSQL epoch by a microsecond. The API also supports extended years. ROADMAP §9.5 and §16.4 require the persisted instant and authority decision to agree across the transition.
- [x] **FIX / FOCUSED CHECK** — `RB_DEMO=0 CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py site_authority` passes all 13 selected PostgreSQL controls and removes its owned cluster. The new case reads both stored endpoints with Time and compares them in the database with Chrono binds. It verifies floor-to-microsecond behavior just before the Unix epoch, preservation of year `+10000`, the identical parent/child window, the exact receipt and audit values, and the one-microsecond overreach refusal.
- [x] **NO REGRESSION** — The existing `actual_parent_binding_and_every_usable_grant_are_checked`, `audit_failure_rolls_back_the_registry_effect` and `validity_is_evaluated_after_the_guard_wait_using_database_time` cases pass in that same run. They cover the parent identity, rollback, and expiry after a real guard wait.
- [x] **COMMIT GUARD / REPAIR** — The first normal commit stops at `BOUND-INSTANTS`. Destructuring the encoded window into separate locals hid their provenance and the linkage to the returned scope. Bind each timestamp through the checked scope so the existing census follows the scope used in the audit and receipt. `python3 -B scripts/census_bound_instants.py --check` passes with the same four `normalized` judgments across 80 sites and 78 keys. All 13 PostgreSQL cases pass again on these final bind sites and the runner removes its cluster.
- [x] **SOURCE REVIEW / LOCKSTEP** — The locked inverse feature trees show Time on PostgreSQL and the existing SQLite feature set. Only three dependency edges are added and no package version changes. The guest-action guard passes for 660 inputs. Document the clock and normalization behavior and advance to the SQLite cache boundary.
- Commit: REASONBRAID-REPAIR-1786 (leaf GENERATED-ARTIFACTS.6.17.5.6).

## Change record — GENERATED-ARTIFACTS.6.17.5.7

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1787 | Preserve cached admission timestamps through the shared UTC codec
- Behavior: the two Node command ingress paths write cached admission time in the existing UTC spelling. The SQLite readers share the strict parser and compare retry decisions by their exact instants.
- Limits: scoped SQLite admission metadata. The wire channel, policy clock and other journal timestamps have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Handshake and Worker poll each format the server's decision time. The admission reader and retry observation compare the stored RFC3339 text with separate Chrono call sites. Preserve ROADMAP §9.5 data compatibility and the `commands.decided_at` corruption result while centralizing the clock representation at this boundary.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-node --lib --locked --offline journal::retry_admission::tests` passes all seven journal controls. The new case confirms equal instants with different offsets preserve history and retry count, and a one-nanosecond change at the same cursor gives a typed refusal. `cargo test -p reasonbraid-core --lib --locked --offline utc_timestamp` passes all three differential controls, including the writer's existing UTC text and reader input range.
- [x] **NO REGRESSION** — The selected `cargo test -p reasonbraid-node --test worker_cached_decision --locked --offline` run passes `a_fresh_epoch_current_cached_allow_dispatches`, `a_replayed_decision_dispatches_however_old_the_first_delivery_was`, and `cached_admission_range_refuses_corrupt_rows_without_unwinding_worker`. The corrupt date and negative epoch preserve their field-specific failures, and the valid upper RFC3339 endpoint retains its nanoseconds and TTL.
- [x] **SOURCE REVIEW / LOCKSTEP** — The exact action-boundary review reports just the Worker tick formatting expression changed. Renew that scoped pin and preserve the remaining production bindings and controls. The guest-action guard passes all 660 inputs, and the mailbox worker source sets are unchanged. Document the stored spelling, comparison and retry history in the book. Move next to checked clock correction.
- Commit: REASONBRAID-REPAIR-1787 (leaf GENERATED-ARTIFACTS.6.17.5.7).

## Change record — GENERATED-ARTIFACTS.6.17.5.8

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1788 | Preserve checked journal clock shifts through the shared UTC type
- Behavior: an immutable journal clock snapshot applies its existing signed offset with checked whole-millisecond arithmetic and retains subsecond precision and the existing leap-second behavior.
- Limits: scoped clock-correction conversion. Clock sampling and midpoint estimation, the public date types, and full runtime qualification have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The journal applies `Chrono` duration addition and subtraction to cached-decision and reservation validity clocks. The stored extreme-value refusal and the same-clock boundaries in ROADMAP §11.4 and `docs/decisions/2026-10-26_checked-node-clock-snapshots.md` still apply. The prior source inventory names the adapter deadline field and Node caller. Include the two core UTC files when their arithmetic enters the guarded path.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline utc_timestamp` passes all four cases. The new differential test compares 135 combinations of signed millisecond shifts with the original Chrono operation. Ordinary and leap-second precision, rollover, the Unix epoch, outer calendar endpoints and the offset extrema match.
- [x] **BUILD GUARD / REPAIR** — The first Node test build refuses the changed shared review instrument under the old mailbox approvals. Compare complete contracts from the immutable R1636 preparation and R1634 consumer trees against the current source inventories. Both canonical records match exactly at 111 and 59 files, including the namespace and profile bounds. The single instrument change adds exactly two paths to the guest-action Rust inputs. Renew the two mailbox approvals for that instrument after checking the exact records.
- [x] **NO REGRESSION** — `cargo test -p reasonbraid-node --test worker_cached_decision --test supervisor_budget --locked --offline clock` passes five Worker cases and one Supervisor case. Both skew signs, signed offset extremes, date overflow and the measured reservation applicability boundary retain their results. The actual contract generator emits byte-for-byte identical preparation and consumer encodings under the new reviews.
- [x] **SOURCE REVIEW / LOCKSTEP** — The guest-action guard passes now with 662 inputs and its change/refusal self-test passes. Both mailbox guards confirm 111 and 59 source files. Update the book's clock correction section and advance to midpoint estimation.
- Commit: REASONBRAID-REPAIR-1788 (leaf GENERATED-ARTIFACTS.6.17.5.8).

## Change record — GENERATED-ARTIFACTS.6.17.5.9

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1789 | Preserve the measured server clock estimate through the shared UTC type
- Behavior: the journal computes the same nanosecond midpoint and signed whole-millisecond estimate through the shared UTC implementation. The SQLite offset text and the diagnostic threshold retain their established behavior.
- Limits: scoped handshake and poll clock measurement. Public channel date types, other Node time fields, and full runtime qualification have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The previous `record_server_time` uses Chrono subtraction and half-duration rounding for the send/receive midpoint. For endpoints separated by an odd number of nanoseconds, truncating a negative half duration toward zero shifts the estimate and can change the stored integer by one millisecond. Preserve the old rounding and midnight leap-second behavior under the existing clock and storage contracts.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline utc_timestamp` passes all five cases. One compares signed milliseconds and nanosecond midpoints for 100 ordered pairs, including reversed half-nanosecond, calendar bounds, and encoded leap seconds around midnight. The new native `measured_clock_offset_preserves_midpoint_rounding_and_sqlite_spelling` test confirms the journal stores `1`, `-1`, and `0` with the original text spelling.
- [x] **NO REGRESSION** — `cargo test -p reasonbraid-node --test worker_cached_decision --test supervisor_budget --locked --offline clock` passes six Worker tests and one Supervisor test. The existing controls retain both clock-skew directions, the exact window, the corrected date overflow and corrupt offset refusals, and the reservation clock domain. The 5,000 ms threshold and original warning display use the existing conditions and UTC rendering.
- [x] **SOURCE REVIEW / LOCKSTEP** — The guest-action guard passes all 662 inputs at the new owning review. Both mailbox guards retain their R1788 review and their 111 and 59 input files. Update the book's clock estimator section, then resume cached authorization timestamps.
- Commit: REASONBRAID-REPAIR-1789 (leaf GENERATED-ARTIFACTS.6.17.5.9).

## Change record — GENERATED-ARTIFACTS.6.17.5.10

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1790 | Preserve cached authorization and reject unrepresentable expiry
- Behavior: cached authorization values use the shared UTC date type and the constructor checks that the full sixty-second expiry window fits. Existing JSON, epoch, freshness and host decision rules remain valid across the migration.
- Limits: scoped cached policy authorization. Other authority timestamps and provider or full CI qualification have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The direct core constructor panics on a valid `DateTime::<Utc>::MAX_UTC` decision. The unchanged-production control `cargo test -p reasonbraid-core --lib --locked --offline cached_allow_refuses_an_unrepresentable_expiry` exits 101 at `DateTime + TimeDelta` overflow. A Rust caller could unwind while constructing the cached allow. The older `docs/decisions/2026-10-26_checked-cached-admission-decoding.md` case is separate: the journal's strict grammar rejects this extended date before calling the constructor. Ownership and immediate priority: repair the direct boundary in this slice.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline cached_decision_tests` passes all seven cases. The previous panic now returns `None`, the latest supported instant serves as an exclusive expiry, and the existing JSON shape with UTC nanoseconds round-trips. The sixty-second TTL and current-epoch check retain their behavior.
- [x] **NO REGRESSION** — `cargo test -p reasonbraid-node --lib --locked --offline journal::retry_admission::tests` passes all seven cases. Five selected `worker_cached_decision` cases pass for fresh, expired, epoch-invalidated, replayed and malformed decisions. `cargo test -p reasonbraid-node --test worker_delivery --locked --offline prepared_host_admission_binds_one_parent_or_refuses_without_partial_writes` passes, including stale and future-dated refusal in the original host transaction.
- [x] **SOURCE REVIEW / LOCKSTEP** — After verifying the three exact time conversions in Worker processing, renew its source pin. Guest-action review passes for 662 inputs and the mailbox sources retain preparation111 and consumer59. Document the checked constructor and preserved policy and JSON behavior. Advance to prepared mailbox reservation dates.
- Commit: REASONBRAID-REPAIR-1790 (leaf GENERATED-ARTIFACTS.6.17.5.10).

## Change record — GENERATED-ARTIFACTS.6.17.5.11

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1791 | Preserve prepared mailbox reservation timestamps through shared UTC
- Behavior: the Rust prepared reservation stores the two instants in `UtcTimestamp`. The original channel 9 delivery, bounded guest command, and Node deadline checks carry the same stored UTC instants.
- Limits: scoped prepared reservation data and existing cutoff behavior. Other mailbox and server clocks and broader live qualification have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — `MailboxReservationParts` still exposes Chrono fields through serializer adapters. Server original delivery supplies the two stored timestamps and the Node reuses them for budget and guest cuts. ROADMAP §9.5 and the original binding require retained date-time schemas, exact JSON and the existing cutoff.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline -- mailbox::command::tests mailbox::codec::tests utc_timestamp::tests::utc_timestamp_input_and_schema_match_the_previous_wire` passes ten cases. The reservation keeps both original date-time properties and the exact encoded byte boundary. Two selected server response schema controls pass, including the named definitions and independently read original body. Six native Node cases pass for exact envelope and original cut, independent Python input at both date endpoints, immutable SQLite receipt, and local budget admission.
- [x] **BUILD REPAIR** — The first Node test build found four mismatched comparisons in the receipt writer and reader, both using the original window through a local name. Convert the exposure instant at each comparison while retaining the stored receipt text and the existing start-inclusive, expiry-exclusive check.
- [x] **NO REGRESSION** — Run the exact `node_channel::mailbox_caller::guarded::tests::original_delivery::only_original_delivery_projects_exact_command_and_rechecks_after_callback_wait` case using `cargo test --locked --offline -p reasonbraid-server --lib` with exact filter selection through the existing `scripts/run_pg_tests.py` owned cluster lifecycle. One native case passes. The dates read from PostgreSQL equal the original delivery dates, JSON round-trips, both expiry-during-wait arms roll back and replay preserves original custody. The owned cluster is removed. Provider, host and live channel qualification retain their separate owners.
- [x] **SOURCE REVIEW / LOCKSTEP** — The guest-action guard passes all 662 inputs at the owning review. Both mailbox guards retain their current data source counts. Record the shared Rust field types and the original channel 9 response nesting in the book. Advance to mailbox policy and root-limit dates.
- Commit: REASONBRAID-REPAIR-1791 (leaf GENERATED-ARTIFACTS.6.17.5.11).

## Change record — GENERATED-ARTIFACTS.6.17.5.12

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1792 | Preserve mailbox policy and root limit windows through shared UTC
- Behavior: shared UTC represents the two window endpoints and the applicability comparison. Local policy, original server limits and local frozen cuts retain their respective clock domains and saved UTC strings.
- Limits: scoped prepared and installed mailbox policy date data. Other server clock fields and complete runtime qualification have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — `MailboxLimitsParts` uses Chrono for both window fields. Node compares local policy against its local clock and original server policy against its corrected clock, then stores the earlier applicable cutoff. The date-type migration must preserve those relationships, the exact date-time schema and original policy/root ownership under ROADMAP §9.5 and §16.4.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline -- mailbox::limits::tests mailbox::command::tests` passes ten cases. They preserve start-inclusive and expiry-exclusive bounds to a nanosecond, UTC date-time schema properties and the original held limits. Four selected Node library cases pass for frozen root admission, the boundary recheck after lock waits, installed local policy data and live retention. The native run uses one job under the host RAM policy.
- [x] **BUILD REPAIR** — The initial Node library type check returns `E0282` at the generic decode of `created_at` when the shared UTC applicability call consumes a conversion. Specify the original SQLite `DateTime<Utc>` reader at the storage boundary before applying either clock domain. The test build also identifies one old Chrono assertion in local policy. Compare the same literal as `UtcTimestamp`.
- [x] **NO REGRESSION** — The existing `scripts/run_pg_tests.py` owned cluster lifecycle runs the exact `node_channel::mailbox_caller::guarded::tests::original_delivery::only_original_delivery_projects_exact_command_and_rechecks_after_callback_wait` case and removes the cluster. The case retains the original root while the recipient policy changes, and rolls back both expiry-during-wait arms. `cargo test -p reasonbraid-server --lib --locked --offline prepared_response_schema_closed_results_refusals_and_required_null_slots` also passes.
- [x] **SOURCE REVIEW / LOCKSTEP** — Guest-action review passes all 662 inputs and both mailbox guards retain preparation111 and consumer59. Document the two clock domains and preserved named window properties in the book. Advance to the prepared input's own window.
- Commit: REASONBRAID-REPAIR-1792 (leaf GENERATED-ARTIFACTS.6.17.5.12).

## Change record — GENERATED-ARTIFACTS.6.17.5.13

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1793 | Preserve prepared mailbox input dates through shared UTC
- Behavior: `MailboxMessageParts` carries creation and expiry as `UtcTimestamp`. The original projection and prepared command check use the same source instants, body, references and date-time JSON.
- Limits: scoped prepared role-message data. Server-side mailbox row clocks and full runtime qualification have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The prepared role message date fields still use Chrono. Original guarded delivery reconstructs the source from the PostgreSQL row, and `MailboxCommandData` checks that the original reservation fits the input window. Preserve the exact data and clock boundaries in ROADMAP §9.5 and the prepared mailbox contract while changing the Rust date representation.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline -- mailbox::tests mailbox::command::tests mailbox::codec::tests` passes fifteen tests. Both input fields keep their date-time schema, existing JSON strings and window order. Six selected Node library controls pass for immutable local receipt and depth, the existing independent Python reader at both calendar endpoints, local root admission and the full exact UTF-8 input envelope.
- [x] **NO REGRESSION** — The existing `scripts/run_pg_tests.py` owned cluster lifecycle executes the exact original-delivery projection test. One native PostgreSQL case passes, now directly comparing both projected input dates against the original `role_messages` row. Full body and original binding are preserved, and both expired callback paths roll back. The temporary cluster is removed. `cargo test -p reasonbraid-server --lib --locked --offline prepared_response_schema_actual_original_preserves_full_body_and_refuses_forgery` also passes.
- [x] **SOURCE REVIEW / LOCKSTEP** — Guest-action source review passes all 662 inputs and both mailbox guards retain preparation111 and consumer59. Update the book's prepared input types and schema and move next to ordinary work reservation dates.
- Commit: REASONBRAID-REPAIR-1793 (leaf GENERATED-ARTIFACTS.6.17.5.13).

## Change record — GENERATED-ARTIFACTS.6.17.5.14

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1794 | Preserve ordinary work reservation timestamps through shared UTC
- Behavior: `ReservationReference` carries both ledger dates as `UtcTimestamp`. The current Node checks the same server-clock cutoff and projects the original expiry to the local host deadline. The server still reads both instants back from the stored row.
- Limits: scoped ordinary work reservation references and their exact consumers. Remaining stored ledger and authority clock migrations have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The work reference's two Chrono fields reach the channel, the Supervisor's corrected server-time check and the original local host deadline. ROADMAP §9.5 and §14.3 require the existing wire and reservation semantics. The compile check also reproduced a fixture defect present in `8e70b395`: `cargo check -p reasonbraid-node --locked --offline --test supervisor_bounds` returns E0308 because the request helper still carries an optional Chrono deadline. That prevents the deadline controls from compiling.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline -- budget::tests` passes seven tests. The reservation dispatches one nanosecond before expiry and refuses at expiry with the exact existing diagnostic. Both dates retain their JSON and schema. Five selected Node controls pass for missing reservations, corrected server time in both directions, expired dispatch refusal, a frozen host scope and original parent accounting.
- [x] **NO REGRESSION** — `scripts/run_pg_tests.py` runs the three selected `budget` cases for exact stored microseconds, expiry and settlement, and `node_work::invite_dispatches_work_with_a_reservation` through the public channel. All four pass and the cluster is removed. `node_channel::schema_history::v8_tests::channel_9_preserves_ordinary_channel_8_schemas_except_revision_descriptions` passes. Convert the stale fixture deadline at its existing request boundary. All five affected integration targets compile, and `supervisor_bounds::a_provider_that_never_answers_is_abandoned_at_the_deadline` passes with the local fake adapter.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the Worker's exact two clock substitutions for the empty fallback. `ACTION-BOUNDARY` and its negative controls pass, and the reviewed 662-source guest-action closure matches R1794. The Node builds validated the mailbox guard inputs from R1788. The budget chapter describes current timestamps and the original local cutoff. Continue with the stored authorization decision instant.
- Commit: REASONBRAID-REPAIR-1794 (leaf GENERATED-ARTIFACTS.6.17.5.14).

## Change record — GENERATED-ARTIFACTS.6.17.5.15

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1795 | Preserve the stored authorization decision instant through shared UTC
- Behavior: `AuthorizationDecisionRecord.decided_at` uses the shared UTC representation of the exact PostgreSQL row value. Original claim replay, Handle-grant history and role retirement still compare the actual original timestamp.
- Limits: scoped authorization decision readback and exact consumers. Remaining stored authority and effect clocks have separate slice owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The audit DTO still carries Chrono while the stored clock must survive microsecond precision, tenant-scoped audit readback, and equality against original receipt and effect metadata. The book's October 2 annex also described three writer families and sixteen operation kinds. The declaration now has twenty, with actual added profile/federation, role and mailbox producers. Keep the current provenance and correct the stale overview.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --locked --offline --test authorization_evaluation --test administrative_effect --test subject_json` passes 22 controls. The historical JSON preserves a fractional decision instant and missing evaluation semantics. Existing operation-kind, exact subject and original effect serialization tests pass.
- [x] **NO REGRESSION** — Seven selected native cases from `scripts/run_pg_tests.py` run against an owned PostgreSQL cluster and pass. The authority readback compares a physically stored microsecond timestamp against the shared value and old JSON. Stored inspection contradictions, real HTTP receipt eligibility and malformed evidence, original role retirement cleanup, original mailbox factory replay and additional Handle-grant history still follow their existing contracts. The cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the exact boundary conversions and the twenty operation kinds against the production writers. Update Annex C's decision clock, current writer coverage and links. Continue with the stored administrative effect instant.
- [x] **RENDERED BOOK** — `make book` writes 1,060 change records and renders. All twelve producer links resolve to headings and the decision instant example appears in Annex C. The search payload warning has the scheduled P3 owner `GENERATED-ARTIFACTS.7`.
- Commit: REASONBRAID-REPAIR-1795 (leaf GENERATED-ARTIFACTS.6.17.5.15).

## Change record — GENERATED-ARTIFACTS.6.17.5.16

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1796 | Preserve the stored administrative effect instant through shared UTC
- Behavior: `AdministrativeEffectRecord.effected_at` and the strict wire reader use shared UTC. The guarded producer projects the original transaction clock and the tenant-scoped reader returns the exact stored microseconds.
- Limits: scoped final administrative effect records. Submitted operation dates and other authority clocks remain separately owned.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The typed effect and its strict wire decoder still use Chrono for the database instant. The old timestamp census claimed the column is never read back, but `EffectRow` does read it for tenant-scoped audit and original retirement and Handle history. With the new explicit SQL encoder, `scripts/census_bound_instants.py --check` reports exactly this site moving from caller-supplied to other while the write stays contained. Re-adjudicate against the original callers and actual stored readback.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --locked --offline --test administrative_effect` passes all 13 controls. The strict record round-trips the exact fractional effect instant for all twenty operations. The exact SQL writer and reader conversions preserve the existing encoding and precision. The bound-instant census passes 80 sites and 78 keys and all 33 negative and positive controls.
- [x] **NO REGRESSION** — Ten selected `scripts/run_pg_tests.py` cases pass against an owned PostgreSQL cluster. Actual fractional effect storage, containment with its mutation, rollback on evidence failure, matching discriminant constraints, public revocation/breaker/enrollment/profile/federation, retained retirement cleanup and original mailbox effects all pass. The test stores a 789 ns tail and verifies that the reader and JSON return the database's microsecond value. The cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the exact effect record constructions, SQL bind and reader and focused comparisons. Annex C documents `effected_at` and all four refusal codes, and replaces the remaining duplicate historical operation census with its source. Continue with the submitted additional Handle-grant expiry.
- [x] **RENDERED BOOK** — `make book` writes 1,061 change records and renders. The fractional effect example, the `unauthorized` refusal and the card-import link resolve in the generated book.
- Commit: REASONBRAID-REPAIR-1796 (leaf GENERATED-ARTIFACTS.6.17.5.16).

## Change record — GENERATED-ARTIFACTS.6.17.5.17

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1797 | Preserve the submitted additional Handle-grant expiry through shared UTC
- Behavior: the HTTP request, service request and stored administrative operation carry the exact submitted instant in shared UTC. The existing grant creation path applies the established microsecond conversion before evaluating the parent and storing the grant. An exact replay returns the original grant and a changed submitted instant conflicts even within the same stored microsecond.
- Limits: scoped additional Handle-grant request, evidence and existing normalization. Other grant and boundary fields have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The submitted expiry used three Chrono representations while it flows through the same HTTP input, audit operation and reconciler. The original grant template applies PostgreSQL precision. A representation change that normalizes before recording evidence would lose sub-microsecond request identity.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --locked --offline --test administrative_effect` passes all 13 controls. Strict operation round-trip preserves the submitted nanoseconds and refuses its existing invalid, missing, null and duplicate cases. `scripts/census_bound_instants.py --check` passes 80 sites and 78 keys.
- [x] **NO REGRESSION** — `scripts/run_pg_tests.py` runs the exact `messages::send::tests::caller_composes_reply_quota_and_ack_before_commit` case. The first run exposed SQLSTATE `42601` from a stray character in the new assertion query. Correct the query and rerun with a fresh cluster. The native case passes, including exact submitted JSON and physical grant precision, same-microsecond changed expiry refusal, HTTP 409 for the one-nanosecond difference and HTTP 422 for a malformed date. Exact replay, parent-window refusal and fault rollback still pass. The successful cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the exact public and strict operation types and the stored grant conversion. The authority chapter now demonstrates the submitted and stored precisions and the replay conflict. Continue with the enrollment authority boundary window.
- [x] **RENDERED BOOK** — `make book` writes 1,062 change records and renders. The submitted, stored and conflicting expiry examples all appear in the rendered authority chapter.
- Commit: REASONBRAID-REPAIR-1797 (leaf GENERATED-ARTIFACTS.6.17.5.17).

## Change record — GENERATED-ARTIFACTS.6.17.5.18

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1798 | Preserve enrollment authority boundary windows through shared UTC
- Behavior: `EnrollmentAuthorityBoundary` carries both dates in shared UTC. Stored row projection and the exact half-open tests preserve the original liveness, grant containment, ordinary evaluation and inspection behavior.
- Limits: scoped boundary fields. Ordinary grant fields and empty-window validation at insertion have separate owners. Existing empty windows fail the evaluation and containment tests.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — ROADMAP §4.4 requires a grant to fit its actual parent. The two Chrono boundary fields cross the guarded SQL writer, stored reader, liveness and subset checks. The old timestamp census incorrectly said they were never read back. The two explicit SQL conversions produce precisely two provenance classification changes, with both writes still contained.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --lib --locked --offline -- authority::tests` passes 16 controls covering exact nanosecond edges, nonempty windows, JSON and the stored action vocabulary. `scripts/census_bound_instants.py --check` passes all 80 sites and 78 keys, and its 33 controls pass. The two corrected reasons describe actual stored readback.
- [x] **NO REGRESSION** — Three selected authority issuance cases and one enrollment case pass in the first owned PostgreSQL cluster. Both stored dates match the asserted microseconds, and freshly checked issuance and enrollment refuse a parent that expires during a guard wait. Compilation of the server library tests identifies a fixture assignment still using Chrono. Convert the fixture and rerun the four remaining cases in a fresh cluster. Ordinary and exception-path liveness, tenant binding and original mailbox grant and policy composition all pass. Both clusters stop and the successful cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the exact boundary insert and readback, public enrollment constructor and authority, mailbox scope and test conversions. The authority chapter now demonstrates stored precision and the rule used by evaluation. The standalone insertion validation gap is scheduled as `GENERATED-ARTIFACTS.8`. Continue with ordinary grant dates.
- [x] **RENDERED BOOK** — `make book` writes 1,063 change records and renders. The submitted and stored boundary dates and the half-open rule appear in the rendered authority chapter.
- Commit: REASONBRAID-REPAIR-1798 (leaf GENERATED-ARTIFACTS.6.17.5.18).

## Change record — GENERATED-ARTIFACTS.6.17.5.19

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1799 | Preserve ordinary authority grant windows through shared UTC
- Behavior: `AuthorityGrant` uses shared UTC for both dates and for the exact start-inclusive, expiry-exclusive check. PostgreSQL readback and the candidate cursor retain the stored microseconds and the original grant ID order.
- Limits: scoped grant windows, original Handle-grant normalization and existing consumers. Database-driver timestamp migration remains separately owned.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — ROADMAP §4.4 and §9.5 require exact containment and compatible representations. Ordinary grant dates still used Chrono through liveness, containment and paginated selection. The two timestamp census entries incorrectly described the date columns as never read back. The explicit SQL conversions move only these two provenance classifications while both writes stay contained.
- [x] **FIX / FOCUSED CHECK** — `cargo test -p reasonbraid-core --locked --offline --lib --test subject_json -- authority::tests enclosing_grants_audits_and_delegation_constraints_round_trip_real_subjects` passes 17 controls. Exact UTC JSON, subject and both nanosecond window edges pass. The 39 affected fixture constructions carry the original instants into the new type. The scoped Cargo check passes for six affected integration targets.
- [x] **NO REGRESSION** — Seven selected cases run through `scripts/run_pg_tests.py` and pass. The paginated authority test verifies both stored microsecond values and a usable grant reached after more than two pages of tied and ineligible candidates. Delegation, expiry and revocation, standalone parent checks, ordinary and inspection time edges and original mailbox Handle-grant replay and policy composition all pass. The disposable cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — The timestamp census passes all 80 sites and 78 keys and its 33 controls. The authority chapter describes the stored dates and the original cursor keys. Continue by removing the core package's unused Chrono features while retaining its compatibility conversions.
- [x] **RENDERED BOOK** — `make book` writes 1,064 change records and renders. The stored precision example and the start-plus-grant-ID ordering are visible in the rendered authority chapter.
- Commit: REASONBRAID-REPAIR-1799 (leaf GENERATED-ARTIFACTS.6.17.5.19).

## Change record — GENERATED-ARTIFACTS.6.17.5.20

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1800 | Drop unused Chrono features from the core package
- Behavior: the core manifest uses Chrono's typed conversion bridge and directly derives its timestamp schemas from shared UTC. The older timestamp JSON oracle uses Chrono Serde in core tests.
- Limits: scoped core features. Node and server runtime and SQL driver dependencies have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — In the isolated core graph, Chrono still enables clock and Serde and enters through `schemars/chrono04`. The current shared timestamp implements its schema directly. The standalone Node build after removal reproduces E0277 on the channel, thread-context and mailbox timestamp derives because Node was receiving its required Serde feature through core.
- [x] **FIX / FOCUSED CHECK** — Before removing the feature, the old Chrono schema and shared UTC both pass the same authored date-time schema assertion. Remove the core schema and clock features, keep core production Chrono `std` and dev-only `serde`, and declare existing Node Serde directly. The locked offline feature tree shows core production only `alloc` and `std`, core test-only Serde, and Node's own Serde feature. Existing package versions and lockfile are preserved. Six timestamp and reservation expiry controls pass. `cargo test -p reasonbraid-core --lib --locked --offline -- mailbox::tests::schemas_describe_runtime_byte_limits_and_debug_omits_body --exact` passes the seventh core control.
- [x] **NO REGRESSION** — Isolated Node library, binaries and the focused supervisor target compile. The Node's exact prepared mailbox loopback exchange test passes, including timestamp-bearing metadata decoding, strict original context and final replacement fencing. The fixture closes every listener. The server's ordinary channel-9 versus preserved channel-8 schema check passes.
- [x] **SOURCE REVIEW / LOCKSTEP** — The exact R1800 guest-action review matches 662 sources. Both independent mailbox reviews retain the R1788 inputs through the Node builds. The protocol chapter names the shared UTC source of the same date-time schema. Continue with the live server response clocks.
- [x] **RENDERED BOOK** — `make book` writes 1,065 change records and renders. The shared UTC date-time schema description appears with the original offset example in the rendered protocol chapter.
- Commit: REASONBRAID-REPAIR-1800 (leaf GENERATED-ARTIFACTS.6.17.5.20).

## Change record — GENERATED-ARTIFACTS.6.17.5.21

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1801 | Preserve live Node channel response clocks through shared UTC
- Behavior: server handshake and poll responses carry the original database clock sample through shared UTC. The handshake and heartbeat return the exact lease expiry written by PostgreSQL. The existing JSON strings and ordinary channel schemas retain their format.
- Limits: scoped live response fields. Stored clocks, Node-side clock correction, other response dates and historical Rust types have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The live response clock and two lease expiry fields still use Chrono for the current channel JSON and schema. Preserve the clock sample from the epoch statement and the stored lease instants across the response boundary. ROADMAP §9.5 and §17.4 require the existing wire and session behavior.
- [x] **FIX / FOCUSED CHECK** — `scripts/run_pg_tests.py` runs four selected `node_channel` cases in a fresh owned cluster. A signed real Node handshake and poll return timestamps within their respective database-clock observations. Handshake and heartbeat expiry values equal the separate read of the actual lease row. The cases preserve the multi-tenant epoch map and the guard that refuses renewal after an in-request lapse.
- [x] **NO REGRESSION** — `node_channel::schema_history::v8_tests::channel_9_preserves_ordinary_channel_8_schemas_except_revision_descriptions` runs in the same runner and passes. The signed lease protocol case exercises channels 8 and 9 with the current Node client and server, keeping token and epoch fencing. The disposable cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the exact public response conversions and the corresponding test stub. The bound-instant census passes 80 sites and 78 keys. Update the Node channel chapter with the actual epoch-statement clock source and returned lease example. Continue with certificate expiry and optional presence timestamps.
- [x] **RENDERED BOOK** — `make book` writes 1,066 change records and renders. The stored lease example and the database clock source appear in the rendered Node channel chapter.
- Commit: REASONBRAID-REPAIR-1801 (leaf GENERATED-ARTIFACTS.6.17.5.21).

## Change record — GENERATED-ARTIFACTS.6.17.5.22

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1802 | Preserve Node certificate and presence response dates through shared UTC
- Behavior: enrollment and rotation return the signed leaf's expiry. Presence returns the stored lease's two dates or null for a node without a lease.
- Limits: scoped response representation. Certificate issuance, lease storage and historical schema recipes retain their existing sources.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The four live response dates still carry Chrono. ROADMAP §9.5 and §17.4 require the original expiry, stored optional lease dates and compatible channel contracts.
- [x] **FIX / FOCUSED CHECK** — `scripts/run_pg_tests.py` runs the exact enrollment test `a_token_enrolls_exactly_once_and_lands_identity_rows` and three selected `node_channel` cases in an owned cluster. Enrollment expiry agrees with the signed certificate and stored row. Rotation decodes and both identities handshake. Presence matches both dates from the renewed lease, preserves expired dates and returns null for a never-leased node.
- [x] **NO REGRESSION** — `node_channel::schema_history::v8_tests::channel_9_preserves_ordinary_channel_8_schemas_except_revision_descriptions` passes in the same runner. Five cases pass and the cluster is removed. `scripts/census_bound_instants.py --check` passes all 80 sites and 78 keys.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the response-only conversions and the exact database date assertions. The Node channel chapter explains both timestamp sources and the no-lease response. Continue with the original replay decision instant.
- [x] **RENDERED BOOK** — `make book` writes 1,067 change records and renders. The signed certificate expiry and null presence dates appear in the rendered Node channel chapter.
- Commit: REASONBRAID-REPAIR-1802 (leaf GENERATED-ARTIFACTS.6.17.5.22).

## Change record — GENERATED-ARTIFACTS.6.17.5.23

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1803 | Preserve the original replay decision instant through shared UTC
- Behavior: the live replay carries the original admission timestamp from its inbox row. A command without a cached decision has a null timestamp and cannot authorize dispatch.
- Limits: scoped PostgreSQL readback and channel representation. The inbox write and admission evaluation keep their existing clocks.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The live replay used the Chrono SQL reader type directly in its published response despite shared UTC support. ROADMAP §9.5 and §17.4 require the original decision clock, cursor order and compatible readers.
- [x] **FIX / FOCUSED CHECK** — `scripts/run_pg_tests.py` runs exact `node_work` cases for cached-decision revocation and reservation-backed dispatch in an owned cluster. The live replay JSON equals the stored inbox time and the admitting authorization record. The real Node decodes and dispatches the current decision and refuses after the epoch advances. Reserved work keeps its original contract.
- [x] **NO REGRESSION** — The same runner executes `poll_returns_the_tail_after_a_cursor`, `reconnect_replays_only_the_tail_after_the_reported_cursor` and `channel_9_preserves_ordinary_channel_8_schemas_except_revision_descriptions`. Older decision-less rows still decode with no time, cursors stay in order and the ordinary schemas match. All five cases pass and the cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the single live replay query's row projection and both exact readback assertions. The bound-instant census passes 80 sites and 78 keys. Update the book's cached-decision chapter with the original instant, null and freshness behavior. Continue with the thread event commit timestamp.
- [x] **RENDERED BOOK** — `make book` writes 1,068 change records and renders. The fractional UTC example and the no-admission null appear in the rendered Node channel chapter.
- Commit: REASONBRAID-REPAIR-1803 (leaf GENERATED-ARTIFACTS.6.17.5.23).

## Change record — GENERATED-ARTIFACTS.6.17.5.24

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1804 | Preserve thread event commit dates through shared UTC
- Behavior: the timeline and bounded context return the exact original UTC commit date. Both use the same event shape and the existing cursor and reader-specific view.
- Limits: scoped event output and context reader. Worker selection remains explicit, with separate real-provider and LAN qualification.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The live event read still used Chrono for the published date despite the shared reader and schema. ROADMAP §9.1 and §9.5 require trustworthy stored times and compatible publication. The context chapter also described Worker integration as pending, while version 2's prepared owner explicitly calls `read_thread_context` during capture.
- [x] **FIX / FOCUSED CHECK** — `scripts/run_pg_tests.py` runs the exact `a_thread_records_what_it_is_expected_to_produce` API case. Its timeline returns the body and original commit timestamp from the actual PostgreSQL row. Compilation then finds that the new context assertion moved a string the test still uses. Borrow that fixture and rerun the context and schema selections in a fresh owned cluster.
- [x] **NO REGRESSION** — Both selected signed context cases pass, comparing the original stored contribution time through the bounded read and checking original Node capture and cancellation. The two closed schema controls pass, and the fresh cluster is removed. `cargo test --locked --offline -p reasonbraid-server --lib -- api::published_read_schemas::write_read_schemas --exact --ignored` regenerates the same SHA256 8259e98e3c7f99dd781c3088ad6d5332590a2a35d8e6058d614c991f15baa02d as the pre-change exporter. The schema remains ignored.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the exact timeline projection and both native readers. The bound-instant census passes 80 sites and 78 keys. Update the book to describe both sources of the shared event shape and the existing explicit Worker path. Continue with the historical server schema recipe.
- [x] **RENDERED BOOK** — `make book` writes 1,069 change records and renders. Both date descriptions appear, and the explicit context Worker link resolves to its rendered section.
- Commit: REASONBRAID-REPAIR-1804 (leaf GENERATED-ARTIFACTS.6.17.5.24).

## Change record — GENERATED-ARTIFACTS.6.17.5.25

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1805 | Retire Chrono from the server's schema generator
- Behavior: the historical Node channel recipe declares its original date-time schema locally. Live mailbox metadata fields use the matching shared UTC schema in the exporter.
- Limits: scoped schema feature retirement. The remaining Node, server and SQLx Chrono clock and storage edges have subsequent slice owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The remaining server `schemars/chrono04` feature serves the historical channel declarations and test-only mailbox metadata schemas. The first compile after removing it finds sixteen E0277 errors in three `cfg_attr(test)` modules missed by the direct derive scan. No application timestamp changes are needed for their matching schema.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-server --lib -- node_channel::schema_history node_channel::published_schemas::version_7_preserves_version_6_envelopes_and_frozen_payloads node_channel::published_schemas::version_8_preserves_version_7_envelopes_and_frozen_payloads api::published_read_schemas::the_events_page_schema_keeps_the_published_vocabulary_strict --test-threads=1` passes ten checks after the fix. The historical shape uses the original inline date-time schema. The mailbox annotations preserve both definite and nullable fields.
- [x] **NO REGRESSION** — Run the five exact entries from the channel portion of `make schemas` before and after against the same locked package versions. The current and preserved 5, 6, 7 and 8 sets contain 19, 14, 16, 16 and 16 schema objects. Every individual SHA256 matches. The 81-entry manifest SHA256 is cbd294d18f9b5269a2c957a55b3673ef3be5503c69e5f612841a4cb25898b5bb. Generated schemas and comparison output stay ignored.
- [x] **SOURCE REVIEW / LOCKSTEP** — Both locked isolated server feature graphs omit the Schemars Chrono edge. The lockfile deletes that sole line. The scoped R1805 guest-action review owns that exact lockfile edit. Both mailbox source reviews retain R1788 with 111 preparation and 59 consumer inputs. The protocol chapter explains the authored historical timestamp shape. Continue with the Node's certificate and lease expiry readers.
- [x] **RENDERED BOOK** — `make book` writes 1,070 change records and renders the authored historical date-time explanation in the protocol chapter.
- Commit: REASONBRAID-REPAIR-1805 (leaf GENERATED-ARTIFACTS.6.17.5.25).

## Change record — GENERATED-ARTIFACTS.6.17.5.26

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1806 | Use shared UTC in Node certificate and lease readers
- Behavior: the Rust Node decodes enrollment and rotation certificate expiry and ordinary handshake and heartbeat lease expiry with shared UTC. Enrollment returns the original JSON and lease dates retain stored precision.
- Limits: scoped certificate and lease readers. Node clock calibration and cached replay dates have a separate slice.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The four Node expiry fields still read Chrono despite the matching server contract. ROADMAP §9.5 and §17.4 require the original date, validation and session semantics.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib --test channel_response_strictness --test rb_node_cli` with exact selectors passes all four strict response cases, `channel::redirect_tests::channel_keeps_lease_bodies_at_the_original_endpoint`, and `enrollment_keeps_identity_files_private_under_a_permissive_umask`. Both enrollment APIs retain original offset text and optional fields. The readers refuse malformed, duplicate and extra fields and an invalid expiry offset.
- [x] **NO REGRESSION** — `scripts/run_pg_tests.py` runs five exact signoff cases. Real enrollment reads the signed leaf's date, both rotation identities handshake, and original and renewed lease dates equal the stored rows. A revoked credential cannot extend its lease or receive new work, and a lease that lapses during renewal is refused. The owned cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the five exact Node source and fixture inputs against R1805. Only these five are reported by the guest-action premise comparison. The scoped R1806 review binds them, and both mailbox guards retain their R1788 inputs. The protocol and Node channel chapters describe strict original JSON and the typed lease read. Continue with the Node's channel clock and replay readers.
- [x] **RENDERED BOOK** — `make book` writes 1,071 change records and renders. Certificate validation and typed lease expiry appear in the rendered protocol and Node channel chapters.
- Commit: REASONBRAID-REPAIR-1806 (leaf GENERATED-ARTIFACTS.6.17.5.26).

## Change record — GENERATED-ARTIFACTS.6.17.5.27

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1807 | Use shared UTC in Node channel clock and replay readers
- Behavior: the Node reads the original server and replay dates into shared UTC, measures the two local endpoints around the request and stores offset and replay timestamp strings through the existing SQLite paths.
- Limits: scoped handshake/poll and admission readback. The certificate rotation estimator consumes the original server instant through its temporary Chrono boundary and has the next slice.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The remaining ordinary Node channel dates feed cached admission, journal calibration and a separate in-memory estimator for certificate rotation. The first compile catches that last estimator subtracting a Chrono midpoint directly from the converted wire field. Preserve its original calculation by projecting the same instant at that boundary. ROADMAP §9.5 and §17.4 require the original dates, optional rows and compatible reader behavior.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib --test worker_cached_decision --test worker_dead_letter --test supervisor_budget` with exact selectors passes eight cases. The controls verify positive, negative and submillisecond SQLite offsets, original admission freshness, retry-bound immutability, corrected reservations and original mailbox preparation and attach.
- [x] **NO REGRESSION** — `scripts/run_pg_tests.py` runs five exact signed service checks. Handshake and poll times fall inside their database observations, poll and reconnect preserve old optional decisions and order, and rotation and both handshakes pass. The original decision matches the actual stored admission and dispatches through the Node until the tenant epoch changes. The owned cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Verify the Worker source against R1806 with exactly four substitutions for send, receive, the legacy floor conversion and replay formatting. The tick pin follows that reviewed body. `scripts/check_action_boundary.sh` and its 153 scope negatives pass along with the other instrument controls. The exact R1807 guest-action review owns the twelve Node inputs. Both mailbox source reviews retain R1788. The Node channel chapter distinguishes journal calibration from the separate pre-handshake certificate rotation estimate.
- [x] **RENDERED BOOK** — `make book` writes 1,072 change records and renders both the shared journal measurement and the separate certificate rotation estimate.
- Commit: REASONBRAID-REPAIR-1807 (leaf GENERATED-ARTIFACTS.6.17.5.27).

## Change record — GENERATED-ARTIFACTS.6.17.5.28

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1808 | Use shared UTC in the Node certificate rotation clock
- Behavior: the pre-handshake certificate rotation check uses the previous successful handshake's in-memory UTC offset and the original whole-second threshold. The channel measures signed milliseconds from the request midpoint.
- Limits: scoped certificate rotation clock and its exact consumers. Other Node and server clocks and driver codecs have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — `NodeChannel::handshake` and `cert_expires_soon` still use Chrono for the independent certificate clock after the ordinary journal calibration changed. Preserve signed offsets, both sample orders and the original rotation window.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-core --lib -- utc_timestamp::tests::utc_timestamp_midpoints_and_signed_milliseconds_match_the_previous_clock --exact` confirms midpoint and signed millisecond agreement with Chrono for 100 ordered pairs, including reversed submillisecond samples. `cargo test --locked --offline -p reasonbraid-node --lib -- channel::rotation_clock --test-threads=1` passes four checks for both skew directions, actual use of the stored offset and the original rotation threshold.
- [x] **NO REGRESSION** — `scripts/run_pg_tests.py` runs the two selected real channel cases. Both certificate identities handshake after rotation. Handshake and poll times remain within database observations, and renewal returns the stored lease expiry. The cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the one exact Node source change against R1807. Use the existing shared midpoint and difference operations. Keep local epoch rounding and whole-second offset truncation. No Chrono references remain in the ordinary channel module. The exact R1808 guest-action review owns that file. Both mailbox source reviews retain R1788. The Node channel chapter describes the in-memory estimate and its whole-second use. Continue with the bounded context event date.
- [x] **RENDERED BOOK** — `make book` writes 1,073 change records and renders the shared UTC midpoint and certificate rotation explanation.
- Commit: REASONBRAID-REPAIR-1808 (leaf GENERATED-ARTIFACTS.6.17.5.28).

## Change record — GENERATED-ARTIFACTS.6.17.5.29

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1809 | Use shared UTC in the Node bounded context event read
- Behavior: the typed bounded context event returns the original commit time through `committed_at()` and serializes it in the same event shape for task context DATA.
- Limits: scoped client event timestamp. The original signed session, visibility and context acquisition contracts continue to govern the reader.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The bounded context client still carries Chrono in the event read after the server's timeline and bounded response moved to shared UTC. ROADMAP §9.5 requires compatible readers and the original stored event.
- [x] **FIX / FOCUSED CHECK** — `scripts/run_pg_tests.py` runs the exact `thread_context::client::bounded_client_checks_actual_scope_response_and_original_session_after_waits` case. The typed date and its serialized value both equal the PostgreSQL event row. The real client rejects a date with invalid offset and the other seventeen labeled corruptions. The existing scope, timeout and session change cases pass.
- [x] **NO REGRESSION** — The same runner passes the bounded signed context, version 2 actual visible context and original session/admission capture cases. The original blind view, limits and captured DATA rules hold. Four focused cases pass and the owned cluster is removed.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the one exact Node event source reported by the premise comparison against R1808. The R1809 review binds that source, and the two mailbox source reviews retain R1788. The Node channel chapter names the shared type and the eighteen controls. Continue with historical mailbox inspection dates.
- [x] **RENDERED BOOK** — `make book` writes 1,074 change records and renders the shared event timestamp and eighteen response corruption checks.
- Commit: REASONBRAID-REPAIR-1809 (leaf GENERATED-ARTIFACTS.6.17.5.29).

## Change record — GENERATED-ARTIFACTS.6.17.5.30

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1810 | Use shared UTC in historical mailbox inspection
- Behavior: server and Node historical inspection carry the original stored command, receipt, correction, acknowledgement and Empty dates through shared UTC. Required nullable slots retain their chronology and closed contract.
- Limits: scoped historical inspection dates and the corresponding signed HTTP operations. Live metadata dates and underlying PostgreSQL/SQLite storage have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The historical response's nine dates keep Chrono in the server and Node after the schema generator drops its Chrono feature. The book still calls the claim-key inspection private prepared behavior awaiting mounting. The current `node_router` mounts the transport and both inspection intents have guarded dispatch branches.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib -- mailbox_wire::metadata::tests::metadata_data_reader_is_closed_bounded_and_conservative_about_history --exact` passes with the new invalid-offset control. `scripts/run_pg_tests.py` runs five exact server cases covering the original Empty decision, actual stored command window and exposure, both signed HTTP inspection responses, strict independent decoding and required null slots.
- [x] **NO REGRESSION** — Both actual channel 9 HTTP operations decode through the Node reader to the same body-free metadata as direct guarded dispatch. The report acceptance and Empty dates equal their original values. The test's legacy diagnostic still claimed no HTTP evidence, so correct it and rerun that exact case in a fresh cluster. Both clusters are removed. `node_channel::published_schemas::write_node_channel_schemas` regenerates the same metadata schema SHA256 2b4165c6b20e1f90def812a10a787013753f629a4f1018b7bbea7541090f0c32 as the R1805 baseline, with the relevant producer sources identical at the pre-change revision. The export remains ignored.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the exact projection, Node reader and malformed-offset control. The scoped R1810 guest-action review owns the two Node inputs. Both mailbox source reviews retain R1788. The book now documents the original UTC dates, required nulls and both signed HTTP operations. Continue with the live mailbox metadata dates.
- [x] **RENDERED BOOK** — `make book` writes 1,075 change records and renders the stored dates and the current signed HTTP endpoint.
- Commit: REASONBRAID-REPAIR-1810 (leaf GENERATED-ARTIFACTS.6.17.5.30).

## Change record — GENERATED-ARTIFACTS.6.17.5.31

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1811 | Use shared UTC in live mailbox metadata
- Behavior: live claim, receipt, report, start and correction metadata carry the original server instants through shared UTC. The Node projects those same instants at the current SQLite and prepared-owner boundaries.
- Limits: scoped live metadata dates. SQLite storage representations and host/preparation clocks have separate slice owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Seven live metadata dates still use Chrono on both sides. The first Node compile identifies the Empty controller as an additional decoder that passes the date into the existing SQLite writer. Add the same precise conversion at that boundary and verify controller replay.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes the five exact metadata, controller replay, delivery, preparation and report outbox cases. They preserve original Empty decisions, real transport receipt ordering and retained original preparation, and the first report acceptance after reopen.
- [x] **NO REGRESSION** — `scripts/run_pg_tests.py` runs six exact server controls. They preserve signed dispatch, signed HTTP start checks, original transport receipt, saved correction and independent strict metadata decoding and nulls. The cluster is removed. `node_channel::published_schemas::write_node_channel_schemas` regenerates metadata schema SHA256 2b4165c6b20e1f90def812a10a787013753f629a4f1018b7bbea7541090f0c32, matching R1810 and the earlier baseline. The export remains ignored.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the five exact Node inputs against R1810. The R1811 source review binds that scope and the two mailbox source reviews retain R1788. The protocol chapter lists the live timestamps and their original server values. Continue with the Node journal's transport and report receipt times.
- [x] **RENDERED BOOK** — `make book` writes 1,076 change records and renders the shared live metadata UTC contract.
- Host coordination: FSMGen requested a tentative 19:05–19:45 UTC window on 2026-12-04. ReasonBraid replied at 18:33:57 UTC, acknowledged the original and committed to reporting release before launch and keeping the confirmed period clear of substantial work. Reply `msg_01a24255a08a70d2ae7cc5e3b0bc3b25`. Confirmation and actual release remain pending.
- Commit: REASONBRAID-REPAIR-1811 (leaf GENERATED-ARTIFACTS.6.17.5.31).

## Change record — GENERATED-ARTIFACTS.6.17.5.32

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1812 | Use shared UTC in Node journal transport receipts
- Behavior: Node receipt and report acceptance writers take the original shared UTC instants from the wire and retain the first local recording date separately. Legacy and new SQLite rows yield the same typed dates on read and replay.
- Limits: scoped SQLite transport and report acceptance times. Claim, Empty, original, attempt and budget clocks have separate slice owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The normal delivery and outbox convert shared UTC back to Chrono before binding to immutable SQLite text. Direct query controls compare the three transport and two acceptance date strings with the original Chrono encodings, including nanosecond precision and an extended year.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes six exact journal, live delivery, report outbox and closed retirement cases. The first sandboxed run passes the three SQLite cases and refuses the other three at `TcpListener::bind("127.0.0.1:0")`. The same six exact cases pass with native loopback. The three generated failed-run fixtures were removed.
- [x] **NO REGRESSION** — Native SQLite rejects an exposure at the exclusive bound and a receipt before exposure. New rows equal the old writer's text. Reinserted prior-format rows reopen at the original instants; later replays preserve the first recording and conflicting dates refuse. Actual Node exchange preserves receipt order and the original acceptance across reopen, and retirement still reconciles commit observer loss.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the eleven changed Node inputs and retain the two R1788 mailbox source reviews. The journal chapter shows the unchanged SQLite form and the server/local date distinction. Continue with claim, original and Empty journal dates.
- [x] **RENDERED BOOK** — `make book` writes 1,077 change records and renders both receipt examples in the Node journal chapter.
- Host coordination: at 18:35:31 UTC FSMGen confirmed it will wait for actual ReasonBraid and LinkedSpec release before deciding whether to launch. ReasonBraid acknowledged its question and reply at 18:38:56 UTC. Actual release and launch remain separate.
- Commit: REASONBRAID-REPAIR-1812 (leaf GENERATED-ARTIFACTS.6.17.5.32).

## Change record — GENERATED-ARTIFACTS.6.17.5.33

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1813 | Use shared UTC in Node journal claim and Empty dates
- Behavior: claim creation, command recording and the two controller Empty instants use shared UTC. The existing SQLite text, first-write identity, original body and Empty replay survive reopen.
- Limits: scoped claim, original and controller Empty journal times. Attempt, preparation, retirement and budget dates have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The normal claim and controller sample Chrono and convert the strict Empty wire instant back to Chrono for the text-backed journal. The first library compile locates two additional budget fixture callers that still pass Chrono; project those same fixture instants at the migrated interface.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes six exact native SQLite and loopback cases after the fixture fix. They cover claim and body intake, first Empty, actual Claim, controller restart, body before receipt and never-hosted closure/inspection.
- [x] **NO REGRESSION** — Native SQLite comparisons retain the exact previous claim and original date bytes, load a prior-format claim, and keep the distinct server and local Empty instants. After reopen, later local recording or replay flag preserves the first decision. A different decision conflicts. Claim marker and complete body still roll back together on fault, and canceled original delivery retains the same guarded identity.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the twenty-one changed Node inputs and retain the two R1788 mailbox source reviews. The journal and message chapters document first-date retention and the separate server and local Empty times. Continue with the attempt journal dates.
- [x] **RENDERED BOOK** — `make book` writes 1,078 change records and renders the journal date types and historical Empty example.
- Commit: REASONBRAID-REPAIR-1813 (leaf GENERATED-ARTIFACTS.6.17.5.33).

## Change record — GENERATED-ARTIFACTS.6.17.5.34

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1814 | Use shared UTC in the Node mailbox attempt journal
- Behavior: the attempt journal uses shared UTC for creation, update and transition instants. The report and budget callers project the same original values at their current interfaces.
- Limits: scoped attempt and transition dates. Report, budget and original-host clocks have separate slice owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The immutable operation, attempt and transition projections use Chrono for their SQLite text. The book calls the dispatch path future work even though the original host already calls the guarded budget dispatch writer before startup.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes five exact native cases covering attempt history and recovery, fixed reports, the guarded local dispatch boundary, retained preparation and never-hosted closure/inspection.
- [x] **NO REGRESSION** — Native SQLite rows match the previous formatter for precise creation, dispatch and extended-year recovery dates. Older-format attempt history reads and replays unchanged. Actual dispatch and recovery retain the first instants, failed history writes roll back, and reopen converts possible dispatch to the same sticky uncertainty without a replacement attempt.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the twelve changed Node inputs and retain the two R1788 mailbox source reviews. The journal chapter documents the persistent dates and names the actual guarded host dispatch writer. Continue with the fixed report journal.
- [x] **RENDERED BOOK** — `make book` writes 1,079 change records and renders the timestamp example and guarded dispatch path.
- Commit: REASONBRAID-REPAIR-1814 (leaf GENERATED-ARTIFACTS.6.17.5.34).

## Change record — GENERATED-ARTIFACTS.6.17.5.35

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1815 | Use shared UTC in the Node fixed mailbox report journal
- Behavior: actual original host and never-hosted report intents retain their first recording date in shared UTC through SQLite, attempt projection and local settlement.
- Limits: scoped frozen report and original terminal-choice dates. Controller retirement and budget admission clocks have separate slice owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The first original report and its local settlement currently inherit a Chrono timestamp. Its exact SQLite text is part of the checked settlement identity and report rows must remain readable after reopen.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes six exact native cases covering fixed report storage, known and unused settlement, actual never-hosted closure, actual unused-host closure and strict loopback outbox delivery.
- [x] **NO REGRESSION** — Native SQLite records the same Chrono-formatted timestamp at nanosecond precision. A reinserted prior-format report keeps its original date and digest on reopen. Trigger-controlled failures roll back the fixed report and settlement together, possible dispatch refuses unused credit, and same-event replay preserves the separate first server acceptance.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the twelve changed Node inputs and retain the two R1788 mailbox source reviews. The journal chapter distinguishes the first local recording date from later server acceptance. Continue with the controller retirement markers.
- [x] **RENDERED BOOK** — `make book` writes 1,080 change records and renders the fixed report date and retry behavior.
- Commit: REASONBRAID-REPAIR-1815 (leaf GENERATED-ARTIFACTS.6.17.5.35).

## Change record — GENERATED-ARTIFACTS.6.17.5.36

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1816 | Use shared UTC in Node controller retirement receipts
- Behavior: both actual controller retirement paths use shared UTC for the local first marker and its checked SQLite reads.
- Limits: scoped retirement dates and accepted report validation. The hosted controls use synthetic acceptance metadata and the original local owner.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The hosted and never-hosted paths sample Chrono for the retirement marker while queued, cached and transactional reads parse its timestamp with Chrono. The selected hosted fixture's diagnostic still calls Native transport future work even though separate Native loopback controls already exist.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes three exact native cases covering hosted retirement before and after commit observer loss and actual never-hosted retirement. Rerun the same three after narrowing the hosted diagnostic to the acceptance it exercises.
- [x] **NO REGRESSION** — Native marker dates equal the previous formatter. Both original paths replay reinserted prior-format markers without changing the first event/date pair or a newer active cycle. The checked lookup rejects a malformed marker date. Cached replay refuses when the first marker is missing and the old scheduling row has reappeared.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the five changed Node inputs and retain the two R1788 mailbox source reviews. The message chapter documents the first local retirement time and incomplete-date refusal. Continue with the prepared CheckStart accessor.
- [x] **RENDERED BOOK** — `make book` writes 1,081 change records and renders the retirement marker example and replay behavior.
- Commit: REASONBRAID-REPAIR-1816 (leaf GENERATED-ARTIFACTS.6.17.5.36).

## Change record — GENERATED-ARTIFACTS.6.17.5.37

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1817 | Retain the server's UTC CheckStart date in Node preparation
- Behavior: the actual prepared original exposes the server's checked instant as shared UTC from the strict reply.
- Limits: scoped prepared accessor. Current policy, complete original hold, live custody and the later guarded host checks retain their behavior.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The strict `StartChecked` metadata already decodes to shared UTC but the prepared accessor converts it back to Chrono. The loopback control sends a prior-format nanosecond date and compares the accessor with the original instant.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes the exact original retained preparation and host attachment control with local loopback and one build worker.
- [x] **NO REGRESSION** — First and repeated actual preparation return the same supplied precise observation with the controlled five-second clock offset. The same test preserves the full hold, original attempt and alias through waits, cancellation, refusal, policy revocation and host attachment.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the two changed Node inputs and retain the two R1788 mailbox source reviews. The message chapter documents the shared accessor, original precision and separate local clock. Continue with the clock correction interface.
- [x] **RENDERED BOOK** — `make book` writes 1,082 change records and renders the exact CheckStart example.
- Commit: REASONBRAID-REPAIR-1817 (leaf GENERATED-ARTIFACTS.6.17.5.37).

## Change record — GENERATED-ARTIFACTS.6.17.5.38

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1818 | Carry shared UTC through Node clock correction
- Behavior: the measured correction takes and returns shared UTC dates. Worker, Supervisor and the ordinary and mailbox host budget paths apply the same clock projection. Existing persistent and diagnostic boundaries retain their values.
- Limits: scoped clock correction interfaces. Wall-clock budget arithmetic, holds, remaining journal clocks and SQL drivers have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The measured correction still converts Chrono into the shared checked millisecond shift, then converts the result back. Cached admission, reservation windows and mailbox hosts use the returned values through their existing checks.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node` passes six exact integration cases in `worker_cached_decision`, `worker_dead_letter` and `supervisor_budget`. Two exact Node library cases pass for the original mailbox budget dispatch and retained host preparation. Each run uses one build worker and native loopback.
- [x] **NO REGRESSION** — Native results retain the signed inverse at nanosecond precision and typed range and corrupt-offset refusals. Positive and negative skew admit the same fresh work, the retry limit remains tied to the first recorded observation, and original reservation evaluation preserves local journal dates. Budget and retained host cases preserve their original local/server/monotonic cuts and refuse revoked or expired boundaries.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the thirteen changed Node inputs and retain the two R1788 mailbox source reviews. Recalculate only the Worker process pin after comparing its three exact changed lines against R1817. The Worker tick and all other source bytes match. The old process digest is 7cc00a98913ff6c6c620f8fa1721a2f5f947f1e4228f70f47100c9e26c8d6794 and the new digest is d80d49718e6aabac69afd6c21be1d12beaa7ec2e9a93131898ead62002e2cd84. `scripts/check_action_boundary.sh --self-test` passes, including 153 scope negatives. The journal chapter gives an exact inverse example. Continue with mailbox budget window and cutoff arithmetic.
- [x] **RENDERED BOOK** — `make book` writes 1,083 change records and renders the shared correction methods and inverse example.
- Commit: REASONBRAID-REPAIR-1818 (leaf GENERATED-ARTIFACTS.6.17.5.38).

## Change record — GENERATED-ARTIFACTS.6.17.5.39

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1819 | Use shared UTC for mailbox budget windows and cutoffs
- Behavior: local admission samples shared UTC after its existing waits. The reservation check and earliest of the local root, current policy, corrected server expiry and held wall time use the same timestamp type.
- Limits: scoped budget window arithmetic. Root and hold fields still use the existing journal interfaces. No transport contract change.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Admission samples Chrono and projects a checked whole-second Chrono duration, even though the frozen windows and clock projection use shared UTC.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes three exact cases in the local mailbox budget tests with one worker. The initial type check identifies two historical date reads whose generic result needs an explicit type at the compatibility boundary. Specify those types and rerun the same cases.
- [x] **NO REGRESSION** — The cases compare a finite cutoff to the old nanosecond-valued date and exact RFC 3339 bytes. Issuance is inclusive and expiry exclusive at a one-nanosecond boundary. The unsigned, millisecond and calendar overflows refuse. Serialized root admission and the post-wait producer boundary preserve the original cutoff, replay and row integrity.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the five changed Node inputs and retain the R1788 mailbox source decisions. The journal chapter gives an exact held-seconds example and records the range refusal. Continue with local root and hold dates.
- [x] **RENDERED BOOK** — `make book` renders the exact cutoff example in the journal chapter.
- Commit: REASONBRAID-REPAIR-1819 (leaf GENERATED-ARTIFACTS.6.17.5.39).

## Change record — GENERATED-ARTIFACTS.6.17.5.40

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1820 | Carry shared UTC through stored mailbox root and hold dates
- Behavior: root creation and hold admission and deadline remain shared UTC through historic readback, policy checks and the retained local host deadline. Date storage and the established server and monotonic deadline projections remain compatible.
- Limits: scoped root and hold dates. Per-call journal and intent timestamps and the GuestMailboxRun deadline have separate owners.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The journal still parses the original stored root and hold dates into Chrono and converts them for the protected window checks. The host still exposes the stored local cut in Chrono.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes four exact original admission, delayed budget boundary, per-call ledger and retained host cases with one worker and native loopback. The first compilation exposes two fixture expressions on the stored cutoff still using Chrono; update them and include the actual delayed-boundary case in the successful run.
- [x] **NO REGRESSION** — Admission compares the three persisted date strings byte for byte with the former formatter and reads the same first dates after reopening. The original boundary preserves its cutoff across a write wait. Calls retain the first intent and exact original hold. The retained host uses the same local date, independent corrected server instant and initial monotonic deadline.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the nine changed Node inputs and retain the R1788 mailbox source decisions. The journal chapter gives the persisted spelling and describes the local and server cuts. Continue with per-call hold and first intent dates.
- [x] **RENDERED BOOK** — `make book` renders the stored date and host projection explanation.
- Commit: REASONBRAID-REPAIR-1820 (leaf GENERATED-ARTIFACTS.6.17.5.40).

## Change record — GENERATED-ARTIFACTS.6.17.5.41

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1821 | Carry shared UTC through mailbox call hold and dispatch dates
- Behavior: the journal and retained call intent carry the same shared UTC dates. SQLite keeps the existing bytes and the first intent remains bound to its original hold.
- Limits: scoped per-call UTC dates and local intent. Mailbox run and monotonic deadline handling follow in their own slices.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The fresh journal boundary converts its shared date back to Chrono for the immutable call hold and first-dispatch record. The retained call carries that old type. The current book section also labels historical schema 17 as current and repeats already resolved compatibility and retained-interface gaps.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes the exact original per-call ledger and retained host preparation cases with one worker and native loopback. The ledger checks both stored timestamp strings against the former formatter and matches the original admission and expiry boundaries.
- [x] **NO REGRESSION** — Concurrency still holds only one inner call. A revoked policy, changed original or repeated intent refuses. The retained host carries the same first date and cuts through cancellation, local SQL waits and aliases.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the five changed Node inputs and retain the R1788 mailbox source decisions. The journal chapter distinguishes schema 17 historical evidence, including the completed R1300 checks, from schema 20 and the retained call that exists today. The direct-send receipt guidance is separately owned in `.6.20` before publication.
- [x] **RENDERED BOOK** — `make book` renders the current per-call date contract and corrected schema and retained-call descriptions.
- Commit: REASONBRAID-REPAIR-1821 (leaf GENERATED-ARTIFACTS.6.17.5.41).

## Change record — GENERATED-ARTIFACTS.6.17.5.42

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1822 | Carry the mailbox run's corrected server deadline through shared UTC
- Behavior: the measured server deadline stays in shared UTC through the mailbox run, its window validation and the SDK request. Existing wire fields, exact request bytes and independent local and monotonic clock domains remain compatible.
- Limits: scoped mailbox run date and codec. The first monotonic cutoff derivation follows in its own slice.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The original host converts the corrected shared deadline to Chrono for the mailbox run. The run converts it back to validate the original window and build the SDK request. The host clock section describes the subsequent per-call lifecycle and older-journal checks as pending.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes the exact closed-run, independent Rust/Python reader and retained host preparation cases with one worker and native loopback. The independent reader accepts exact 413126- and 413106-byte original payloads at the legacy calendar boundaries.
- [x] **NO REGRESSION** — The request accepts the exact reservation expiry as a structural cut and refuses issuance, later deadlines and the missing deadline. The run preserves its historical cut, exact participant bytes, finite payload allowance and existing refusal classes. The original host preserves the corrected five-second skew, original hold and first local monotonic cutoff.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the eight changed Node inputs and retain the R1788 mailbox source decisions. The messages chapter gives a cutoff example, links to the implemented retained call lifecycle and keeps the local, server and monotonic clock meanings. Continue with the first monotonic cutoff.
- [x] **RENDERED BOOK** — `make book` renders the corrected server deadline and current retained-call link.
- Commit: REASONBRAID-REPAIR-1822 (leaf GENERATED-ARTIFACTS.6.17.5.42).

## Change record — GENERATED-ARTIFACTS.6.17.5.43

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1823 | Derive the first mailbox attachment cutoff from shared UTC
- Behavior: the retained mailbox host derives the precise remaining time from its shared UTC sample and the original local deadline. The first Instant sample, checked addition and immutable timeout remain in their original order.
- Limits: scoped first mailbox attachment and shared nonnegative duration. The ordinary journal transition and result-event paths follow separately.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The original storage and server cut use shared UTC, but local attachment still converts the held date into Chrono to compute the positive remainder before constructing the first monotonic cutoff.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-core -p reasonbraid-node --lib` passes the exact Core elapsed-time comparison and retained mailbox host case with one worker and native loopback. The differential check compares full standard durations and refusals across 100 ordered instant pairs.
- [x] **NO REGRESSION** — Zero, fractional, reverse-order, leap-second and calendar-boundary results match the former clock. The retained host continues to own the same first cutoff through aliases, current SQL waits, cancellation and repeated lookup. The local hold and the corrected server cutoff stay bound to the original.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the two exact changed Core and Node inputs. The mailbox source reviews keep their R1788 inputs. The messages chapter explains the original monotonic sampling and gives a fractional-second example. Continue with ordinary journal attempt and linked result-event writers.
- [x] **RENDERED BOOK** — `make book` renders the 2.250-second cutoff example in the attachment section.
- Commit: REASONBRAID-REPAIR-1823 (leaf GENERATED-ARTIFACTS.6.17.5.43).

## Change record — GENERATED-ARTIFACTS.6.17.5.44

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1824 | Carry shared UTC through ordinary attempt and result-event writers
- Behavior: canonical ordinary attempt creation and transition, history and result-event writes carry shared UTC internally. Existing public journal timestamps convert at entry. The SQLite date bytes, caller transaction and outbox association remain compatible.
- Limits: scoped ordinary journal attempt and result-event writes. Command observation writes and wider public journal types have their own migration work.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Canonical attempt preparation and the state/history/event writer still accept Chrono timestamps. The terminal transaction chapter also describes the already implemented composite host finalization as future work.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib --test supervisor_fake --test host_budget` passes the exact outer transaction rollback, ordinary SDK dispatch acknowledgement and original host accounting cases with one worker. The rollback case compares all three nanosecond date strings against Chrono's previous formatter.
- [x] **NO REGRESSION** — The successful inner update, history and outgoing event roll back after a later constraint failure. SDK acknowledgement stays separate from completion. The native host accounting case retains its original attempt association. The actual action-boundary source check passes without changing the existing pins.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the nine changed Node inputs and retain the R1788 mailbox source decisions. The journal chapter gives the matched date example and describes the implemented host finalization transaction. Continue with command admission observation dates.
- [x] **RENDERED BOOK** — `make book` renders the current terminal transaction and matching date example.
- Commit: REASONBRAID-REPAIR-1824 (leaf GENERATED-ARTIFACTS.6.17.5.44).

## Change record — GENERATED-ARTIFACTS.6.17.5.45

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1825 | Carry shared UTC through command admission observation writes
- Behavior: local command receipt, retry observation, refusal retirement and legacy floor writes use shared UTC internally. They preserve the original authorization dates, causal cursors and replay.
- Limits: scoped command and retry observation writes. The ordinary outbox public interfaces and their delivery callers follow as a complete group.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The command admission and legacy-floor writers accept Chrono timestamps while retaining the original authorization date and cursor facts independently.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib` passes the exact idempotent command receipt, ordered cursor retirement and authenticated legacy floor cases using one worker. Command receipt, first observation and legacy floor dates match the previous formatter at nanosecond precision.
- [x] **NO REGRESSION** — Later date samples and repeated floors preserve first receipt bytes. A later causal admission retires only completed refusals. An authenticated legacy floor grants no initial retry credit.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the three changed Node inputs and retain the R1788 mailbox source decisions. The journal chapter gives the matching command and observation dates and explains the independent server date and causal cursors. Continue with the complete ordinary outbox date interfaces and callers.
- [x] **RENDERED BOOK** — `make book` renders the current command receipt and retry observation example.
- Commit: REASONBRAID-REPAIR-1825 (leaf GENERATED-ARTIFACTS.6.17.5.45).

## Change record — GENERATED-ARTIFACTS.6.17.5.46

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1826 | Migrate ordinary event delivery timestamps end to end
- Behavior: ordinary outbox emission, recovered terminal receipt, live acknowledgement and reconnect acknowledgement accept shared UTC. Node and Worker pass the same originally sampled dates. Stored first dates, replay and channel context remain compatible.
- Limits: scoped ordinary event timestamps and their direct public callers. Ordinary command intake, operations and other attempt APIs have their own migration work.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The canonical transition writer uses shared UTC, but direct emission and acknowledgement still accept Chrono. Node reconciliation takes a Chrono sample for its recovered event acknowledgement.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib --test event_context --test worker_delivery` passes four exact receipt, known-event, conflict and reconnect cases using one worker and native loopback. `cargo check --locked --offline -p reasonbraid-node -p reasonbraid-server --test journal_cli --test journal_kill_points --test supervisor_budget --test host_budget --test node_channel` accepts the remaining changed integration callers.
- [x] **NO REGRESSION** — Native results retain the previous nanosecond date bytes and first acknowledgement cursor across redelivery. A conflicting event keeps the original context and the reconnect delivers the same pending result under its original ID. The actual action-boundary source check passes with the existing pins.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the nine changed Node inputs and the direct Server integration fixture. Keep the two R1788 mailbox source decisions. The journal chapter gives the updated shared UTC input and first persisted event date example. Continue with the command intake and operation date interfaces as one group.
- [x] **RENDERED BOOK** — `make book` renders the current ordinary event date interface and replay example.
- Commit: REASONBRAID-REPAIR-1826 (leaf GENERATED-ARTIFACTS.6.17.5.46).

## Change record — GENERATED-ARTIFACTS.6.17.5.47

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1827 | Migrate ordinary command intake and operation timestamps end to end
- Behavior: command receipt, legacy high-water observation and ordinary operation creation now accept shared UTC through their public journal interfaces and live Node and Worker callers. First stored dates, original server authorization bytes and causal retry order remain compatible.
- Limits: scoped command and operation admission APIs and their direct callers. Other ordinary attempt and recovery dates have a separate next slice.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The private command admission and legacy-floor writes already use shared UTC. The public journal intake and operation methods still require Chrono, including Node and Worker ordinary calls. The journal clock comment describes the old generic signature.
- [x] **FIX / FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-node --lib --test worker_retry_policy --test worker_delivery` passes the five exact receipt, operation, legacy floor, reconnect and authorized retry cases with one worker and native loopback. `cargo check --locked --offline -p reasonbraid-node -p reasonbraid-server` with the sixteen remaining affected integration test targets accepts their callers.
- [x] **NO REGRESSION** — Native results retain the prior command receipt, operation creation and legacy floor date strings across changed replay samples. Operation identity remains stable. Reconciliation and the authorized reask reach their original normal outcomes.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the 29 changed Node inputs and two Server test call sites. Compare the exact protected Worker tick and process bodies against R1826. The tick changes its clock sample and floor argument only. The process changes the operation creation clock sample only. The tick digest moves from e78b424cbb57458c8afc9a36b93b61c7b547c7d2d514dcf7076c14728f0e710f to 351b15f44f0fc5a74b010682da4ef85a4a54e73f64d779c7ba898d6b2705d1e7. The process digest moves from d80d49718e6aabac69afd6c21be1d12beaa7ec2e9a93131898ead62002e2cd84 to 0011405af3b7e7a34d5924dec4a911b2c0e3291e1f37632dcd0d8910a210406f. `scripts/check_action_boundary.sh --self-test` passes including 153 scope negatives. Keep the two R1788 mailbox source decisions. The journal chapter gives the updated intake calls and the stable first operation timestamp.
- [x] **RENDERED BOOK** — `make book` renders the current command intake and operation sample.
- Commit: REASONBRAID-REPAIR-1827 (leaf GENERATED-ARTIFACTS.6.17.5.47).

## Change record — GENERATED-ARTIFACTS.6.17.5.48

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1828 | Migrate ordinary attempt lifecycle and recovery timestamps end to end
- Behavior: the ordinary journal's public lifecycle, proof, adjudication and recovery dates now use shared UTC. Native Supervisor and Worker callers use the shared clock, and the Supervisor maps the requested deadline onto the runtime's monotonic clock with exact remaining duration.
- Limits: scoped ordinary journal and direct callers. Legacy host task dates and Worker deadline creation and diagnostic text still have follow-up work. PostgreSQL integration callers were type-checked.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The canonical attempt and transition writers accepted shared UTC internally, but fourteen ordinary journal methods still required Chrono at the public or private boundary. The SDK Supervisor used Chrono for the local record and remaining duration. Inventory 189 call arguments in 28 affected Rust files.
- [x] **FIX / FOCUSED CHECK** — Seven exact `cargo test --locked --offline -p reasonbraid-node` cases pass for lifecycle text, KP-5 recovery and proof, completion collision rollback, direct and proven known failure, pre-acknowledgement deadline, expired authorization and a clock-ahead Worker. `cargo check --locked --offline -p reasonbraid-node -p reasonbraid-server --lib` with all thirteen directly affected integration targets passes. The Worker cases used native loopback with one Cargo worker.
- [x] **NO REGRESSION** — Native results preserve date text and dispatch history. Recovery still reports `outcome_unknown` and proof still lands its own terminal state. Terminal event collision rolls back the state change. Timeout, local refusal and corrected authorization exercise the normal routes.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the exact twenty-eight Rust inputs. The protected Worker `process` body changes only the local sample and removes its conversion before the clock correction. Its digest moves from `0011405af3b7e7a34d5924dec4a911b2c0e3291e1f37632dcd0d8910a210406f` to `b8820d424888728d2dc97df439ce05839dfac13cba4c052eedaeb9a75eec34ca`. `scripts/check_action_boundary.sh --self-test` passes all audit and mutation controls. Preserve the existing R1788 mailbox source decisions. The journal chapter gives the ordinary dispatch and recovery example.
- [x] **RENDERED BOOK** — `make book` renders the lifecycle and recovery example. The local HTML contains both the precise date and crash history guidance.
- Commit: REASONBRAID-REPAIR-1828 (leaf GENERATED-ARTIFACTS.6.17.5.48).

## Change record — GENERATED-ARTIFACTS.6.17.5.49

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1829 | Move Worker deadline selection and clock diagnostics to shared UTC
- Behavior: construct the ordinary SDK and four configured guest deadlines with shared UTC and their exact existing durations. Stale-admission and disagreement diagnostics preserve the established UTC display. Shared UTC retains its original RFC 3339 and JSON formatting.
- Limits: scoped deadline selection and date display. Four explicit conversions remain at legacy guest consumer APIs until `.6.17.5.50`. The native guest test exercises original refusal and recovery before a protected child starts.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Worker constructed five deadlines with Chrono and converted shared decision and clock-correction values back to Chrono for their display.
- [x] **FIX / FOCUSED CHECK** — Two Core exact cases compare date and diagnostic spelling against the old type in 15 inputs and exact duration addition in 42 pairs. Four Node exact native cases pass for a clock-behind stale decision, a clock-ahead authorized dispatch, midpoint rounding and SQLite spelling, and original guest preparation refusal with retained journal custody. Use `cargo test --locked --offline` with one build worker and native loopback for Node.
- [x] **NO REGRESSION** — The existing 60-second default, 3,600-second cap, four configured lifetime selections, and original sample locations stay in force. Fractional duration shifts retain nanoseconds at representation and leap boundaries. The guest refusal leaves one original attempt, and recovery preserves its uncertainty.
- [x] **COMMIT INTEGRATION** — The first normal commit was refused by the storage checker for the arithmetic `subsec_nanos()` call. Use `time::Duration`'s signed nanosecond projection and keep the existing checked range. `bash scripts/check_storage_locality.sh` passes with the same six reviewed exceptions and all six exact tests pass again. The scanner limitation is owned by `.6.21`.
- [x] **SOURCE REVIEW / LOCKSTEP** — The exact clock-only replacements in protected Worker `process` move its digest from `b8820d424888728d2dc97df439ce05839dfac13cba4c052eedaeb9a75eec34ca` to `189d31051ab2790b60e4f6f59f88170e9b78d81600c10d189bfa7732d90d6fbf`. The initial guard run found three negative cases still selecting removed Chrono expressions. Updating their selectors preserves all three renewal negatives. The final `bash -n` and `scripts/check_action_boundary.sh --self-test` pass with all 153 scope negatives. The journal chapter gives the duration and diagnostic examples.
- [x] **RENDERED BOOK** — `make book` renders the journal chapter. Both the exact duration result and diagnostic date appear in the HTML.
- Commit: REASONBRAID-REPAIR-1829 (leaf GENERATED-ARTIFACTS.6.17.5.49).

## Change record — GENERATED-ARTIFACTS.6.17.5.50

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1830 | Retain shared UTC deadlines through guest fixture and Task execution
- Behavior: guest fixture, Task and context request data retain their exact shared UTC deadlines. Ordinary and system owners pass the original cutoff through data checks and monotonic timeout calculations. The existing CLI flags and settings are described consistently in the adapter chapter.
- Limits: scoped retained guest dates and direct runtime callers. Four Work admission calls, original scope comparisons and context capture use explicit conversions at the remaining host interface. Selected runtime controls cover data, custody and cancellation. The native context case uses an isolated PostgreSQL server.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The SDK deadline was already shared UTC, but guest date types converted it to Chrono for storage, handoff and comparison. Three current book passages still marked explicit context CLI selection pending even though `rb-node` implements both flags. The older data wording also described version-2 execution as future.
- [x] **FIX / FOCUSED CHECK** — Five exact native Node cases pass for fixture and Task request data, actual fixture start, original Task binding and canceled Task start custody. The owned PostgreSQL runner passes `thread_context::task_data::version2_task_data_uses_actual_visible_context_and_preserves_legacy_refusal` with one selected case and removes its cluster. The final focused `cargo check --locked --offline -p reasonbraid-node -p reasonbraid-server --lib --test worker_delivery --test node_channel` passes. The first compile identified one legacy assertion in `guest_attachment.rs`. Its comparison now uses the typed original deadline.
- [x] **NO REGRESSION** — All 38 direct integration test constructor arguments and nine aliased Work spawns were reviewed with their direct comparators. Fixture and Task controls preserve exact request equality and refuse changed intent. Cancellation retains original preparation and first clock. The context control exercises actual visible data and legacy rejection while preserving exact deadline equality.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the nineteen Node source edits and twenty direct integration inputs. Compare all twelve affected guard spans with R1829. Changes carry the same dates through parsers, bindings, original timeouts and the still-legacy host boundary. Scope-negative selectors follow the typed expressions. `bash -n` and `scripts/check_action_boundary.sh --self-test` pass with all 153 scope negatives. The adapter chapter preserves the explicit CLI prerequisites and gives a fractional deadline example.
- [x] **RENDERED BOOK** — `make book` renders the exact fractional example and context CLI cross-reference. The three obsolete pending statements are absent from the HTML.
- Commit: REASONBRAID-REPAIR-1830 (leaf GENERATED-ARTIFACTS.6.17.5.50).

## Change record — GENERATED-ARTIFACTS.6.17.5.51

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1831 | Use shared UTC for frozen host scope deadlines and admission clocks
- Behavior: frozen scope deadlines, original work and turn preparation, host start and per-call admission carry shared UTC. Use the same local sample after the existing SQLite write wait and preserve the corrected-server parent-window check. Guest work hands its original deadline directly to the host API.
- Limits: scoped original scope creation, reads and new-spend checks. Recorded facts and terminal timestamps remain a separate next slice. Two explicit date conversions connect the still-legacy fact writer to the shared admission clock.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The ordinary host scope reader, admission writer, Node entrypoints and start/call gates still carry Chrono dates. Guest handoff converts its shared date at the call. The exact fractional limit uses a lexical-locality exception for a duration accessor.
- [x] **FIX / FOCUSED CHECK** — Six exact native `cargo test --locked --offline -p reasonbraid-node` cases pass for frozen terminal input, finite scopes, original host work issuance, prepared admission, original start and bound call dispatch. `cargo check --locked --offline -p reasonbraid-node -p reasonbraid-server --lib --test worker_delivery --test host_budget --test node_channel` passes. The storage checker passes over 1,930 files with five existing exceptions after retiring the now-unused scope entry.
- [x] **NO REGRESSION** — Native results accept the exact cutoff and refuse one extra nanosecond. The selected case reads raw SQLite `created_at` and `deadline` and compares them with the previous format using a nine-digit fractional sample. Original hold, race, start marker and settlement custody controls pass.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the scope and caller edits and the 80 direct test calls inventoried across the public methods. The ordinary and system Work admission bodies and their context Work modules change only by dropping one obsolete deadline conversion per call. Recompute the four exact hashes after comparing their prior bodies, and keep each renewal mutation on the typed input. `bash -n` and `scripts/check_action_boundary.sh --self-test` pass with all 153 scope negatives. The journal chapter gives the typed local deadline, exact SQLite spelling and clock sample behavior.
- [x] **RENDERED BOOK** — `make book` renders the exact UTC storage example and bound Node sampling guidance in the journal chapter.
- Commit: REASONBRAID-REPAIR-1831 (leaf GENERATED-ARTIFACTS.6.17.5.51).

## Change record — GENERATED-ARTIFACTS.6.17.5.52

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1832 | Preserve original host receipt timestamps in shared UTC
- Behavior: host call facts, original resolution and uncertainty, admission closure and terminal recording use shared UTC through their native Node producers and durable SQLite APIs. Reads and replay retain the first date. The book explains the current original finisher and its separate closure and terminal-write steps.
- Limits: scoped host receipt and first-recording dates. Node's remaining explicit Chrono source uses are test code. The Node dependency and workspace advisory remain pending until the rest of the migration qualifies.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Host facts, closures, terminal records and frozen native observations still use Chrono, including two round-trip conversions at the live call admission boundary. The closure chapter still describes final receipt persistence as future work even though the original finisher integrates it.
- [x] **FIX / FOCUSED CHECK** — Six exact native `cargo test --locked --offline -p reasonbraid-node` cases pass for terminal input freeze, scope closure, late call facts, counted terminal replay, original uncertainty and durable-before-local settlement. The focused run builds the library and both affected integration targets. The action-boundary and storage instruments pass with their existing controls.
- [x] **NO REGRESSION** — Native results retain the first recorded date and original evidence across replay. The terminal control compares the nine-digit SQLite receipt, outgoing event and transition date with the previous format. Closure and resolution preserve the same unpaid or retained charges, retry decisions and original local settlement.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the nine host receipt and producer files and removal of the admission bridge. Trace 156 direct calls in 25 candidates, including 146 test arguments in 16 caller files. Preserve post-cleanup sampling and guarded storage order. The journal book shows the three Rust receipt dates and links to the existing terminal integration.
- [x] **RENDERED BOOK** — `make book` renders the exact closure date, terminal cross-reference and first-date replay guidance. The obsolete future-integration sentence is absent.
- Commit: REASONBRAID-REPAIR-1832 (leaf GENERATED-ARTIFACTS.6.17.5.52).

## Change record — GENERATED-ARTIFACTS.6.17.5.53

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1833 | Move Node library clock fixtures to shared UTC
- Behavior: Node library fixtures create native UTC dates and retain the existing SQLite, wire, clock-window and original-custody controls. Shared UTC subtracts a standard duration at nanosecond precision and refuses out-of-range results.
- Limits: scoped Node library fixtures and Core arithmetic. Node integration fixtures still import Chrono in 38 Rust files, so the direct Node dependency remains in this commit. Workspace advisory qualification follows the remaining dependency migration.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Node library fixtures still import Chrono and use it to create date samples, corrected-window controls and prior storage bytes. The one-nanosecond control needs an exact subtraction operation.
- [x] **FIX / FOCUSED CHECK** — Eleven exact native `cargo test --locked --offline` cases pass across Core and Node. The Core case compares addition and subtraction with the old clock for 42 instant-duration pairs each. Node cases prove command and outbox idempotency, terminal precision, legacy retry floor, mailbox attempt and delivery history, first controller date, reservation cutoff and native preparation custody.
- [x] **NO REGRESSION** — Authored expected SQLite dates preserve the nine-digit fractions and the old signed upper calendar endpoint. The original Rust payloads at both calendar bounds pass the independent Python reader and private file control. Initial issuance and the instant one nanosecond before expiry remain valid. One nanosecond before issue, the exact expiry and out-of-range wall envelopes still refuse.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the test-only replacements, their inherited fixture callers and shared subtraction against the previous calendar and diagnostics. The journal and mailbox payload chapters describe exact subtraction, calendar bounds and current storage precision. Integration edge removal stays owned by the next leaf.
- [x] **RENDERED BOOK** — `make book` renders the one-nanosecond boundary example and both signed calendar endpoints. The existing search payload follow-up remains under `.7`.
- Commit: REASONBRAID-REPAIR-1833 (leaf GENERATED-ARTIFACTS.6.17.5.53).

## Change record — GENERATED-ARTIFACTS.6.17.5.54

- Change record: 2026-12-04 | REASONBRAID-REPAIR-1834 | Remove the Node crate's direct Chrono dependency
- Behavior: the Node crate and its integration fixtures use shared UTC directly. The package declaration and locked graph drop the direct Chrono edge. The mdBook shows the current shared UTC deadline for prepared host admission.
- Limits: Chrono remains reachable through Core, Server and the SQLx Core, Postgres and SQLite drivers. SQLx MySQL remains in lockfile dependency metadata and is absent from the active inverse tree. The workspace advisory remains pending until all active paths are removed.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The remaining integration fixtures import Chrono or inherit its dates and durations. Node still declares the dependency. The prepared host admission example passes the earlier Chrono deadline type to a Rust API that now requires shared UTC.
- [x] **FIX / FOCUSED CHECK** — `cargo check --locked --offline -p reasonbraid-node --tests` passes. Nine distinct exact native integration cases cover host holds, clock midpoint and range, cached admission, bounded retry, supervisor clock and expired leases, call custody and atomic host issuance. The two directly touched cases pass after simplifying their timestamp expressions.
- [x] **NO REGRESSION** — Scripted tests preserve the one-nanosecond SQLite cutoff and both nine-digit stored dates, the 100-microsecond retry receipt and the negative reservation window. The measured clock retains midpoint rounding and both signed directions of a two-minute offset.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the 39 affected integration files, including inherited fixture callers. The lockfile changes only by deleting Node's Chrono edge. The locked direct graph and complete workspace inverse graph confirm the remaining paths. Correct the prepared-host deadline example and keep the PostgreSQL precision control owned by the next leaf.
- [x] **RENDERED BOOK** — `make book` renders the 20-second shared UTC deadline and its use by `Node::prepare_host_turn`. The previous Chrono expression is absent.
- Commit: REASONBRAID-REPAIR-1834 (leaf GENERATED-ARTIFACTS.6.17.5.54).

## Change record — GENERATED-ARTIFACTS.6.17.5.55

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1835 | Move Server outbox leases to shared UTC
- Behavior: outbox claims and completion accept shared UTC, and claims take a signed duration. The SQLx Time driver receives the full fraction for PostgreSQL rounding. A calendar overflow returns an invalid-argument error before any claim write.
- Limits: scoped to the outbox writer and its caller-supplied clock. The Server's other Chrono paths, the stored-receipt reader and the workspace advisory gate have remaining work.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — The lease writer and completion bind Chrono dates. Its direct duration addition panics when the last supported ordinary date advances by one second. SQLx's locked encoding rounds the signed distance from the database epoch. Early Unix-relative truncation would alter pre-2000 sub-microsecond dates.
- [x] **FIX / FOCUSED CHECK** — The exact Core output control passes with full Unix nanosecond assertions for 15 calendar and leap-second cases. `python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py outbox_worker` passes all eight native tests on the owned PostgreSQL cluster. The runner stops and removes its cluster after success.
- [x] **NO REGRESSION** — Native PostgreSQL stores the two computed deadlines at -1 and +1 microsecond relative to its epoch. Claims before the stored expiry refuse and reclamation at expiry issues a new token. Completion at expiry refuses. The overflow case leaves the row unleased at attempt zero. Existing exclusive claims, stale fencing, retry and delivery deduplication pass in the same suite.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the one accessor, two bound-clock entry points, their SQLx 0.8.6 encoder behavior and the updated original test callers. The authority chapter includes the Rust call sequence, signed precision example and out-of-range refusal. The next reader task owns supported calendar validation for stored cross-domain receipts.
- [x] **RENDERED BOOK** — `make book` renders the PostgreSQL outbox lease anchor, the pre-2000 microsecond example and the controlled range error.
- Commit: REASONBRAID-REPAIR-1835 (leaf GENERATED-ARTIFACTS.6.17.5.55).

## Change record — GENERATED-ARTIFACTS.6.17.5.56

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1836 | Validate stored cross-domain receipt dates
- Behavior: the tenant-admin receipt listing reads PostgreSQL times through SQLx Time and checks the calendar before serializing shared UTC. Unsupported stored dates return HTTP 500 with code `dependency_unavailable`.
- Limits: scoped to cross-domain receipt listing and its PostgreSQL read path. Other server timestamp paths and the workspace advisory gate remain pending.
- Documentation: current
- [x] **ISSUE / REPRODUCE** — Source review confirms that the former binary decoder uses panicking addition and that the receipt schema permits timestamps outside the supported UTC calendar.
- [x] **FIX / FOCUSED CHECK** — The owned PostgreSQL runner invokes `cargo test --locked -p reasonbraid-server --test cards --offline the_card_import_runs_the_ladder_and_lands_the_local_role -- --nocapture --test-threads=1 --exact`. Result: 1 passed, 0 failed, 0 ignored, 11 filtered out. Both unsupported stored dates reach the typed column error through HTTP. The runner stops and removes its cluster.
- [x] **NO REGRESSION** — The current receipt keeps its UTC suffix. The historical receipt sorts first and retains all six stored fractional digits. The two range refusals return the same generic error shape, and restoring a valid stored date restores the listing. The original card-import and agreement receipt checks pass.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the one date column and its boundary conversion against the original tenant authorization and ordering. The authority chapter gives the exact historical date example and documented error response.
- [x] **RENDERED BOOK** — `make book` renders the historical receipt timestamp and the response code under the receipt listing.
- The first commit attempt highlighted the missing literal Cargo invocation in the focused check record. The evidence now includes the invocation and actual result from the passing native run.
- Commit: REASONBRAID-REPAIR-1836 (leaf GENERATED-ARTIFACTS.6.17.5.56).

## Change record — GENERATED-ARTIFACTS.5.11

- Change record: 2026-12-05 | REASONBRAID-CLEANUP-0030 | Complete the December 5 safe artifact review
- Behavior: remove the two duplicate mdBook success logs `target/book_17.log` and `target/book_222.log`, totaling 412 logical bytes.
- Limits: scoped to those repository-local, ignored logs. Retain the compiler caches and remaining diagnostics.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — Both files contain the same canonical book build command and generic success lines. The two 206-byte files share SHA-256 `7b125a0265e12a08a975adb69b72a901d5f5681053efb24b8f0c9daf14142c22`. `git check-ignore` confirms both names and a fixed-string tracked-source search finds no citation. The guard checks original identity, age, owner, link count and volume. Native `lsof` finds no open handles.
- [x] **ADDRESSED / FOCUSED CHECK** — Guarded unlink removes exactly two files. An independent top-level scan finds both paths absent and the log count falls from 2627 to 2625. Each completed PostgreSQL workspace is absent after its runner exits.
- [x] **NO REGRESSION** — The completed same-volume census observes 30 legacy and 3514 current incremental `.bin` files, with no `.log` or `.bin` matches in either release or deps tree. The rebuildable book and its producer are retained. The first read-only scan was canceled during the legacy deps walk. The follow-up stats only directories and matching names and completes all roots.
- [x] **LOCKSTEP** — Overwrite the latest cleanup entry and update the building annex, task index and resume pointer. Resume policy review UTC migration after the clean commit.
- Commit: REASONBRAID-CLEANUP-0030 (leaf GENERATED-ARTIFACTS.5.11).

## Change record — GENERATED-ARTIFACTS.6.17.5.57

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1837 | Migrate stored policy review scheduling dates
- Behavior: decode all three stored trigger streams and the latest review date through SQLx Time and the shared checked UTC calendar. The guarded receipt reader reuses the same conversion. Equal instants are covered. An occurrence one stored microsecond later can recur once the existing review is done.
- Limits: PostgreSQL supplies the occurrence dates and the existing waiver window. The recurrence cutoff remains the review's creation time. The separately owned `.6.22` covers the gap between the recurrence decision and completion behavior.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The policy scheduler still used SQLx Chrono timestamps in the three query streams, in its latest-occurrence map and in the latest-review lookup. Moving the checked receipt conversion to the database boundary lets both readers validate the same calendar.
- [x] **ADDRESSED** — Use the SQLx Time driver and checked UTC values at the PostgreSQL boundary. Compare the exact instants in the existing per-pair selection.
- [x] **FOCUSED CHECK** — `cargo test --locked -p reasonbraid-server --test policy --offline -- --nocapture --test-threads=1 --exact the_scheduled_reviews_evaluate_the_triggers the_lifecycle_verbs_refuse_another_tenants_publication` passed 2 with 36 filtered out. The recurrence assertion fixes one occurrence at the exact stored review instant and then advances it one microsecond. The control also checks the waiver window, due dedupe and forced insert failure.
- [x] **NO REGRESSION** — `cargo test --locked -p reasonbraid-server --test cards --offline -- --nocapture --test-threads=1 --exact the_card_import_runs_the_ladder_and_lands_the_local_role` passed 1 with 11 filtered out. It checks ordered historical receipt precision, controlled unsupported dates and recovery. Both commands ran in the same owned PostgreSQL cluster, which the runner stopped and removed. Rust formatting and `git diff --check` passed.
- [x] **LOCKSTEP** — The review section states the database's exact precision, an example at the cutoff and the currently observable handling of occurrences while a review is due.
- Commit: REASONBRAID-REPAIR-1837 (leaf GENERATED-ARTIFACTS.6.17.5.57).

## Change record — GENERATED-ARTIFACTS.6.17.5.58

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1838 | Preserve UTC precision in evidence assessment and derivation reads
- Behavior: decode PostgreSQL assessment creation and derivation dates through the shared UTC calendar. Both assessment lists and the derivation list preserve stored microseconds in the existing UTC JSON fields.
- Limits: PostgreSQL supplies stored time and ordering. The existing authoring tenant and citation predicates govern visibility. Chrono remains in other Server code and dependency edges.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — Both row decoders exposed SQLx Chrono timestamps. The claim route comment and evidence chapter also described every claim identifier as caller-supplied even though the deliberation path computes a digest and checks membership. Older row visibility follows the authoring tenant column added before the namespace column.
- [x] **ADDRESSED** — Use checked conversion for each row and align the evidence chapter with both identifier sources and legacy visibility. Correct the manifest comments for the already-migrated outbox lease clock.
- [x] **FOCUSED CHECK** — `cargo test --locked -p reasonbraid-server --test profiles --offline -- --nocapture --test-threads=1 --exact the_derivation_graph_edges_roundtrip_and_replay the_claim_assessments_validate_the_citation an_assessment_is_read_by_the_tenant_that_authored_it the_two_assessment_writers_are_two_namespaces` passed 4 with 184 filtered out. Both assessment paths and the derivation read return `1969-12-31T23:59:59.123456Z` exactly.
- [x] **NO REGRESSION** — The same PostgreSQL run verifies derivation replay, assessment citation, separation between co-citing tenants, and thread versus external namespace replay. The runner stopped and removed the owned PostgreSQL cluster. Formatting and `git diff --check` passed.
- [x] **LOCKSTEP** — The evidence chapter gives an exact timestamp example and describes caller labels, thread digests and visibility for older rows.
- Commit: REASONBRAID-REPAIR-1838 (leaf GENERATED-ARTIFACTS.6.17.5.58).

## Change record — GENERATED-ARTIFACTS.6.17.5.59

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1839 | Preserve UTC precision in deployment receipt history
- Behavior: decode deployment receipt dates through SQLx Time and the shared UTC calendar. The JSON `recorded_at` preserves the stored microsecond instant and its UTC spelling.
- Limits: PostgreSQL supplies timestamps and orders the history by date and receipt ID. The assignment's publication owner, row-level tenant filter and immutable receipt rules still apply. The workspace Chrono migration remains open.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The listing still decoded the audit date as SQLx Chrono. The database already provided exact timestamp ordering and the existing shared UTC decoder supports the same finite wire range.
- [x] **ADDRESSED** — Validate the decoded date at the PostgreSQL boundary and serialize it as shared UTC. Keep the existing read transaction and storage-error mapping.
- [x] **FOCUSED CHECK** — `cargo test --locked -p reasonbraid-server --test policy --offline -- --nocapture --test-threads=1 --exact the_deployment_rides_the_effective_publication_per_target the_lifecycle_verbs_refuse_another_tenants_publication` passed 2 with 36 filtered out. Both listed timestamps have a UTC suffix and equal the original database instants at microsecond precision.
- [x] **NO REGRESSION** — The same PostgreSQL run verifies reporter identity, immutable ordered history, foreign-tenant exclusion and atomicity of the assignment and receipt writes under failure. The runner stopped and removed the owned PostgreSQL cluster. Formatting and `git diff --check` passed.
- [x] **LOCKSTEP** — The deployment chapter documents `recorded_at` precision and the receipt ID tiebreaker beside the history example.
- Commit: REASONBRAID-REPAIR-1839 (leaf GENERATED-ARTIFACTS.6.17.5.59).

## Change record — GENERATED-ARTIFACTS.6.17.5.60

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1840 | Check policy correction expiries as shared UTC
- Behavior: validate policy correction expiry input with the shared RFC 3339 parser and bind the UTC instant through the PostgreSQL Time encoder. The immediate JSON response repeats the submitted text. PostgreSQL retains the existing microsecond resolution.
- Limits: malformed input still identifies `expires_at` as a malformed RFC 3339 time with HTTP 400. The detail uses the shared parser's wording. PostgreSQL provides the waiver evaluation clock and the correction listing's timestamp rendering.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The policy correction expiry input still used Chrono for parsing and SQLx binding. The outbox already supplied the compatible epoch conversion through SQLx Time.
- [x] **ADDRESSED** — Share the exact timestamp encoder at the database boundary and use checked UTC for the correction writer and its relative expiry fixtures.
- [x] **FOCUSED CHECK** — `cargo test --locked -p reasonbraid-server --test policy --offline -- --nocapture --test-threads=1 --exact the_drift_corrections_and_outcomes_ride_the_records the_scheduled_reviews_evaluate_the_triggers` passed 2 with 36 filtered out. Input 1,501 nanoseconds on each side of the database epoch stores at signed one microsecond. The positive control has a nonzero offset. The receipt repeats both input spellings, and the same run checks malformed and missing expiry and the in-force waiver window.
- [x] **NO REGRESSION** — `cargo test --locked -p reasonbraid-server --test outbox_worker --offline -- --nocapture --test-threads=1 --exact outbox_lease_preserves_postgres_epoch_precision` passed 1 with 7 filtered out. The runner stopped and removed the shared isolated PostgreSQL cluster. Formatting and `git diff --check` passed.
- [x] **LOCKSTEP** — The policy chapter explains the immediate response and stored precision with a concrete offset example.
- Commit: REASONBRAID-REPAIR-1840 (leaf GENERATED-ARTIFACTS.6.17.5.60).

## Change record — GENERATED-ARTIFACTS.6.17.5.61

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1841 | Preserve UTC precision in dependency health observations
- Behavior: record and report probe clocks with shared UTC. Freshness uses the entire instant, while the existing `age_ms` displays signed whole milliseconds. Observed, checked and last-up timestamps keep their UTC offset spelling.
- Limits: the probe schedule and bounded certificate validity checks continue to supply the same outcomes. The health body discloses state and age without the private probe error detail. Other Server clock paths still require migration.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — Health observations and report clocks still used Chrono's date and duration types. The route compares full instants even though its age field is expressed in whole milliseconds.
- [x] **ADDRESSED** — Use shared UTC exact duration and signed age calculations. Convert certificate validity instants at the current certificate API boundary.
- [x] **FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-server --lib health::tests -- --nocapture --test-threads=1` passed 3 with 358 filtered out. A negative signed age stays fresh. A probe at 30 seconds is fresh and one nanosecond later is stale. Both observations show `age_ms: 30000` and the latter report preserves nine fractional digits.
- [x] **NO REGRESSION** — `cargo test --locked -p reasonbraid-server --test health --offline -- --nocapture --test-threads=1 --exact a_stopped_dependency_is_reported_down_with_its_last_up_instant the_first_probe_round_completes_before_the_prober_is_handed_back` passed 2 with 1 filtered out. The HTTP probe reports real dependency loss, retains the last-up instant and keeps probe details in logs. The runner stopped and removed the owned PostgreSQL cluster. Formatting and `git diff --check` passed.
- [x] **LOCKSTEP** — The deployment chapter explains the example threshold and displayed age in the real operator surface.
- Commit: REASONBRAID-REPAIR-1841 (leaf GENERATED-ARTIFACTS.6.17.5.61).

## Change record — GENERATED-ARTIFACTS.6.17.5.62

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1842 | Evaluate operating hours with shared UTC
- Behavior: evaluate UTC operating hours and grant daily windows from the exact UTC instant. An encoded leap second stays in its original minute. The parser accepts the same five-byte endpoint spellings as before.
- Limits: scoped to the shared time-of-day evaluator. Existing clock sources still supply the eligibility instant, with conversion at the call where needed. Declared hours and grant conditions keep their existing meaning. Other Chrono paths remain.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The parser still used Chrono time-of-day types. Its five-byte guard and numeric parser allowed extra spellings that the book omitted. The unchanged parser passed `cargo test --locked --offline -p reasonbraid-server --lib -- --exact wake::tests::the_formats_are_exact --nocapture --test-threads=1` with the three whitespace compatibility assertions, 1 passed and 360 filtered out.
- [x] **ADDRESSED** — Use shared UTC and the existing day clock for profile, delivery, presence and grant decisions. The first compile identified one grant condition still calling with a time-of-day value. Update that caller and cover it in the focused check.
- [x] **FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-server --lib -- --nocapture --test-threads=1 wake::tests authority::conditions::tests` passed 8 with 353 filtered out. Cases cover established spellings, exact window edges, wraps, pre-epoch time and the encoded leap second.
- [x] **NO REGRESSION** — Native PostgreSQL `cargo test --locked -p reasonbraid-server --test profiles --offline -- --nocapture --test-threads=1 --exact the_wake_policy_and_operating_hours_are_formats_and_gates a_grants_conditions_are_typed_at_issuance_and_evaluated_at_admission` passed 2 with 186 filtered out. Native `cargo test --locked -p reasonbraid-server --test node_channel --offline -- --nocapture --test-threads=1 --exact a_profile_without_availability_holds_nothing_back the_zero_concurrency_wake_gate_holds_the_delivery` passed 2 with 95 filtered out. The runner stopped and removed the owned PostgreSQL cluster.
- [x] **SOURCE REVIEW / LOCKSTEP** — Review the one moved input against R1835. The Core diff only exposes the already-validated whole-second field. The mailbox source review still passes for preparation111 and consumer59. The profile and authority chapters document the common window grammar and behavior.
- Commit: REASONBRAID-REPAIR-1842 (leaf GENERATED-ARTIFACTS.6.17.5.62).

## Change record — GENERATED-ARTIFACTS.6.17.5.63

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1843 | Migrate workload certificate validity clocks
- Behavior: use shared UTC for certificate validity, verifier time, elapsed lifetime and signed leaf expiry. Enrollment and rotation carry the signed whole-second expiry to PostgreSQL and the response. The renewal clock preserves the one-third threshold at nanosecond precision.
- Limits: issuer selection, trust overlap, the coded expiry bound and certificate storage semantics are preserved. The underlying verification library receives the same Unix seconds. Other Server clocks and the workspace Chrono gate remain open.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — Certificate expiry types, duration comparison, day clocks and database expiry bindings still used Chrono. The old CA decision described renewal at the next issuance, while the shipped prober invokes it at an interval even without an enrollment.
- [x] **ADDRESSED** — Reuse the shared seconds, signed nanosecond difference and PostgreSQL encoder. Verify the signed certificate expiry against its stored value on both write paths and align the decision and chapter with the actual prober.
- [x] **FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-server --lib -- --exact --nocapture --test-threads=1 ca::issued_leaf_binding::a_generation_stops_vouching_at_its_not_after_exactly ca::issued_leaf_binding::renewal_is_due_at_a_third_of_the_lifetime_exactly ca::issued_leaf_binding::a_leaf_never_outlives_its_issuer ca::issued_leaf_binding::the_returned_expiry_is_the_one_signed_into_the_certificate` passed 4 with 357 filtered out.
- [x] **NO REGRESSION** — Native PostgreSQL `cargo test --locked -p reasonbraid-server --test node_enrollment --offline -- --nocapture --test-threads=1 --exact a_token_enrolls_exactly_once_and_lands_identity_rows the_ca_mints_its_own_successor_once_and_every_server_adopts_it` passed 2 with 25 filtered out. Native `cargo test --locked -p reasonbraid-server --test node_channel --offline -- --nocapture --test-threads=1 --exact rotation_issues_a_fresh_certificate_and_both_identities_handshake` passed 1 with 96 filtered out. The runner stopped and removed the owned PostgreSQL cluster.
- [x] **SOURCE REVIEW / LOCKSTEP** — Only the Core signed time method's visibility and documentation changed in the guarded source closure. Review that method against R1842. The mailbox source review still passes for preparation111 and consumer59. The channel chapter states the certificate's whole-second stored precision.
- Commit: REASONBRAID-REPAIR-1843 (leaf GENERATED-ARTIFACTS.6.17.5.63).

## Change record — GENERATED-ARTIFACTS.6.17.5.64

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1844 | Migrate backup and restore receipt reporting dates
- Behavior: decode backup and restore receipt dates as shared UTC, retain receipt order and report signed whole-millisecond ages. Preserve the existing `+00:00` timestamp spelling and full available fraction.
- Limits: scoped to reporting. The status route compares the file size and recorded receipt digests. The restore script checks the file's digest before restore. The receipt format and recovery rule are the same.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The operator report used Chrono for both receipt structures, date ordering and age. The book also attributed an unreceipted finished dump to a failed dump operation, whereas the producer only publishes the finished dump after `pg_dump` succeeds and then writes the receipt.
- [x] **ADDRESSED** — Reuse shared UTC parsing and exact signed age arithmetic in the report. Explain the size and digest checks in their actual entry points.
- [x] **FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-server --lib backups::tests -- --nocapture --test-threads=1` passed 4 with 357 filtered out. Evidence includes a nine-digit offset timestamp, an exact signed age, missing and truncated dumps, and the unchanged recovery classification.
- [x] **NO REGRESSION** — Native PostgreSQL `cargo test --locked -p reasonbraid-server --test backup_restore --offline -- --nocapture --test-threads=1 --exact the_backup_status_is_reported_from_what_the_scripts_leave_behind` passed 1 with 1 filtered out. It runs the existing backup and restore recipes, checks the report before and after the restore, and excludes a damaged dump. The runner stopped and removed the owned PostgreSQL cluster.
- [x] **LOCKSTEP** — The deployment chapter describes report time precision, the restore digest check and when a completed dump can lack a receipt.
- Commit: REASONBRAID-REPAIR-1844 (leaf GENERATED-ARTIFACTS.6.17.5.64).

## Change record — GENERATED-ARTIFACTS.6.17.5.65

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1845 | Preserve UTC precision in evidence acquisition receipts
- Behavior: HTTP, Git, browser and extraction acquisition receipts use shared UTC for their existing `acquired_at` field. The recorded fraction and UTC JSON spelling are preserved.
- Limits: scoped to receipt time. The snapshot retrieval clock is separate. The existing per-chunk storage behavior is documented and owned for repair by `.6.23`.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — The four receipt structures and their producers still used Chrono for the acquisition instant. Snapshot timestamps are separate fields and have their own migration owner.
- [x] **ADDRESSED** — Sample and serialize acquisition dates through shared UTC. Retain the receipt's existing shape and the evidence flow behind it.
- [x] **FOCUSED CHECK** — `cargo test --locked --offline -p reasonbraid-server --lib -- --exact --nocapture --test-threads=1 fetcher::tests::the_receipt_carries_the_digest_and_the_chain git::tests::the_receipt_carries_the_commit_the_digest_and_the_manifest` passed 2 with 359 filtered out. Both receipts preserve nine decimal places. The HTTP example normalizes its offset and the Git example predates 1970.
- [x] **NO REGRESSION** — Native PostgreSQL `cargo test --locked -p reasonbraid-server --test profiles --offline -- --nocapture --test-threads=1 --exact the_r2_acquisition_persists_the_served_document_s_own_evidence the_r3_render_persists_the_document_and_one_edge_per_chunk` passed 2 with 186 filtered out after the focused `reasonbraid-extract` binary build. Native `cargo test --locked -p reasonbraid-server --test evidence_git_snapshot --offline -- --nocapture --test-threads=1 --exact the_git_snapshot_is_an_external_reference_keyed_on_its_commit` passed 1 with 4 filtered out. The runner stopped and removed the owned PostgreSQL cluster.
- [x] **LOCKSTEP** — The evidence chapter gives an exact UTC receipt example, identifies the separate snapshot clock and explains current chunk versus stored-edge behavior.
- Commit: REASONBRAID-REPAIR-1845 (leaf GENERATED-ARTIFACTS.6.17.5.65).

## Change record — GENERATED-ARTIFACTS.6.17.5.66

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1846 | Migrate stored snapshot read dates and staleness
- Behavior: decode snapshot retrieval, refresh, deletion and tenant freshness dates as shared UTC. The staleness query binds its UTC cutoff through the same PostgreSQL precision rules.
- Limits: scoped to read surfaces. Missing dates remain nullable. Each tenant's citation supplies its own horizon and visibility. The existing snapshot writes are a separate migration slice.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — Both snapshot reads decoded their common row with SQLx Chrono timestamps, including the nullable fields. The staleness route also bound a Chrono clock. The tenant filters and ordering live in the shared SQL.
- [x] **ADDRESSED** — Use checked conversion for each returned date and the shared PostgreSQL encoder for the query instant. Preserve the existing strict cutoff, filter scope and ordering.
- [x] **FOCUSED CHECK** — `cargo test --locked -p reasonbraid-server --test profiles --offline -- --nocapture --test-threads=1 --exact the_snapshot_store_roundtrips_replays_and_withdraws a_reacquisition_refreshes_the_citing_tenants_own_freshness_horizon the_retention_enforcement_and_the_freshness_surface` passed 3 with 185 filtered out. A historical retrieval time and the tenant-specific archived horizon preserve their six fractional digits.
- [x] **NO REGRESSION** — Native PostgreSQL `cargo test --locked -p reasonbraid-server --test evidence_git_snapshot --offline -- --nocapture --test-threads=1 --exact a_tombstoned_commit_acquired_again_is_a_new_row` passed 1 with 4 filtered out. The focused cases cover both snapshot classes, replay, withdrawal and existing retention. Both owned PostgreSQL clusters were stopped and removed.
- [x] **LOCKSTEP** — The evidence rules chapter describes UTC and the nullable read fields alongside the tenant freshness horizon.
- Commit: REASONBRAID-REPAIR-1846 (leaf GENERATED-ARTIFACTS.6.17.5.66).

## Change record — GENERATED-ARTIFACTS.6.17.5.67

- Change record: 2026-12-05 | REASONBRAID-REPAIR-1847 | Migrate snapshot retrieval and citation horizon writes
- Behavior: submit both snapshot classes with shared UTC dates. A replay keeps the original retrieval instant and replaces only the re-acquiring tenant's freshness horizon. External references declare no horizon.
- Limits: PostgreSQL stores microseconds. Retention and site act clocks are separate migration slices. The existing independent citation write is tracked for atomicity in `.6.24`.
- Documentation: current
- [x] **ROOT CAUSE / OWNERSHIP** — Both snapshot submission paths and the citation upsert accepted Chrono timestamps, including the horizon deserialized at the HTTP route. The checked database encoder already serves the snapshot read cutoff.
- Initial commit check: BOUND-INSTANTS blocked both retrieval binds. The lexical classifier picked the encoder's module name as the bound value instead of the timestamp argument. Keep the migration in this leaf and repair that input shape in the census.
- [x] **ADDRESSED** — Use shared UTC at each submission and replay caller and bind through the common PostgreSQL encoder. Keep the optional citation horizon and both snapshot identity keys.
- [x] **FOCUSED CHECK** — `cargo test --locked -p reasonbraid-server --test profiles --offline -- --nocapture --test-threads=1 --exact the_snapshot_store_roundtrips_replays_and_withdraws a_reacquisition_refreshes_the_citing_tenants_own_freshness_horizon` passed two. The offset horizon `1970-01-01T01:59:59.321653999+02:00` stores as `1969-12-31T23:59:59.321654Z` on first filing and replay. `cargo test --locked -p reasonbraid-server --test evidence_git_snapshot --offline -- --nocapture --test-threads=1 --exact the_git_snapshot_is_an_external_reference_keyed_on_its_commit` passed one. The Git snapshot stores `1999-12-31T23:59:59.999998499Z` as `1999-12-31T23:59:59.999999Z` and keeps that date on replay.
- [x] **NO REGRESSION** — Native PostgreSQL `cargo test --locked -p reasonbraid-server --test tenant_export --offline -- --nocapture --test-threads=1 --exact a_tenant_export_carries_its_own_rows_and_nothing_else` and `cargo test --locked -p reasonbraid-server --test tenant_import --offline -- --nocapture --test-threads=1 --exact a_removed_tenant_is_written_back_exactly_as_exported` passed one each. The owned test cluster was stopped and removed.
- [x] **COMMIT INTEGRITY** — Follow the single argument of a direct checked UTC bind in provenance and escape triage. `python3 -B scripts/census_bound_instants.py --self-test` passed 37 controls, including fallible SQLx binding and an unrelated call. `python3 -B scripts/census_bound_instants.py --check` passed all 80 sites over 78 keys.
- [x] **LOCKSTEP** — The evidence rules chapter covers the offset input, UTC storage precision, replay horizon and separate snapshot and citation writes.
- Commit: REASONBRAID-REPAIR-1847 (leaf GENERATED-ARTIFACTS.6.17.5.67).
