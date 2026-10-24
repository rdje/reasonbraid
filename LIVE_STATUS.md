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

## 2026-10-24 — Prune caller coordination (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.2`)

R0757 retains Shared guards for the target and each distinct acting-role
identity/retirement scope, rechecks route and liveness after waits before
admission, and shares one15-second budget across routing and the final write.
Private typed refusals map retired callers to403 and changed bindings to409
without a fabricated receipt. Original7653B admission/deletion/count/audit body,
HTTP handler, sibling writers and exact24646B four-case baseline remain intact.

Actual public native87 passes/zero warnings/ignores/filters, all80 prior names
unchanged. Four complete lifetime and three Shared observations independently
qualify queued refusal, earlier-action fencing, compatible Human/same-tenant/
foreign-role guards, quarantine retention and clock/receipt/effect coupling.
The same reader still rejects both exact original unsafe states. Ten copied
Shared state/three framing/five completion faults refuse. Full870063B command
occurs once in870391B outer; native546 sampled identities absent/port53717
refuses61/successful fixture removed. Frozen519 runtime/history19 remain exact.
Strict server all-target Clippy passes with -D warnings; library regression
passes293 with the same four default ignores and all297 prior named outcomes
exact. Workspace formatting passes. Final signoff independently joins actual
consumed exits, complete raw/source/observer pins and native closure.

The initial Shared reader misses the Human JSON emitted on the harness's test
line and qualification refuses1. Only record framing changes; all state checks
stay exact. Native bank/v1 observer retained, separate qualified-observer bank
changes one reader pin. Real prefix/unprefix copies agree and bad framing
refuses; no Rust rerun or native result is inferred from observer controls.
The source proof refuses eight copied faults and four public replay operations
pass. Early source-directory/new-archive census diagnostics remain preserved.

Book retention summary now names three existing classes and receipt fields;
41d9f2fd's two-class sentence survived b01d3b9b's third-class addition. No
retention behavior changes here. Canonical method/results and durable replay:
docs/decisions/2026-10-24_prune-caller-coordination.md and
docs/tasks/artifacts/peer-collab/prune-repair.md. Adjacent confirmation and
separate range validation remain owned before prune-parent closure. No provider,
node-journal, billing, schema, dependency or macro qualification change.

## 2026-10-24 — Guarded daily cleanup (`PEER-COLLAB.4.3.2.2.2.3.33`)

`REASONBRAID-DOC-0300` completes overdue guarded daily maintenance at the
clean prune checkpoint. Public dry/fixture censuses and the independent freeze
qualify301 retained clusters:256 reduced/45 whole cited. Only the two known
cited duplicate-replay/prune baselines were added since the prior299; none is
missing. The public guarded sweep removes0 paths/0 bytes; independent residue
preserves every directory/receipt/count/byte bank, six input hashes and FIFO0600
device/inode/mode without reading its contents. Five copied faults refuse.

Independent rg/scandir populations agree across declared main/owned-worktree
release/incremental/deps roots:10756 .bin components/63827583997 logical bytes,
zero cache-root logs. All compiler data and2608 top-level logs are kept without
an independently qualified deletion disposition. Declared depth2 stray census
is empty. No cargo clean, manual cache/log/cluster deletion or foreign write.

Latest-only docs/ARTIFACT_CLEANUP.md now records 2026-10-24T11:22:33+02:00; book/live/
task/pointer align. Read-only observers and verifier are tracked under the
cleanup_2026_10_24 artifact directory, raw/banks under target/cleanup_2026-10-24/.
Existing cleanup contract/guards and all14 macro qualification rows stay unchanged.
Required DEV_NOTES containment is lossless through named Git history; its
initial runway/hook refusal and independently verified retry are recorded in the leaf.
Prune caller repair resumes after the per-leaf commit and clean native boundary.

## 2026-10-24 — Current-original prune checkpoint (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.1`)

`REASONBRAID-DOC-0299` qualifies the unchanged prune writer at Git7ed2424c.
The public/native baseline consumes101:82 pass/exact two desired race failures,
all80 prior names pass, zero warnings/ignores/filters. Four independent full
state readbacks confirm the live/fresh positives and exact unsafe queued/earlier
orders. This is an original-defect checkpoint, not the repair.

Only four prune cases are specialized from immutable R0747; seventeen common
helpers stay exact. Formatted module24646B and narrow26036B patch qualify through
public proof-copy replay. Original518/current candidate519 direct/runtime inputs
and19 prior producers are pinned; all518 originals are restored after six public
restore/reapply/restore operations. Twelve state/six synthetic protocol/five
completion faults refuse, and a pending actual result refuses2. Complete raw
852837B occurs once in853183B outer output. Native733 sampled identities absent,
port64482 refuses61, stopped failed fixture retained at run-wmmutn2_.

The book corrects stale quarantine retention/acknowledgement text and links
current per-verb qualification. A separate large-window source/contract risk
owns HTTP/range validation before prune-parent closure; no HTTP consequence is
inferred from the public dependency contract. Git-based replay removes earlier
ignored-bank discovery prerequisites while preserving the exact executed setup.
Custody: target/peer_prune_r0757/; tracked instruments and canonical record
preserve method/scope. No product code/pin/schema or macro qualification change.
Daily cleanup is overdue and runs at the clean boundary before caller repair.

## 2026-10-24 — Canonical programme routing (`DEV-TOOLING.4`)

`REASONBRAID-DOC-0298` removes PROGRAM's copied execution tree/frontier and
historical pause condition from current routing. PROGRAM and its index row now
send execution through MEMORY.md and the owning task-tree frontier; current
qualification routes to LIVE_STATUS.md. Annex A explains those same authorities.
The phase table, gates, backlog/ADR/demo maps and previous synchronization
history stay byte-exact. Git97fe885c (2026-09-11) and b58c646f (2026-09-09)
establish the old pause/index origins; no past authorization is rewritten.

Book/pages/renderer697/zero missing anchors/spelling42/source links and frontier
check pass. Existing pointer and map authorities are unchanged; this routine
routing repair adds no new policy, product behavior or macro qualification.
After the per-leaf commit/clean native boundary, resume owned PEER P1 prune and
adjudication. Later xtask migrations remain scheduled after that work.
Evidence: target/dev_tooling/program_routing/; comparison scope and Git sources
are recorded in DEV-TOOLING.4. All14 permanent status rows remain exact.

## 2026-10-24 — Documentation CI and gradual migration ownership (`DEV-TOOLING.3`)

`REASONBRAID-TOOLING-0014` changes the existing book CI job to run the
qualified combined cargo xtask docs command, retaining ci_env --rust and pinned
local mdBook0.5.4. Local Cargo/bin is added to PATH; a90-minute job budget covers
the expanded cold-build work. Only docs/book/book/ is uploaded after success as
reasonbraid-documentation, hidden files included/missing output an error.
Other jobs stay byte-exact; no action-version or deployment change.

Parsed actual YAML/Bash and instrumented extracted-body controls pass: positive0,
installer37/version1/docs101, with correct renderer lookup/first-failure behavior.
These are local controls, not a Linux/upload result. Existing native ci_env8 and
reference-helper7 controls pass; actual book/pages/renderer697/zero anchors/
spelling42/source links pass. Initial derived-index check1 is resolved by the
normal page generator. Make help now states its actual all-feature lint flags;
docs/ci.md refers to the registry instead of a stale13-doctrine count.

DEV-TOOLING.7.1/.7.2 own opt-in check delegation and later single Rust orchestration,
activated after PEER P1 prune/adjudication. Existing Make/Python contracts and
fast book rendering stay supported. Remote job qualification is pending next
push/full local CI; all14 macro values and product qualification stay unchanged.
Evidence: target/dev_tooling/documentation_ci/ and its tracked producer.

## 2026-10-24 — Fresh complete reference qualification (`DEV-TOOLING.2.3.2.2.2.4`)

`REASONBRAID-TOOLING-0013` qualifies the fresh actual `make docs` run on
Git2fd68ad0: exit0 after2184.309s, nine libraries,1890 source/1891 published
API files/1971 complete book files. All410 recorded direct/publication inputs
match that revision; this is not an exhaustive transitive-input census.
Independent graph/navigation checks find29859 local references and zero missing
or invalid file targets; ten copied faults refuse. Whole original output stays
retained under target/dev_tooling/docs_confirmation/project_run/.

The initial strict prior-byte oracle refuses native shared search differences.
Native order/private-type controls reproduce them. Complete decoded columns
(12503 IDs) match under an explicit15-ID bijection and three exact empty/absent
signature forms; inverted memberships remain checked. All31 recorded engine
query tables match, seven semantic/four shared-resource faults refuse. Official
unmodified search-test CLI expected cases pass for both corpora and a wrong
expectation refuses. Tracked evidence producers preserve the diagnostic path;
Node is diagnostic only, with no normal-build dependency or browser claim.

After frozen qualification, the book note is rendered separately and composed
with1891 unchanged API files. Its full1971-file reconstruction uses49 changed
files plus the retained original; five copied faults refuse. Book697 headings/
zero missing anchors, spelling42 and source links pass. CI is next; no remote,
all-fragment, cross-run bitwise, public SDK or macro qualification claim.

## 2026-10-24 — Rendered API target checks (`DEV-TOOLING.2.3.2.2.2.3`)

`REASONBRAID-TOOLING-0012` preserves known borrowed tracing0.1.44 labels as
plain text, omits only missing empty-list implementation loaders, and rejects
other broken local href/src targets before API/combined index publication.
Parent lock/owner/typed same-volume guards and index-last semantics remain.

Final strict Clippy/native11 (2/7/2)/fmt pass on361 direct inputs. Independent
source-name/raw/exit reader refuses eight copied faults. Python7 pass; identical
root-directory positive refuses prior helper. Real compiler/mdBook control70
API files passes; broken book1 preserves fallback, Rustdoc101 preserves book.
Copied retained native output:1442 broken occurrences→0,1440 labels/two loaders,
290 changed HTML/all other bytes exact;27256 remaining local references and five
copied faults. Mixed1971-file book check is read-only before/after final index.

Initial parser collision, root404 fallback, incomplete tiny fixture and root
normalization failures/corrections remain retained; superseded native runs do
not qualify final source. Custody: target/dev_tooling/rustdoc_links/. Book/live/
canonical/task sync. Fresh full-project confirmation remains next before CI;
no fragment/remote-host, product/schema/API/pin or macro qualification change.

## 2026-10-24 — Changelog runway (`DEV-TOOLING.6`)

`REASONBRAID-DOC-0297` rotates16 older records/keeps41 via exact Gitdbb94b2d.
Independent show/cat-file/prefix+suffix proof reconstructs all91425 source bytes;
five copied faults refuse. Independent60-commit metric confirms p902286B and
22860B target. Frozen71886B/headroom24114; the maintenance entry follows that
proof. Original planning estimate differs5B because it retains the old footer.
Evidence: target/dev_tooling/changelog_rotation_2026-10-24/.
No code, threshold, policy, macro status or artifact deletion. Book/gate repair
is committed; inherited API links/scripts remain next before artifact/CI signoff.

## 2026-10-24 — Book links stay within the publication (`DEV-TOOLING.2.3.2.2.2.2`)

`REASONBRAID-TOOLING-0011` resolves source targets and rejects escapes even when
the target exists, including symlinks. Unchanged seven public controls change
original three intended failures/four passes to seven passes; virtual worktrees
read the same project Git metadata and preserve its index. Copied real book:
original0/repaired1 with36 diagnostics. Legacy extraction8/syntax pass separately.

Exact36 citation replacements preserve two source files inversely and35 records;
actual rendered escapes72→0. Independent reader checks2593 narrative relative
occurrences/zero missing, refuses six copied faults and binds raw/source/exits.
Book697 headings/zero missing anchors/spelling42 pass;359 direct pins and archived
1971-file failing artifact exact. Standalone82-file snapshot/delta retained in
target/dev_tooling/book_link_boundary/. No Rust/schema/API change or Rust rerun.
Book/live/canonical/task sync; all14 macro values/G6G7G8 unchanged. Inherited API
links/two scripts remain next, then final artifact/CI/PROGRAM/PEER P1. No push.

## 2026-10-24 — Actual documentation navigation baseline (`DEV-TOOLING.2.3.2.2.2.1`)

`REASONBRAID-TOOLING-0010` retains the actual make docs0/all9-library artifact:
source1890/published1891/book1971 files match, owners/cache/stale/lock checks pass.
Full navigation is NOT qualified. Independent baseline reader0 re-derives72
escaping book references,288 dispatcher URLs,1152 Rust-scheme URLs and two
unclassified implementation scripts. Occurrences include print/repeated summaries;
these are not1514 distinct defects. Original source gate0 false-pass reproduced;
original reader's skipped schemes/root normalization are recorded and corrected.
Four copied faults refuse; all408 input identities match Gitc9698dd3, and the
whole failing artifact/raw/index/manifests/reader versions are retained.

Custody: target/dev_tooling/combined_docs/project_run/navigation_baseline/.
Annex/live/canonical/task records state the limit. Book/gate and Rustdoc repairs
have explicit next leaves before final signoff/CI, then PROGRAM and PEER P1.
No Rust/schema change or new project-native test population. All14 macro values/
G6G7G8 unchanged. Cleanup record remains within24h; no deletion/refresh or push.

## 2026-10-23 — Combined documentation builder (`DEV-TOOLING.2.3.2.2.1`)

`REASONBRAID-TOOLING-0009` adds make docs/cargo xtask docs: guarded owned API
refresh inside the book, complete asset copy, API lock through publication and
a relative book backlink/index published last. Direct make book remains.
Corrected strict Clippy/native11 (2/7/2)/format pass; original fixture renderer
selection failure is diagnosed, repaired and retained. Independent reader
checks source-derived names/eight copied faults on359 frozen direct inputs.
Real Cargo/rustdoc/mdBook0.5.4 builds two libraries/all63 API files; broken
Rustdoc link101 preserves the published book. Five separate copied faults
refuse. Compiler/renderer controls are not extra native tests.

Custody: target/dev_tooling/combined_docs/. Book/README/live/canonical/task sync.
Verified implementation commits before full-project confirmation .2.3.2.2.2;
CI/artifact and PROGRAM follow, then PEER P1. All14 macro values/G6G7G8 unchanged.
No product/schema change or push.

## 2026-10-23 — Standalone API landing (`DEV-TOOLING.2.3.2.1`)

`REASONBRAID-TOOLING-0008` links Annex A to a static API landing with the existing
cargo xtask api command and output path. The pinned renderer copies1205B HTML
and31B publication owner byte-exactly. Independent reader rc=0 checks same-volume
regular files, Annex link, both relative target pages and the API-section anchor;
no checkout-root bytes. Three copied command/link/anchor faults refuse through
separate checks. The initial short-circuiting reader remains retained.

Source/rendered/owner/qualifier identities: target/dev_tooling/api_landing/.
No Rust/schema/CLI change. Book/live/canonical/task records align; the combined
publisher is .2.3.2.2, followed by CI, PROGRAM routing and PEER P1.
All14 macro values/G6G7G8 unchanged; no push.

## 2026-10-23 — Curated map input obeys the index (`DEV-TOOLING.5.3`)

`REASONBRAID-TOOLING-0007` reads curated subsystem inclusion/content from the
Git index, preserving comment stripping and visible read failures. Staged data
needs no physical file; unindexed working data stays out of the map.

The paired ten-case public suite changes original three failures/seven passes
to repaired ten passes on identical tests. Prior seven methods stay byte-exact.
Owned alternate indexes/virtual worktree use this same Git directory, preserve
the real index and retain failure receipts. Independent reader rc=0 binds all
names/exits/source/raw identities and refuses four copied faults. Full1839B raw/
be05d89c is retained under target/dev_tooling/curated_index/. Bash syntax and
existing seven shell self-checks pass separately; no Rust/schema/wire change.
Book/canonical/live/task records align; actual staged output and final gates
precede commit. All14 macro values/G6G7G8 unchanged. Next: combined docs/artifact,
CI integration, PROGRAM routing and PEER P1 prune/adjudication.

## 2026-10-23 — Decision questions become searchable (`DEV-TOOLING.5.2`)

`REASONBRAID-TOOLING-0006` renders staged decision answers beside their Map links,
using a shared inline/list reader with continuation support. Prose-only records
keep links; complete-source consumption avoids early-pipe failures. Seven public
alternate-index controls move from original five failures/two passes to seven
passes on identical tests; real index preserved, no foreign Git repository.
Existing seven shell self-checks and Bash syntax pass separately. Independent
reader joins actual exits/raw/source identities and refuses four copied faults.

Baseline437 records includes260 decision metadata fields (230 lists/839 items,
30 inline),27 prose sections/90 without metadata, and60 inline knowledge notes.
Full baseline blob/hash bank and both raw runs retained under
target/dev_tooling/decision_answers/. No Rust/schema/wire change. New canonical
record and book explain the metadata contract; actual staged-map coverage and
final documentation gates precede commit. All14 status values/G6G7G8 unchanged.
Next: curated-source index repair, combined docs/CI, PROGRAM routing, PEER P1.

## 2026-10-23 — Lossless live-status rotation (`DEV-TOOLING.5.1`)

`REASONBRAID-DOC-0296`: forty-first rotation,12 retired/13 kept. Independent
reconstruction preserves all52706 predecessor bytes and14 permanent rows;
four copied faults refuse. Exact Git retrieval remains in the footer.
Custody: target/dev_tooling/live_status_rotation/. No code or status change.
Next: owned decision-question retrieval repair.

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

The entries before those above were rotated into reachable Git history at the
**forty-first rotation** (`DEV-TOOLING.5.1`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show 107ee896e0ee146d4a63e7ca7ceb8b292cf017a7:LIVE_STATUS.md
```

That snapshot is 52706 bytes and 759 lines, and contains 25 dated
entries; its Git blob is `a7542d866d7457d63ba823d839e149886fead250` and its SHA-256 is
`30831a85c5360624567202eb0bae01b4e9f5d63264afb4ecfdf64ee105dcc642`. It carries the fortieth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **12 record(s) rotated out, 13 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
