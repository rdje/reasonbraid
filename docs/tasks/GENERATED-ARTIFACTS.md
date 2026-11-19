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
  Status: `active`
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
  Status: `pending`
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
  Status: `active`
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
  Status: `active`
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
  Status: `active`
  Goal: classify historical expected-result JSON by its actual author/producer,
    retain hand-authored oracles and migrate derived result outputs/consumers.
  Defect: P1 scheduled here before publication — adjudication_repair_fixture writes
    its generated94-name expected map beneath docs; repair PG seal reads that
    fixed source-path map. Classify the oracle and migrate the actual writer and
    reader together. The archive family .3.2.3.3.10 preserves source custody first.
  Defect: P1 scheduled here before publication — prune_window_repair_prepare.expected
    writes prune_window_repair_expected.json and prune_window_repair_library_expected.json
    beneath docs, then seal consumes those fixed paths. Its PG map derives prior
    maps plus two explicit case names; the library map derives297 retained native
    names plus one explicit range-edge unit. Classify/preserve oracle declarations
    and required inputs, migrate writer/readers together and verify regeneration;
    unavailable retained-native population replay remains .4.1, never invented.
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
  Status: `active`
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
  Status: `pending`
  Goal: Remove/ignore the two derived prune-window repair catalogs after the actual writer and both prune-window/adjudication consumer families use checked target custody.
  Acceptance: actual affected bounded commands regenerate exact PG136/library298 with permanent absence, all authored rules/source/native-input identities survive, no maintained source-path or old-JSON-blob producer input remains, directly affected focused controls are green and historical limits remain honest. The separate original-window catalog removal stays .4.4.3.

- ID: `GENERATED-ARTIFACTS.3.2.4.4`
  Status: `active`
  Goal: Replace the seven flat catalogs' derived membership and the eleven-suite adjacent plan with authored rules/source or authenticated-prior-input recipes; migrate all remaining consumers before untracking outputs.
  Acceptance: every remaining classification row is either justified authored input or owned/verified output migration with explicit unavailable historical replay; no generated JSON relabelled or renamed to evade the policy.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.1`
  Status: `done`
  Priority: P1 prerequisite for .4.2/.4.3, next after classification .4.1.
  Goal: Implement reviewed authored outcome declarations and source-driven population reconstruction for all seven flat maps, preserving seven original failure judgments and exact historical ordering without reading old JSON blobs.
  Acceptance: actual current source recipe reproduces all seven maps from named own Git/fixture recipes, including prior-then-new ordering for three baselines; full source/producer identities, negative parsing/case/revision/custody controls and immutable fresh target receipts pass. No compile/native qualification. Preserve original scope/recipe inputs; review lexer/registration contracts before promoting the feasibility probe.
  Implementation note: Feasibility uses the existing prune_baseline_projection.mask, enumerates real test attributes and registered external modules recursively in named Git sources, and overlays the original duplicate/prune/window fixture recipes for baseline cases. It refuses inline modules/cycles/ambiguous registrations rather than guessing. Repair profiles use R0753/R0756/R0757/R0759; baselines use DOC0292/DOC0298/DOC0301 plus original fixture transforms. Preserve seven explicit FAILED cases and global-sorted repair versus prior-then-new baseline serialization.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.2`
  Status: `pending`
  Goal: Reconstruct the adjacent eleven-suite plan from nine authenticated prior logs and two named own Git test populations, then migrate its writer/readers/provenance and remove the generated catalog.
  Acceptance: all eleven original populations/260 names and serialized metadata regenerate with complete input pins/framed parsing and changed/absent input refusals; current scoped freeze/adjacent consumers use checked target metadata, old native banks remain immutable and no fresh native listing/PG qualification is inferred.

- ID: `GENERATED-ARTIFACTS.3.2.4.4.3`
  Status: `pending`
  Goal: Migrate all remaining six flat-map consumers and provenance from stored catalogs to source-derived checked target registries, untracking each only after its actual closure; split producer families before edits.
  Acceptance: affected maintained scoped entries and copied input/registry/custody controls pass, no stored JSON/Git blob input remains, authored outcome rules stay explicit and historical native prerequisites/limits remain strict. Adjudication's seventh map is owned by .4.2.

- ID: `GENERATED-ARTIFACTS.3.2.5`
  Status: `pending`
  Goal: finish the remaining tracked-artifact census across all file formats,
    including doctrine TSV baselines, captures, generated code and narrative records.
    Preserve authored configuration, sources and canonical documentation; migrate
    confirmed outputs with separately bounded producer leaves as necessary.
  Acceptance: source-only tip with owned regeneration recipes and honest historical
    limits; complete-index forced-add controls and focused affected checks pass.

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
  Status: `pending`
  Goal: inspect every unpublished commit for artifact blobs before publication;
    prepare a source-only history plan and coordinate any published rewrite
    explicitly with the director. Never rewrite shared history without authority.
  Priority: publication hold; current source publication remains blocked here.

- ID: `GENERATED-ARTIFACTS.5`
  Status: `done`
  Goal: perform the due daily safe artifact cleanup, overwrite the cleanup record,
    and check README/claim/containment donor revisions as read-only inputs.
  Priority: this session after the active source-only workflow repair.

- ID: `GENERATED-ARTIFACTS.4.1`
  Status: `pending`
  Goal: preserve or explicitly replace canonical history retrieval before any
    filtered-history candidate or publication. Rotation notices name predecessor
    commit/blob identities; rewriting ancestors invalidates those addresses.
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

- ID: `GENERATED-ARTIFACTS.6`
  Status: `pending`
  Goal: after source-only implementation and history-candidate preparation,
    run the full clean regeneration/checkpoint/gates plus make schemas on the
    same revision before any authorized publication, then consume actual remote
    CI/schema artifact download. Request a quiet host if needed.
  Acceptance: actual complete logs/native receipts and clean source-only index;
    distinguish unavailable historical replay and every unqualified feature.
  Priority: deferred verification; activate only after2/3 and history preparation4.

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

## Current Frontier

| Order | Leaf | Status | Why next |
| --- | --- | --- | --- |
| 1 | `GENERATED-ARTIFACTS.3.2.4.3.4` | `pending` | Remove/ignore both repair catalogs after completed writer, PG and shared Rust/adjudication custody migration. |
| 2 | `GENERATED-ARTIFACTS.2.2` | `done` | Command/read controls run cold; all 14 exports reproduce exactly. |
| 3 | `GENERATED-ARTIFACTS.2.1` | `done` | Current core exports regenerate byte-identically without tracked outputs. |
| 4 | `GENERATED-ARTIFACTS.2.3` | `done` | Current channel/work exports reproduce exactly without current-file dependencies. |
| 5 | `GENERATED-ARTIFACTS.2.4.4` | `done` | All fourteen historical5 exports reproduce exactly from source. |
| 6 | `GENERATED-ARTIFACTS.2.5` | `done` | Cold complete export recipe passes; actual remote upload remains .6. |
| 7 | `GENERATED-ARTIFACTS.2.6` | `pending` | Repair the response exceptions after the source-fingerprint gate migration. |
| 8 | `GENERATED-ARTIFACTS.4.1` | `pending` | Preserve canonical retrieval before history rewriting. |
| 9 | `GENERATED-ARTIFACTS.4` | `pending` | Inspect unpublished history and coordinate published rewrites. |
| 10 | `GENERATED-ARTIFACTS.6` | `pending` | Full verification after implementation, before publication. |
| 11 | `GENERATED-ARTIFACTS.5` | `done` | Due cleanup/policy review completed; no safe deletion candidates. |
| 12 | `GENERATED-ARTIFACTS.1.1` | `done` | Portable gate/scaffold and hook-helper control reach repaired. |
| 13 | `GENERATED-ARTIFACTS.1` | `done` | Local views untracked/regenerated; declared index safety enforced. |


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
