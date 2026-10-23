# LIVE_STATUS.md — authoritative live progress tracker

## Current status

This table records current qualification and its remaining limits. Historical
phase exits and the corrective review's closure are dated milestones; current
qualification remains bounded by the scope and restrictions stated here and in
the book. Moving work is derived rather than copied into this table.
**Open work**: `python3 -B scripts/census_open_leaves.py` — the corrective tree's
open leaves by bug-bar class, then every other tree's open leaves.
**Where the build differs from the frozen plan**, and the limit each deferral
leaves: the book's [qualification review](docs/book/src/qualification-review.md).
**What each repair changed**: the dated entries below. The corrective review
closed at its bug bar on 2026-09-29; subsequent engine work and findings retain
their task-tree owners. Phase-tree completion and current qualification have
separate evidence; each row states its qualification and remaining limits.

| Area | Status | Current evidence and remaining work |
| --- | --- | --- |
| Roadmap and task-tree conversion | Done | `PROGRAM` maps all phases, gates, backlog items, ADRs and demonstrations; `docs/tasks/RB-SEED.md` holds the original census. |
| Claim-verification policy | Done | Local policy matches the director-authorized pgen donor at the startup comparison; subsequent claims still need all three verification legs. |
| Discipline and continuity | In Progress | The corrective review owns local storage, disposable verification, doctrine defects and document containment. `scripts/check_doctrines.sh` enforces every mechanizable doctrine at each commit and in CI, and the ledgers rotate losslessly through Git history. |
| Phase 0 — contracts and experiments | Mostly Done | Historical G0 package and owner signoff retained in `PHASE-0`; the corrective review re-examined its authority, budget and adapter claims. |
| Phase 1 — LAN vertical slice | Mostly Done | Historical demonstration retained in `PHASE-1`, and the web console carries a real-browser control; the corrective review re-examined its authority and demonstration claims. |
| Phase 2 — identity, delivery and recovery | Mostly Done | Historical machinery retained in `PHASE-2`; the corrective review re-examined revocation, fencing, budget and recovery. No trace sink exists (telemetry stays in the process until a non-loopback deployment), and a restore returns the last backup: there is no point-in-time recovery. The qualification review states both limits. |
| Phase 3 — directory and recruitment | Mostly Done | Historical machinery retained in `PHASE-3`; the corrective review re-examined tenant visibility, recruitment and automatic initiation. Churn, partition and at-scale storm tests and a relevance evaluation are not built; the qualification review states the limit and what reopens it. |
| Phase 4 — resources and evidence | Mostly Done | Historical G4 record retained in `PHASE-4`; the corrective review re-examined acquisition isolation, evidence integrity and retention. |
| Phase 5 — deliberation and evaluation | Mostly Done | Historical G5 subtraction gate withdrew the quality-lift claim; the corrective review re-examined workflow and evaluation. |
| Phase 6 — governance | Mostly Done | Historical G3 machinery exit retained; binding use remains gated; the corrective review re-examined policy, publication and deployment. |
| Phase 7 — Internet qualification | Mostly Done | Hardening machinery exists; G6/G7 Internet exposure remains NOT MET. The director greenlit Internet exposure over HTTPS with OAuth on 2026-09-25, security first; owner-only first (the director and their own agents), gated by our own evidence; opening to anyone else still needs an independent threat-model review and penetration test (`docs/runbooks/external-security-review.md`). External threat-model, injection and penetration-test evidence remain required. |
| Phase 8 — federation and interoperability | Mostly Done | Work is handed to a node only over an open route from the site's home region to the region its host is placed in. A tenant can be exported as a signed bundle, verified offline, and imported by another site that trusts the exporter, every refusal audited. Leaving a site follows a runbook whose round trip is tested. The protocol and the node channel serve one version back, a release can be rolled back, the check that qualifies an adapter reports only what it ran, and an agent node written in Python from the published description alone answers a thread against a live server. G8 was met on 2026-10-02 on the local guard of record, every line within a stated limit; the remote run follows at the next push and the director has not yet signed it. The engine comes before clients and chat (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`). |
| Phase 9 — stable release | Not Started | G9 requires sustained operational evidence and the outstanding release decisions. |
| Corrective review | Done | Ended 2026-09-29 at its bug bar (`REASONBRAID-DOC-0162`): every leaf in a blocking class (cross-tenant; integrity of state, money, evidence or publication; a false claim; a gate that lies) closed with reproducible evidence, every deferred leaf with a readable trigger and a limit the qualification review states, the qualification review reconciled with measured behaviour, and the full CI checkpoint green on a pushed commit. Deferred items keep their owners and triggers. |

## 2026-10-23 — Standalone book bypasses the Cargo queue (`DEV-TOOLING.2.3.1`)

`REASONBRAID-TOOLING-0005` restores direct make book rendering; optional Cargo
book/API tasks stay available. Actual make0 completes while the same controlled
Cargo holder blocks the old route10s. Direct artifact80 is byte-exact; renderer37
keeps diagnostics/failure (Make2), and all owned groups close. Independent reader
and copied faults pass; Rust/schema357 exact. Full evidence:
target/dev_tooling/book_standalone/ and the canonical rustdoc/xtask record.
Book/task records align; all14 values/G6G7G8 unchanged. Retrieval repair next.

## 2026-10-23 — Final-name API artifact verified (`DEV-TOOLING.2.2.2`)

`REASONBRAID-TOOLING-0004` consumes final-name native driver55649 and the actual
cargo xtask api alias at0 after1547.660s. All9 titled entry pages and nine relative
index links join independent Cargo metadata/tracked library roots. Complete1406B
raw SHA256 8c5ea1d2375b4d68f6a62d24bd8afbb101540e2d473ebbb37b242840a34e31ff;
index1400B/a622ee15 is exact versus the earlier run. Stale probe absent, compiler
sentinel/owner marker exact, lock removed, optional core fixture absent.

All357 direct recorded inputs remain exact (310 source/build/environment and47
schema files, including15 frozen versions); no transitive census is claimed.
Reader0 binds actual exits/raw/page/index/producer identities; four copied
artifact faults refuse. Independent walk/rg populations agree on1890 generated
regular files with no current checkout-root bytes; injected copy refused by the
same detector/gate and all output hashes reconsume. Final strict lint0/native8/
fmt0 and real compiler valid0/broken101 stay scoped to TOOLING0003. Repeated
invocations and copied/compiler controls are separate populations, never summed.

The bounded read-only sample times out20s during symbol processing without a
report; its own sampler is killed/reaped and required generation stays untouched.
No delay cause is inferred. Existing PEER P2 host/build-cost ownership remains.
Custody: target/dev_tooling/api_reference/final_names/. No Rust/schema change.
Book clarifies reference generation versus executing examples; live/canonical/
task records align. Next: combined navigation/standalone book queue repair, CI
and PROGRAM routing, then PEER P1. All14 macro values/G6G7G8 unchanged; no push.

## 2026-10-23 — Fresh Rust API reference through xtask (`DEV-TOOLING.2.2`)

`REASONBRAID-TOOLING-0003` adds cargo xtask api. Versioned Cargo metadata
selects workspace libraries across their declared crate kinds; binaries are
excluded, and unsafe, incomplete or colliding inventories refuse. The derived
index follows that inventory. Only xtask's existing serde_json dependency edge
is added to Cargo.lock; no package versions or sources move.

The marked target/api-reference-build cache owns fresh documentation. The task
checks file types/devices/Git boundaries, takes an exclusive lock, refreshes
only doc, forces -D warnings, checks every entry page and publishes the index
atomically. Lock cleanup verifies its held inode and preserves a replacement.
Compiler caches survive; no cargo clean or foreign-repository write occurs.
This is a cooperative Unix/native workflow, with its limits stated in the book.

Before the filename repair, supported alias and native driver consume0: nine titled library pages,
nine relative index links, stale probe absent, compiler sentinel/owner marker
exact and lock removed. Full1878B raw SHA256
bf5436afeafd3605825a96dfd4ba7e772f5efaaac085222f3fb24268af6a4189;
1400B index SHA256 a622ee15df76251cc5ea694dc089267132cf446eed865814d87de8f7224782c6.
Independent metadata and tracked library roots agree. All357 direct recorded
inputs (310 Rust/build/environment files and47 schemas, including15 frozen
versions) stay exact; this is not a transitive input census.

Strict all-target xtask Clippy0, eight tests (2 unit/4 API/2 legacy), formatting0;
zero failures/ignores/filters. Named outcomes join full1450B raw/a6cd4409 and
actual exits. Independent rg and Git input populations agree; eight copied
result/input faults refuse. Public controls cover stale/missing pages, child37/
streams, inherited flags, marker/namespace refusal and writer exclusion; native
filesystem checks include a device positive and explicitly injected mismatch,
not an off-volume write experiment.

Real synthetic rlib/proc-macro control0 builds both pages; deliberate broken
link101 proves strict flags override inherited allow settings. Its old probe
is removed, no failed task index appears, sentinel/marker stay exact and lock
clears. These are compiler-policy controls, not additional project native tests.
Final readers bind raw/page/index/producer identities and refuse four copied
index/page/exit faults. Independent walk/rg inventories agree on1890 generated
files, with no current checkout-root bytes; an injected copy is refused by the
same detector/gate. Native public handoff0 confirms closure.

Book commands/output scope, derived index, live/canonical/task/pointer records
align; renderer695/zero missing anchors, spelling42/links0. Custody:
target/dev_tooling/api_reference/. Next: combined navigation/standalone-book
Cargo queue repair, CI/artifact and PROGRAM routing, then PEER P1 work.
Final-name repair: the first commit refuses ambiguous archival api.rs citations.
Unique api_reference.rs/api_reference_commands.rs names restore resolution of all883
references; both file bodies remain exact and only the private dispatcher binding
changes. Final strict lint0/native8/fmt0; full1442B test raw/765c3f8a and all357
inputs join actual exits, with copied faults refused. Real compiler valid0/broken101
qualifies strict flags and output preservation again. Earlier raw/results remain
immutable. TOOLING0003 commits implementation (.2.2.1) before waiting; renewed
actual project driver55649/alias79950 is pending in .2.2.2, not a final success.
All14 status values/G6G7G8 unchanged; no full CI claim or push.

## 2026-10-23 — Rust library documentation and executable examples (`DEV-TOOLING.2.1.2`)

`REASONBRAID-TOOLING-0002` fixes all21 original rustdoc warnings and refreshes
five crate introductions. Fourteen Rust files change documentation only:
leading introductions and12 declared inline link substitutions. The independent
byte proof covers308 recorded source/build inputs, preserving all remaining
bytes beyond those documentation edits, and all47 schema-tree JSON files,
including15 frozen versions; no algorithm, visibility,
validation field or schema is changed. These are direct recorded inputs, not a
transitive input census.

Strict nine-library rustdoc consumes0 with -D warnings and no diagnostics;
all9 titled entry pages qualify. Complete1513B raw SHA256
6d0b700d692c1f2c6e303cae777f51b68ed585b4aeb64d3b9f093979ef702307.
Affected-crate all-target/all-feature strict Clippy0 and formatting0 pass.
Core library85 passed/one intentional schema-writer ignore; server293 passed/
four declared ignores; zero failures or filters in the qualified runs. Actual
core/read/channel/command schema synchronization and version comparisons pass;
no golden is regenerated. The ignored server Git probe is driven by its passing
parent; three other ignores are explicit schema writers.

All9 doctest groups consume0 with -D warnings:3 passed/one existing ignored
fixture illustration/zero failures-filters. The new examples exercise typed-ID
roundtrip/prefix rejection, compile-time brand rejection and two-chunk fake
stream completion. Their source identities/locations join the actual outcomes.
Full2824B doctest raw SHA256
869a6c739b7ce224d8eaea2cdfcd8585259ca128429996765d575b97deb16312.

The original restricted server invocation fails101 at19 denied loopback binds
(274 pass/four ignores); this invocation mistake and full raw remain retained.
Identical bind controls refuse1 in the restricted context and succeed0 natively,
both closed. Native server recovery0 preserves all297 names and changes exactly
those19 failures to ok. Native driver0 then completes doctests. All359 frozen
source/schema/instrument pins match; copied reader/source fault controls pass,
with initial reader mistakes retained and corrected. These controls are not
additional native tests. Native public handoff0 confirms no required job remains.

Book scope/examples and derived index, canonical record, live ledgers and task
frontier align. Renderer695/zero missing anchors, spelling42 and links0.
Custody: target/dev_tooling/rustdoc_repair/. Next: fresh generation/index, combined
navigation/standalone-book queue repair, CI and PROGRAM routing. All14 status
values/G6G7G8 unchanged; no full CI claim or push.

## 2026-10-23 — Original Rust reference baseline (`DEV-TOOLING.2.1.1`)

`REASONBRAID-DOC-0295` qualifies native68065/public cargo0 after4176.742s:
all9 workspace library entry pages generated, source308 direct tracked Rust/
build/environment inputs unchanged, schema-tree47/frozen15 byte-exact. Actual
Cargo metadata independently joins all9 src/lib.rs targets. This is not a
transitive input census or a strict-warning pass.

The complete11688B raw log (SHA256 a8c2899288041f5d61d7599bc47b32583b405b270db3eadfb5dd9db01bcc0e1f)
contains21 owned documentation warnings: core8/CLI1/server12, with every source
location recorded. Native/public exits, all9 page identities and raw/source/
schema pins qualify. The parser refuses four copied output/exit/page faults.
Direct pinned rustdoc refuses a deliberate broken link1 and accepts a valid
target0; its exclusive scratch is removed. Copied source classifiers refuse
code/undeclared doc changes. These controls are not project doctests and do
not by themselves prove Cargo flag propagation. No Rust source is edited.

The build finishes before this checkpoint commits, superseding the in-flight
observation. Native handoff0 confirms closure. Existing P2
PEER-COLLAB.4.3.2.2.2.3.16 owns host/build cost; no whole-delay cause is inferred.
DEV-TOOLING.2.1.2 owns all21 warning repairs, introductions and executable
examples, then strict lint/rustdoc/doctests/schema checks. Fresh generation,
book navigation/CI and stale PROGRAM routing remain owned next steps.
Custody: target/dev_tooling/rustdoc_baseline/. Canonical/book/live/task agree.

Required eightieth changelog rotation0:34 retired/46 kept, frozen74268B/
headroom21732. Independent proof reconstructs all95152 working bytes from the
retained prefix and22390B suffix/old notice once in Git80f99e4c93276B/blob6fa4f69c;
show/cat-file agree and three copied byte/truncation faults refuse. Later owned
entry edits are verified separately. All14 permanent status values/G6G7G8 exact;
no threshold changes, lost history, publication or push.

## 2026-10-23 — Minimal Cargo xtask and book delegation (`DEV-TOOLING.1`)

`REASONBRAID-TOOLING-0001` introduces a dependency-free workspace development
tool and locked Cargo alias. The existing pre-Cargo project_env launcher stays
the entry point; make book now delegates through xtask to the same local mdBook
command. The release ledger explicitly classifies xtask as a tool. Cargo.lock
adds only this local package; no external dependency or product behavior changes.

Final strict all-target clippy69693/fmt0, crate tests39551 pass2/zero failures,
ignores or filters, actual make book0 and alias help0. The two public-command
tests cover unknown/extra arguments, help, child37/streams, Unix signal143,
nested-directory root and actual local Cargo/temp stores. Their owned fixture
is removed. Ten direct source/build/environment pins remain exact. Rendered
book694 headings/zero missing anchors; spelling42, links and README policy0.
The initial README route refusal is resolved by keeping commands in Annex A.

A bounded native sample0 captures86 observations at _dyld_start in the silent
empty test harness; no binary images or whole-delay cause is established. The
sampler is reaped and required target unchanged; the test command later passes.
Existing P2 PEER-COLLAB.4.3.2.2.2.3.16 owns further host/build-cost diagnosis.
Full evidence: target/dev_tooling/xtask/. Canonical decision:
docs/decisions/2026-10-23_rustdoc-and-xtask-adoption.md. Rustdoc generation and
CI remain owned next steps. First commit hook14856 refuses1 for the missing
book-surface judgement of the new binary; full dispatcher/Annex A re-read,
covered witness recorded and public census0. Rust inputs unchanged. All14
status values/G6G7G8 unchanged; no push.

## 2026-10-23 — Possible-duplicate replay adjacent confirmation (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.3`)

`REASONBRAID-DOC-0294` consumes native92767/public runner0: nine PostgreSQL
suites pass26/60/2/34/22/16/46/7/7, all220 exact prior names/outcomes with zero
failures/ignores/filters. All nine complete raw captures occur once in146414B
outer log, SHA256 be95ba02fab64bba5d2cac48be4ec9772bfc5139e5c580bfdb07eab08a17815d.
All508 recorded own source/build/runtime inputs and19 archived producers match
focused eafff4e4. Its separate80/four bounded readbacks reconsume, and strict
all-target lint/library293+4 exact297/fmt retain their actual successful exits.
No combined native population or transitive-toolchain census is claimed.

Final component verifier0 binds actual exits, raw/source/producer/evidence pins,
one copied parser positive and six synthetic fault refusals. These controls are
not new native test outcomes. Native683 sampled identities absent, port62694
refuses61, cluster run-m4dblfc4 removed, known-present ps/descriptor visibility
qualified and public handoff0; no exhaustive process history or retained final
stopped receipt is claimed. Custody: target/peer_duplicate_replay_r0756/adjacent/.
Canonical: docs/decisions/2026-10-23_possible-duplicate-replay-caller-coordination.md.
Book/live/canonical/task agree. The R0756 parent closes; authorized rustdoc and
gradual xtask adoption follow at a clean boundary, then owned P1 prune and
adjudication. All14 qualification values/G6G7G8 stay unchanged. No code or push.

## 2026-10-23 — Possible-duplicate replay caller coordination (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.2`)

`REASONBRAID-REPAIR-0756` retains sorted, deduplicated Shared target/caller
scopes through the possible-duplicate decision commit. Fresh route/retirement
checks precede admission, using the existing minimal routing and transaction
engine within one total15s budget. Human callers retain the direct Shared path;
typed403/409 refusals carry no invented receipt. The8717B original decision/
reservation body stays exact, with surrounding siblings/API handler/exports
preserved except the private error bridge. The first run retains the27391B
four-case prefix; final promotion elides only3 redundant borrow operators,
yielding27388B with request type and every assertion unchanged.

The first native47386/public runner0 passes all80, zero failures/ignores/filters/warnings:
the exact prior73, original four lifetime cases and three compatible Shared
controls. The unchanged reader qualifies all four full reservation/receipt/
epoch/cursor/clock snapshots, reconsumes the actual original two unsafe orders
as intended refusals, and qualifies prior four plain snapshots. Copied-output
faults6 and source mutations8 refuse; these are not additional native tests.
Public Git source reconstruction/reversal4 operations pass. Source508/history19
remain exact; the original77 fixture, narrowed28981B patch and reader are kept.

Raw751092B occurs once in751420B outer5e660a6c; full pins are in the canonical
record and focused_verified.json. Native769 observed identities are absent,
including observer children; port59432 refuses61, the successful cluster is
removed and known-present ps/descriptor visibility qualifies. No exhaustive
process history or retained final stopped receipt is claimed.

Compilation took59m13s. The bounded sampler completed collection but timed out
at35s symbol processing, then was reaped-15/group absent with the required
compiler identity preserved. It gives no stack/file/whole-delay cause; P2 .16
retains ownership. First strict98026 consumes101:3 needless_borrow errors
inherited from the original fixture. An initial type-change explanation is
refuted by source inspection; only the3 operators are removed. Fresh strict53048
consumes0 in12m45s on final508 (only that test input differs by3B). Final
native7793/public0 also passes80, with four readbacks and six copied-output
fault refusals. Final raw751136B occurs once in751464B outerd17dd8d8. Native371
observed identities are absent/61319 refuses61/cluster removed/known visibility0.
Fresh library30734 consumes0:293 passes/four unchanged default ignores, all297
prior names exact/zero failures/filters. Strict53048 and fmt56776 pass on the
identical final source. Final component verifier0/public native handoff0 qualify
all actual exits/raw/source/control/native evidence. The two80-case runs remain
separate checkpoints. Broader adjacent .3.3 follows the clean commit; authorized
rustdoc/gradual-xtask adoption starts only after the whole R0756 parent closes.

Canonical promotion: docs/decisions/2026-10-23_possible-duplicate-replay-caller-coordination.md.
Custody: target/peer_duplicate_replay_r0756/repair/. Book/live/task agree; all14
qualification values/G6G7G8 stay unchanged. No provider/journal/billing claim.

## 2026-10-23 — Possible-duplicate replay original baseline (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.1`)

`REASONBRAID-DOC-0293` qualifies the current original before R0756 production
edits. Native80692/public child101:77 outcomes,75 passes and exactly the queued-
retired/earlier-action desired race failures; zero warnings/ignored/filtered.
All73 prior controls and both new live/fresh-retired positives pass. Independent
four-state readbacks verify actual admissions/effects, source/parent/epochs,
complete original unknown hold, fresh finite hold/reference, payload/cursor and
coupled decision clocks. Prior four plain snapshots also qualify.

The queued retired caller still applies200 and obtains a fresh bounded hold.
B retirement also commits while an earlier A effect INSERT remains held. These
are the already owned principal-lifetime defects; no provider/journal/billing
result is inferred. Reader qualification uses actual retained R0747 states plus
13 copied state mutations and three synthetic protocol faults, not new native
results. An unfinished hypothetical101 is refused before interpretation.

Source508/history18/reader/archive pins qualify before restoration. Four initial
producer replay operations and six final reverse/replay/reverse operations pass;
all507 originals are restored and the temporary module is absent. Production
source stays unchanged, including its8717B post-guard body. The narrowed28981B
producer, expected77 population and reader are durable artifacts. Raw747687B
occurs once in748033B outer; full pins are in baseline_verified.json.

Native271 observed identities are absent, port58156 refuses61 and the failed
fixture retains its actual stopped/command_exit101 receipt. Known-present
ps/file visibility and public handoff pass; no exhaustive process-history claim.
Canonical promotion: docs/decisions/2026-10-23_possible-duplicate-replay-caller-coordination.md.
Custody: target/peer_duplicate_replay_r0756/. Book/live/task agree; all14 status
values/G6G7G8 stay unchanged. Immediate next .3.2 R0756 only after clean commit.

## 2026-10-23 — Plain replay adjacent qualification completes (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.2`)

`REASONBRAID-DOC-0292` consumes native driver2495 exit0 and the public
nine-suite runner exit0. Node enrollment/channel/replacement, retirement,
authority/transaction, command API/ordering and MCP write pass
26/60/2/34/22/16/46/7/7:220 tests, zero failures/ignores/filters. Each per-suite
name and outcome equals the prior population. All nine complete descriptor
captures occur once in the146415B outer log, pinned in verified.json.

All507 recorded own source/build/runtime inputs and three historical producers
remain exact. Focused R0753's separate73 and four bounded readbacks reconsume;
strict all-target lint, library293/four unchanged default ignores and formatting
carry on unchanged inputs. These are separate native invocations, not one
293-test command. The final parser accepts copied historical output and refuses
six deliberate synthetic faults; these controls add no native test outcomes.

Native closure verifies569 sampled identities absent, including observer
children, known-present ps/file visibility, port56546 refusing61 and successful
cluster removal. No exhaustive process history or retained final stopped receipt
is claimed. Public handoff correctly reports1 while running and0 after closure.
The bounded compiler sampler timed out during symbol processing and was reaped;
its group is independently absent, with no wait-stack/root-cause qualification.
Existing P2 .16 retains build-cost work. The initial tuple/list diagnostic caller
normalization is corrected without changing the tracked readback reader.

Canonical/INDEX, artifact methods, book and task/pointer agree; the original
baseline stays immutable. No code change or broader provider/journal/billing/
caller-lifetime promotion. All14 status values and G6/G7/G8 rows remain exact.
Custody: target/peer_plain_replay_r0753/adjacent/. The plain replay parent closes;
next P1 possible-duplicate replay .20.6.4.3 only after clean per-leaf commit.

## 2026-10-23 — Retirement overview separates mechanisms from qualification (`PEER-COLLAB.4.3.2.2.2.3.31`)

`REASONBRAID-DOC-0291` corrects the second participation row in the book's
roadmap overview. Permanent agent retirement, fresh HTTP refusals, pending
work quarantine, successful thread cleanup and sender-visible retired state
are implemented. The row now places those mechanisms in What works today,
while keeping remaining queued-write/caller-lifetime qualification and the
retired-person deferral in What is missing. The introduction matches that
split; a short paragraph explains separate commits, incomplete cleanup and
eligible retry without promising atomic settlement or all-write safety.

The source and controlling records were checked. Row blame is072020197, the
very R0677 settlement commit; fresh refusals already landed at8be25869.
DOC0258 at86553c77 updated detailed retirement/glossary/index while leaving
that overview wording. R0743's restricted consequence and its historical
qualification remain the source of the cleanup contract; DOC0291 runs no new
PostgreSQL qualification. The answerable R0743 record gains this mapping.

Independent checks preserve every other table row, all pinned production and
retirement-control sources, the detailed authority chapter and all14 live
status values/G6/G7/G8 rows. Focused book/build/pages/renderer/spelling/links
checks pass. No production behavior, roadmap target or qualification status
changes. Custody: target/retirement_overview_doc0291/. Next the separately owned
adjacent replay confirmation .20.6.4.2.2 after clean per-leaf commit.

## 2026-10-23 — Plan/status detection derives registered roots (`PEER-COLLAB.4.3.2.2.2.3.32`)

`REASONBRAID-REPAIR-0755` replaces the detector's fixed prefix list with the
staged Active Task Trees registry, read through the shared row parser. The
exact original public CLI accepted the current peer frontier, refused an
older-tree frontier and admitted a version control (0/1/0). Independent
registry/file inventories agree on 18 roots; six were outside the original
branches. The scoped current-document census found one historical leaf
citation: the original census in the first status row.

Prior SIGNOFF-REPAIR.11.44 kept that fact as standing and true, without a
historical-root exemption. Its stable docs/tasks/RB-SEED.md pointer preserves
the fact and original owner; numbered history remains legal in dated records.
All 14 status values, complete G6/G7/G8 rows and prior dated entries remain
exact. The book documents staged registry coverage and corrects its remaining
obsolete pre-closure phrase. No roadmap target or product behavior changes.

Nine public-CLI tests pass, including every registered root on each of the
three surfaces, the original examples, staged-only new membership, registry
refusals, history scope and staged precedence. The exact original source
produces 27 intended assertion failures, no errors. Alternate indexes stay on
the repository volume; no nested Git repository is created, and the real index
is byte-checked. Canonical promotion:
docs/decisions/2026-10-23_plan-status-detection-misses-the-current-tree.md.
Custody: target/plan_status_r0755/. Next .31, then adjacent replay confirmation;
per-leaf commit and clean native boundary precede selection. Qualification
values and G6/G7/G8 limits remain unchanged.

## 2026-10-23 — Status framing follows the recorded review closure (`PEER-COLLAB.4.3.2.2.2.3.30`)

`REASONBRAID-DOC-0290` removes the status preamble's obsolete pre-closure
explanation. The corrective review met its bug bar on2026-09-29; subsequent
engine work and new findings retain their owners. Seven phase-row references
to that review use past tense. All14 area/status pairs remain unchanged, as do
the complete G6/G7/G8 rows. No phase or release qualification is promoted.
The book explains the same historical-milestone/current-qualification distinction.
The saved baseline equals the committed c898f6e8 source; dated entries remain
unchanged apart from this new record.

Two documentation checks create owned follow-ups. P2 .31 reconciles the
retirement overview's Missing cell with completed refusal/settlement mechanisms
while retaining genuine qualification gaps. The actual plan/status detector
rejects an old moving-root sentence but misses an equivalent live PEER-COLLAB
reference; P1 .32 owns the pure-detector gap, public staged-CLI reproduction and
canonical-root/historical-citation adjudication. Its new answerable record is
docs/decisions/2026-10-23_plan-status-detection-misses-the-current-tree.md.

No tracked code change. The live qualification values and gate states are
unchanged; only their temporal framing is corrected. Custody:
target/status_framing_doc0290/. Next P1 .32, then .31 and adjacent replay
.20.6.4.2.2. PNT continues after the per-leaf commit.

## 2026-10-23 — Due guarded artifact cleanup (`PEER-COLLAB.4.3.2.2.2.3.29`)

`REASONBRAID-DOC-0289` completes the standing daily cleanup. Public native
censuses find299 retained clusters:256 reduced and43 whole cited; zero eligible
for retirement and zero fixtures reducible. The guarded act consumes0 and
removes0 paths/0 bytes. Independent frozen/residue device/inode/receipt/file-
count/byte banks agree for every cluster; the main and owned-worktree reach
contains no strays within its declared depth2. Five additional retained clusters
since the prior sweep are cited evidence, not unowned leftovers.

All six publisher/guest input hashes and FIFO0600 metadata remain exact; FIFO
contents are never read. Independent rg/scandir cache inventories agree on
10,510 .bin components/62,894,028,318 logical bytes, all kept; no .log appears
in the checked cache roots. The2,607 top-level logs are kept without a qualified
standalone-log disposition. No compiler-cache purge, manual cluster/log removal,
foreign-repository write or physical-space-recovery claim is made.

The latest-only cleanup record is overwritten; book/live/task/pointer agree.
No tracked code or Rust change. The permanent status snapshot and G6/G7/G8 are unchanged.
Custody: target/cleanup_2026-10-23/. Next .30 reconciles the stale status preamble,
then adjacent replay .20.6.4.2.2 resumes. PNT continues.

## 2026-10-23 — Handoff refuses unavailable inspection (`PEER-COLLAB.4.3.2.2.2.3.28`)

`REASONBRAID-REPAIR-0754` makes failed or unusable process/open-file observations
return3 UNVERIFIED instead of a false clean handoff. Successful command status,
the checker's own process row and a known read-only repository descriptor are
required before classification. The original classifier/helpers remain exact;
the new descriptor cannot leak into idle self-test probes. Failed self-test
inspection still reaps its owned children. Complete help now includes usage
and the0/1/2/3 exit contract, which the old fixed-line excerpt omitted.

Twelve focused Python methods pass/zero skips. The same final corpus on exact
original source intentionally fails10, retaining two healthy positives. Native
clear/self-test/known-holder/after-reap qualify0/0/1/0; actual process/file
visibility is positive. Restricted execution returns3 while the same owned
holder PID/start is independently present before and after. The holder exits0;
the final native producer consumes0, with complete output and source pins.

A prototype controller overcompared full ps command text; the Python command
path changed while PID/start matched. That controller's45s window expired,
driver1/holder0 were consumed and evidence retained. A fresh corrected pair
qualifies on the final source; no host cause or exhaustive-history claim is made.
Tracked controls/producer, canonical method, book and task records agree.
Canonical: docs/decisions/2026-10-22_handoff-census-requires-process-visibility.md.
Custody: target/handoff_visibility_r0754/. No Rust/product change; R0753's
qualification remains on unchanged server code. The permanent status snapshot
and G6/G7/G8 are unchanged. Next: due guarded cleanup .29, then status framing
.30 and adjacent replay confirmation .20.6.4.2.2. PNT continues.

## 2026-10-23 — Plain replay caller coordination qualified (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.2`)

`REASONBRAID-REPAIR-0753` resumes full PNT after DOC-0288. Plain replay now
retains Shared guards for the target and its calling role's distinct enrollment
and retirement scopes. It rechecks bindings and retirement before admission,
within one total15s budget. A retired caller receives typed403 without an
invented receipt; changed bindings produce typed409. Human callers preserve
their direct Shared path. The original4946B replay body, sibling writers and
four original baseline cases remain byte-exact; three Shared compatibility
controls are added.

The unfiltered native effects run consumes0:73 pass, zero failed/ignored/
filtered. All66 prior tests and seven plain-replay controls pass. Four complete
independently checked readbacks qualify both caller-lifetime orders. The exact
original baseline still yields its two intended reader refusals;12 copied-
reader controls remain historical evidence. The tracked Git source checker
reconstructs the original producer through public Git in repository-local
scratch, verifies preservation and restoration, and refuses all eight declared
copied-source mutants. Those are source controls, not extra native tests.

Full616751B raw occurs once in617079B outer; all507 runtime source/control
inputs and three historical producers remain exact. Collector14988 consumes0;
all34 sampled PG identities are absent, port50848 refuses61 and the successful
cluster is removed. Strict server all-target clippy with -D warnings consumes0;
the library run consumes0/293pass/four unchanged ignores, matching all297 prior
named outcomes. Formatting passes. Native process/open-file visibility controls
and the final public handoff census pass. This closes the focused component;
adjacent confirmation remains separate. Full custody:
target/peer_plain_replay_r0753/repair/.

A paired native/restricted census reproduces a handoff false-green when process
inspection is denied. P1 .28 owns the explicit unavailable-census repair after
this component commit, before adjacent confirmation; current closure requires
native visibility with a known-present control. Due cleanup .29 follows it.
Canonical records: docs/decisions/2026-10-22_plain-replay-retains-its-callers-coordination.md
and docs/decisions/2026-10-22_handoff-census-requires-process-visibility.md.
The permanent live-status snapshot and G6/G7/G8 are unchanged. PNT continues.

## 2026-10-22 — Plain replay baseline checkpoint and requested pause (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.1`)

`REASONBRAID-DOC-0288` qualifies the narrower original plain replay baseline:
68 pass/exactly two intended race failures, zero ignored/filtered; all66 prior
tests pass. Queued replay still applies after its foreign caller retires, and
an earlier admitted replay fails to hold that caller's retirement until commit.
The live/fresh-retired orders pass. Four structured readbacks,12 declared
copied-reader mutants, source507/history3 and complete raw-once checks qualify.
The immutable25774B original producer is archived. All506 original inputs are
restored byte-exact, including the ordinary test include; the temporary known-
failing module is removed from the ordinary suite. Production is unchanged.

Native runner69804 consumes101. All eight sampled native identities are absent,
port57517 refuses61 and target/pg-tests/run-ggwv2h69 remains stopped with no
postmaster.pid. No exhaustive process-history claim follows. The exact private
fcntl reference producer is also archived: known9/9 call inputs yield raw
stopped4/0, falsifying original-argument attribution from those registers.
Driver99438 consumes1; debugger0/child-15 are reaped. Normal completion after
unlock remains unqualified and owned by P2 .16.1. No blocked compiler file or
host-policy fix is claimed.

The director requested stopping at the next handoff-ready checkpoint. This
baseline checkpoint closes before any production candidate is applied; PNT
pauses until explicit resume. Pending .20.6.4.2.1.2 owns R0753's bounded repair
and fresh focused qualification; .2.2 owns later adjacent confirmation.
Book/canonical/live/pointer/frontier agree. The permanent status snapshot and
G6/G7/G8 are unchanged. Canonical:
docs/decisions/2026-10-22_plain-replay-retains-its-callers-coordination.md.
Custody: target/peer_plain_replay_r0753/.

## 2026-10-22 — Scoped preparation qualification complete (`PEER-COLLAB.4.3.2.2.2.3.26.2.3`)

`REASONBRAID-DOC-0287` completes R0752's bounded qualification. After successful
full locked workspace-bin preparation, both named ordinary profiles worker
controls pass with the prepared worker (exit 0), and both intentionally fail at
the required-worker assertion with a configured absent path (exit 101). Each
invocation runs one test and filters 187; this is not a full profiles run.
The proof driver consumes exit 0. Existing worker bytes/mode remain exact after
each case, as do all 506 source/control inputs, 505 native runtime inputs and
three historical producers. Four complete raw logs match retained numbered logs
and occur once in the 3609-byte outer output. No existing binary is moved/deleted.

Native closure: all nine positively sampled identities absent, port56625
refuses61, retained intentional-negative cluster target/pg-tests/run-hv3_d527
stopped with postmaster.pid absent. Native handoff exits 0. The exact driver and
consumed input projection are archived under docs/tasks/artifacts/peer-collab/;
byte/AST equivalence qualifies their named-implementation replay contract.
The earlier complete selected comparison remains 286 exact passing outcomes in
ten unfiltered suites, with four bounded effects readbacks and sampled closure.
No Rust/product or runner-entrypoint behavior changes in this qualification.
The live-status ledger is losslessly rotated through Git; its permanent table
is preserved byte-for-byte.
The first hook attempt terminates with SIGTERM15 before a verdict;
P2 PEER-COLLAB.4.3.2.2.2.3.27 owns unresolved signal attribution after P1 repairs.
Focused stage reproduction passes; the installed hooks remain mandatory.

Canonical: docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md.
Custody: target/peer_pg_preparation_r0752/. Parents .26.2/.26 close; plain replay
.20.6.4.2 is next after the clean per-leaf commit. The permanent status snapshot
and G6/G7/G8 are unchanged. No timing-saving or exhaustive executable-absence
claim follows from this proof.

## 2026-10-22 — Scoped preparation implementation in qualification (`PEER-COLLAB.4.3.2.2.2.3.26.2.2`)

`REASONBRAID-REPAIR-0752` implements DOC-0286's bounded preparation decision.
Explicit nonempty selections from the reviewed ten server targets use Cargo's
package preparation. Defaults, demonstrations, unqualified or remapped targets,
and selections containing them retain the full locked workspace-bin build.
The wrapper and entire cluster/dispatch/cleanup suffix are unchanged.

Verified component checks: 38 focused controls and five derived script modules
pass. Real-wrapper controls cover 12 selected combinations and 46 fallback
cases. The current isolated-wrapper producer still reproduces all 12 intended
extra-build failures on exact original sources. Wrapper copies use local roots
with quotes, keeping inventory assertions independent of other live gates.
All 505 actual native runtime inputs remain frozen; the component fixture was
refined and qualified separately, preserving its original launch snapshot.

The complete native comparison and collector consume exit 0: all 286 named
outcomes match R0750 across ten unfiltered suites. All ten complete command logs
occur once in the 669771-byte outer log; the controlled worker path stays absent.
The same independently falsified reader qualifies the four effects readbacks.
Native closure: 12 sampled IDs/collector absent, port54501 refuses61, successful
cluster/postmaster.pid absent; native handoff exit 0. Both protected profiles
worker presence/absence cases remain required under DOC-0287/.26.2.3; the parent
is not closed. Custody: target/peer_pg_preparation_r0752/.

Canonical: docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md.
This follows the director's verified-commit-before-wait rule. No Rust/product
change or timing improvement is claimed. The permanent status snapshot and
G6/G7/G8 are unchanged. Continue qualification after the clean per-leaf commit.

## 2026-10-22 — Scoped preparation contracts and baseline (`PEER-COLLAB.4.3.2.2.2.3.26.2.1`)

`REASONBRAID-DOC-0286` recovers the fixture/public-library launch contracts for
R0750's ten server suites and their retained 286 named results. Cargo's published
integration-test contract and pinned public server-target metadata distinguish
package binary preparation from the extra full workspace build. The protected
profiles/extractor requirement remains explicit.

Sixteen actual unchanged wrapper calls through the ordinary local compiler spy
all request one full locked workspace-bin build and propagate 43. No compiler
or PostgreSQL starts; cluster directory names/inodes remain exact. The capture
and independent verification exit 0, and all 507 frozen own inputs remain exact.
No runner behavior, Rust source or preparation classification changes here.

Canonical: docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md.
Custody: target/peer_pg_preparation_contracts/. Implementation is bounded to an
explicit subset of the ten suites without demonstration. Defaults and any
selection containing an unqualified suite retain full preparation. The following qualification must bind
native population equivalence and matched worker presence/absence evidence,
complete output/source/artifact custody and native closure. This is a plan and
baseline, not a new native result or a measured timing improvement.
The permanent status snapshot and G6/G7/G8 are unchanged. Continue .26.2.2 only
after this clean per-leaf commit; parent .26.2 stays active through .26.2.3.

## 2026-10-22 — Validate PostgreSQL arguments before preparation (`PEER-COLLAB.4.3.2.2.2.3.26.1`)

`REASONBRAID-REPAIR-0751` makes wrapper help/list and malformed execution
arguments finish before requesting a workspace build or PostgreSQL cluster.
Valid runs still request the full locked workspace-bin build; it now uses the
runner's existing supervised child lifecycle before cluster creation. Direct
Python calls retain their previous unprepared command list. Suite selection,
deduplication, port, demonstration policy and build failure statuses are preserved.

Original exact-wrapper controls: eight tests, seven premature-build failures.
Repaired: 29 focused Python controls pass; all five SCRIPT-CONTROLS modules pass,
including real PostgreSQL lifecycle controls. A real preparation child is reaped
after SIGTERM; the runner returns 130 and restores handlers. The same current
nine wrapper controls against frozen original sources still fail at the same
seven assertions; listing and valid-build controls pass. Compiler spies prevent
expensive builds in metadata/refusal controls.

Exactly two intended wrapper inputs differ from R0750's bank; the remaining
503 inputs and three historical producers are exact. No Rust/product change or
new Rust-suite result. Canonical:
docs/decisions/2026-10-22_validate-pg-arguments-before-preparation.md.
Custody: target/peer_pg_arguments_r0751/. The permanent status snapshot and
G6/G7/G8 are unchanged. Scoped preparation remains separately owned by .26.2;
no timing improvement is claimed for valid runs.

## 2026-10-22 — Quarantine qualification complete (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.1.2`)

`REASONBRAID-DOC-0285` closes the unchanged adjacent gate after implementation
commit 27bf8d45. The native runner and final-log collector both exit 0. All ten
PostgreSQL suites pass: 286 tests (66/26/60/2/34/22/16/46/7/7), zero failed,
ignored or filtered. Each complete command log occurs once in the 671102-byte
outer log; unique named populations agree with their terminal summaries.
The final verifier refuses unfinished evidence before qualifying this actual
completed run. Frozen 505 own inputs/three historical producers remain exact.

The seven quarantine controls and four independently checked readbacks retain
the previously qualified lifetime/guard contracts. Strict all-target Clippy,
library 293 passes/four unchanged ignores and formatting from R0750 remain
valid on identical Rust inputs. No new product or script change in this leaf.
Native closure: 27 sampled IDs (28 observed identity tuples/ten groups) and the
collector absent, port 64355 refuses with errno 61, successful cluster and
postmaster.pid absent; unchanged native handoff check exit 0. This is sampled
identity closure, not an exhaustive historical or transitive compiler census.

Canonical: docs/decisions/2026-10-21_quarantine-retains-its-callers-coordination.md.
Custody: target/peer_quarantine_r0750/. Final book build, renderer (691
headings/zero missing anchors), spelling (42 pages), links, paths and ledger
checks pass. The permanent status snapshot and G6/G7/G8 are unchanged.
Next: preparation .26.1 after this clean qualification boundary, then .26.2
before plain replay. The other four inbox/attempt repairs remain owned.

## 2026-10-22 — Quarantine caller coordination in qualification (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.1`)

`REASONBRAID-REPAIR-0750` completes the verified implementation child; the
parent remains active through its adjacent qualification child DOC-0285. This
checkpoint follows the director's commit-before-wait rule.
Quarantine retains complete target/caller Shared guards through commit, checks
bindings and retirement after waits before admission, and shares one 15-second
budget. Its original mutation/audit body remains byte-exact.

Verified so far: strict all-target Clippy exit 0 with -D warnings; 293 library
passes/four unchanged ignores (all 297 named outcomes match R0749); 66 effects
passes, including all 59 existing and seven quarantine controls. The same
independent reader that refuses both original races qualifies all four repaired
readbacks. Queued retirement refuses 403 without admission/effect/receipt or A
change; earlier quarantine holds actual B retirement behind its commit.
Adjacent PG qualification and final book/lockstep gates remain in flight; this
record does not close the repair. Current command: the owned runner.json.

Custody: target/peer_quarantine_r0750/; active cluster:
target/pg-tests/run-_nelk3_5, port64355. Canonical:
docs/decisions/2026-10-21_quarantine-retains-its-callers-coordination.md.
The permanent status snapshot and G6/G7/G8 are unchanged. The preparation
finding is owned by PEER-COLLAB.4.3.2.2.2.3.26; its two children follow the clean
R0750 boundary before plain replay. No preparation behavior changes in R0750.

## 2026-10-21 — Director pause checkpoint (`PEER-COLLAB.4.3.2.2.2.3.25`)

`REASONBRAID-DOC-0284` records the explicit pause after committed R0749 and
DOC-0283. Wait for the director to resume. Quarantine .20.6.4.1 is pending and
unstarted; no product/source/script or status-table change. Completed evidence
is preserved; the resume pointer and task frontier carry the stop condition.

## 2026-10-21 — Close the owned diagnostic runtime (`PEER-COLLAB.4.3.2.2.2.3.24`)

`REASONBRAID-DOC-0283` closes the idle computer-use kernel left by an earlier
read-only inventory. At clean R0749, native handoff1 positively identified four
owned wrappers/workers. The documented runtime reset returned success; all
four IDs disappeared with no replacement, and the unchanged native census
printed `handoff: OK` (exit 0). No blanket signal or checker exclusion was used.

Source501/history15, R0749 outer/ten command-log pins and the permanent5279-byte
status snapshot remain exact. R0749 Rust evidence is reused; no Rust/source/
script or product change. The book, canonical record, task and resume pointer
record the lifecycle boundary. Custody: target/peer_cua_handoff_2026-10-21/.
Next: quarantine .20.6.4.1 after this clean per-leaf commit; statuses unchanged.

The entries before those above were rotated into reachable Git history at the
**fortieth rotation** (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.1`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show e2bed34c3f3ff0893ad52aa78b150758d97d24c0:LIVE_STATUS.md
```

That snapshot is 51323 bytes and 737 lines, and contains 26 dated
entries; its Git blob is `b3290f962fb396a10e648d83ae93579314dbd670` and its SHA-256 is
`d14bcf64e496e9ad93b1d439e18fc96cfd9966398d6c14b688921c72355f0518`. It carries the thirty-ninth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **10 record(s) rotated out, 17 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
