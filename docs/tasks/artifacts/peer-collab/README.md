# Frozen qualification producers

## Scoped preparation worker proof

DOC-0287 / PEER-COLLAB.4.3.2.2.2.3.26.2.3 preserves the authored executed driver,
`docs/tasks/artifacts/peer-collab/pg_preparation_profiles_worker_proof.py`.
Its historical506-entry consumed bank is generated data and is no longer tracked.
Regenerate it before switching to the historical implementation:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/pg_preparation_profiles_inputs.py target/FRESH-profiles-inputs/fixed_v2_inputs.json
```

Use a fresh destination and run from the recipe's introducing revision
(REASONBRAID-POLICY-0014), or unchanged recipe/build sources. The recipe refuses
later source/exporter changes and runs make schemas itself before hashing any
export. It reads459 authored historical inputs from the unique
REASONBRAID-REPAIR-0752 implementation revision and regenerates47 schema inputs
using current core/command/read and frozen envelope0.4/channel5/channel6 source
profiles. It never retrieves historical generated schema blobs. Missing/extra
schema outputs, missing provenance, changed sources or an existing destination
refuse. The generated bank reproduces the original bytes before history
filtering; named_implementation follows the actual resolved authored commit if
history is deliberately rewritten.

The frozen driver requires a disposable task-owned checkout at that historical
implementation with the published dependency setup. Prepare the following target
files in that disposable checkout while it still holds the recipe revision,
before switching to the historical implementation. Its source bank deliberately
refuses later inputs. Before native execution, place the regenerated schemas into
that checkout's corresponding historical paths: channel6 exports map to the
then-current node-channel directory; other profiles keep their export paths.
The recipe's SCHEMAS declarations specify this mapping. Declare these generated
paths ignored in that disposable historical checkout; do not stage them. Copy
only the authored driver and the generated bank into the following fresh local
custody paths there. Existing qualified runs must never be overwritten.
The driver's imports require its target location; do not run it from docs/.

```bash
mkdir -p target/peer_pg_preparation_r0752
cp docs/tasks/artifacts/peer-collab/pg_preparation_profiles_worker_proof.py target/peer_pg_preparation_r0752/profiles_worker_proof.py
cp target/FRESH-profiles-inputs/fixed_v2_inputs.json target/peer_pg_preparation_r0752/fixed_v2_inputs.json
```

After switching only that disposable checkout to REASONBRAID-REPAIR-0752,
installing the mapped generated schemas and applying its published dependency
setup, invoke the preserved driver there:

```bash
python3 -B scripts/project_env.py python3 -B target/peer_pg_preparation_r0752/profiles_worker_proof.py > target/peer_pg_preparation_r0752/worker_proof.log 2>&1
```

Inventory reconstruction is verified separately from native historical replay.
This migration runs no new historical PostgreSQL proof and qualifies no later
source, host, worker or runtime. The unchanged driver uses public workspace-bin
preparation and the runner-owned PostgreSQL lifecycle; it does not inspect
submodule implementation. It runs the two named profiles controls with a
prepared worker and then a configured absent path, expecting0/0/101/101.
Historical native results, retained local custody and limits:
`docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md`.

## Historical administrative baselines

All ten administrative baseline patches are untracked and ignored. Retain the
authored recipes and source inputs; generate fresh outputs beneath target.
Prune and adjudication now include maintained source preparation, writer and
consumer custody commands in
`docs/tasks/artifacts/peer-collab/prune-baseline.md` and
`docs/tasks/artifacts/peer-collab/adjudication-baseline.md`; adjudication repair,
adjacent and reference guides document their scoped entries. These commands
verify source/mechanics only. Full historical source/raw/schema/native-bank
restoration remains GENERATED-ARTIFACTS.3.2.5/.4.1 and establishes no new result
until its actual native prerequisites and commands are completed.

The plain replay repair's narrower experiment and source-preservation checker
use authored source, owned by `PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.1`
(DOC0288 baseline for R0753), named original
`b66453830b8e70a7dbe20c4d23ee280a71bb8355`:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_plain_replay_recipe.py target/FRESH-plain-replay/baseline.patch
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/plain_replay_source_identity.py --from-git target/FRESH-plain-replay/source.json
```

All 643 original lines/24,287 bytes are an exact prefix of authored R0753; later
Shared-holder controls alone are excluded. The recipe reproduces all 25,774
published diff bytes, SHA256
`1ec35117968461b76dd037e6753bdaf55ea56d969f95a3c2d10c50aea59986c5`;
raw 25,775 bytes retain one additional blank context space. Six standalone Git
operations verify complete source/extent states. The source checker regenerates
controls too, compares the named DOC0288/R0753 own-source pair, preserves the
4,946-byte replay body and refuses eight copied-source faults. No arguments
keeps its narrow current-checkout behavior for R0753; later siblings refuse.
Receipts remain ignored and failed source checks cannot qualify from mechanical
success alone. No old patch blob, Rust compilation, PostgreSQL or production
mutation is used. Fresh native results need separately owned historical
build/schema setup.

The original native baseline consumed101:68 passes/exactly two intended race
failures, all66 prior tests passing, zero ignored/filtered. Its four readbacks,
12 reader faults and native closure remain historical. The stored quarantine
and NULL work-admission metadata establish no runnable work/provider/billing
result. The generated archive is untracked/ignored; the repaired ordinary
suite's existing qualification remains separate.
Current qualification:
`docs/decisions/2026-10-22_plain-replay-retains-its-callers-coordination.md`.

These are historical test inputs. The revocation/close producers are owned by
`PEER-COLLAB.4.3.2.2.2.3.9.2.1`; the open-admission producer is owned by
`PEER-COLLAB.4.3.2.2.2.3.14.1`; the directory-clock producer is owned by
`PEER-COLLAB.4.3.2.2.2.3.14.2.1`; the direction-order producer is owned by
`PEER-COLLAB.4.3.2.2.2.3.14.2.2`; the principal-retirement producer is owned by
`PEER-COLLAB.4.3.2.2.2.3.14.3.1`; the closing-principal producer is owned by
`PEER-COLLAB.4.3.2.2.2.3.18.1`. They preserve the actual temporary controls
without adding known-failing baseline assertions to the ordinary test suite.
Use each migrated producer's authored source recipe below to generate its diff
in a fresh ignored target directory. The recipe verifies isolated source images
without changing production files or reading stored patch blobs. These source/
mechanical checks do not rerun historical PostgreSQL qualification. A fresh
native replay needs separate task ownership, historical build/schema setup and
the published runner; all checkouts and outputs stay on this repository's volume.
Remaining prune-window, fcntl and retry-clock archive families have explicit
repair owners in GENERATED-ARTIFACTS. Normal task ownership and commit rules
apply to any historical checkout too.

The node-revocation repair's narrower original experiment regenerates from
its authored R0749 fixture, owned by `PEER-COLLAB.4.3.2.2.2.3.20.6.3`, named base
`112c87bd244eb26468bf3c4f321368f3d6bda333`:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_node_revoke_recipe.py target/FRESH-node-revoke/baseline.patch
```

The recipe retains all four original orders and assertions, removes the later
JSON observer/Serialize derives and three guard-mode controls, and registers
the original module against DOC0282. The complete 592-line/22,425-byte source
and 23,842-byte published diff reproduce with the archive absent. Published
SHA256 is `384a4c3de2313164df11e31effe4c36451d4412df1fb0f48534f611050c0b493`;
raw 23,843 bytes retain one extra blank context space. All six standalone Git
operations verify complete suite/module states, including deletion/recreation.
The generated archive is untracked/ignored; receipts and source images stay
under target. This qualifies source/mechanics only, without Rust compilation
or PostgreSQL replay. Fresh native results need separately owned historical
build/schema setup.

The original unfiltered baseline passed54/failed exactly two desired races,
with zero ignored/filtered; live/fresh positives and all52 old controls passed.
Queued A200 followed actual B retirement200; earlier A did not hold B retirement
while its effect INSERT waited. Those results remain historical and distinct
from the repaired ordinary suite's seven controls and structured readbacks.
Current contract and original native custody:
`docs/decisions/2026-10-21_node-revocation-retains-its-callers-coordination.md`.

| Producer | Base | Question |
| --- | --- | --- |
| `docs/tasks/artifacts/peer-collab/recruitment_revocation_recipe.py` | `12b487f03772803912169a89151933d60a7f1c93` | Does either public direction writer wait for a foreign join held at its post-read response INSERT? |
| `docs/tasks/artifacts/peer-collab/recruitment_close_guard_recipe.py` | `be63ef180567d175963e7bd7ea1e00cb43ac2ecb` | Does public close acquire its authority guard before the call row, on panel success and minimum refusal? |
| `docs/tasks/artifacts/peer-collab/recruitment_admission_recipe.py` | `8f4d4c8cfa8343f36f14ec16bde4b3582431aeb4` | Does public grant or parent-boundary revocation wait for an admitted open held at its call INSERT? |
| `docs/tasks/artifacts/peer-collab/recruitment_clock_recipe.py` | `6fa009b58df4b80da38051a7baf6f060bcdf5916` | Does finite directory consent that expires during the witnessed opens advisory wait exclude the foreign offer? |
| `docs/tasks/artifacts/peer-collab/recruitment_direction_recipe.py` | `e5177a11ff044f3270de1fd690ed6185a35aae40` | Does either public direction writer wait for the actual selected foreign offer held at its INSERT? |
| `docs/tasks/artifacts/peer-collab/recruitment_open_retirement_recipe.py` | `29a42f2851ba6a1bc4e9ea42df3d0455f8195663` | Does public B role retirement fence earlier/queued A opens using a live A grant issued by the trusted public Rust service? |
| `docs/tasks/artifacts/peer-collab/recruitment_actor_cap_recipe.py` | `73faae41511797d9808ef8158e91d9151d7f8f71` | Can two actual HTTP opens in different authorized call tenants exceed one actor’s global cap4? |
| `docs/tasks/artifacts/peer-collab/recruitment_close_retirement_recipe.py` | `8d887e2d46bb25b2e869297d423638b7018f26b0` | Does public B retirement fence earlier/queued A closes made by its B role with a surviving trusted A grant? |

The close-guard diff now regenerates from the authored R0724 ordinary fixture
and explicit reversals of its later observer improvements. No stored patch is
read. The original base is resolved by DOC-0279, and source selections are
bounded by unique declarations with exact transformation-site checks:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_close_guard_recipe.py target/FRESH-close-guard/close.patch
```

The source-only recipe reconstructs the exact 9,926-byte original diff and
checks six standalone apply/reverse/reapply operations plus complete profiles
source identities. The adjacent receipt and private source-image logs stay
ignored under target. Production files are untouched. Rust compilation and
PostgreSQL are not run by this command; a fresh native replay needs separately
owned historical build/schema provisioning and the public PG runner. The other
listed producers retain their independently owned migrations. The following
results describe the original historical runtime measurements.

The direction-revocation experiment also regenerates from authored inputs:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_revocation_recipe.py target/FRESH-revocation/revocation.patch
```

Its shared setup/assertions/five tests come from R0724 fixture source. Three
original hand-written observer sections replaced by that repair survive as
readable source inputs in `recruitment_revocation_inputs.py`; they were recovered
from the original test diff, with no report/result data. The recipe composes
those sources against the R0721 profiles base and reproduces all 10,467 patch
bytes, then checks six standalone operations and both complete source images.
The generated patch is untracked. The adjacent receipt qualifies source and
mechanics only; it performs no Rust compilation or PostgreSQL replay.

The open invitation-source experiment regenerates both its original support
module and profiles registration from authored R0730 fixture source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_admission_recipe.py target/FRESH-open-admission/admission.patch
```

The recipe restores the original labels and removes the later provisional/
selected-admission qualifiers, preserving the original five tests. It reads no
patch blob and reconstructs the exact raw 12,333-byte and published 12,331-byte
diffs against R0724. Six standalone operations verify complete file populations
and bytes, including removal of the new support module on reversal. The
adjacent receipt and private source images/logs remain ignored. This command
performs source/mechanical verification without Rust compilation or PostgreSQL;
a fresh runtime replay needs separately owned historical build/schema setup.

The finite directory-consent clock experiment also regenerates from authored
R0730 fixture source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_clock_recipe.py target/FRESH-open-clock/clock.patch
```

Five guarded changes restore the original introduction, private helper visibility
and trace label. All six original tests and the explicit clock-only SQL exception
survive. The shared fixture driver reads the R0725 profiles base, generates exact
raw 13,090-byte/published 13,088-byte diffs and checks all six complete source-tree
states. The patch is untracked; its adjacent receipt qualifies source/mechanics
only. No new Rust compilation or PostgreSQL result follows.

The selected-foreign-offer public direction experiment regenerates from
authored R0730 source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_direction_recipe.py target/FRESH-open-direction/direction.patch
```

The recipe restores original trigger names, query-prefix assertion, trace label
and visible admission counts in the two held earlier-open branches. Writer-first
keeps its original zero-admission assertion. All five tests and the canonical
AgentRoleId fixture remain. The source-only driver reproduces raw 17,048-byte/
published 17,046-byte diffs against R0726, then verifies six complete source-tree
states. The generated patch is untracked; the adjacent receipt adds no new Rust
compilation, PostgreSQL or runtime qualification.

The trusted-service open role-retirement experiment regenerates from authored
R0730 source as well:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_open_retirement_recipe.py target/FRESH-open-retirement/retirement.patch
```

Seven guarded reversals restore the original module setup, private issuance
helper, grant ID, labels and held-phase invitation assertion. The public trusted
create_grant call and all four original controls survive. The recipe reproduces
raw 20,059-byte/published 20,057-byte diffs against R0727 and verifies all six
complete source-tree states. The patch is untracked; its receipt qualifies source
and mechanics without a new Rust/PostgreSQL run.

These controls require actual PostgreSQL. An offline skip is not qualification.
The revocation baseline yielded 110 passes and two desired-order failures,
with no ignored or filtered tests; both writer-first controls and the live
control passed. The close baseline's desired assertions require a NOWAIT
call-row probe to succeed while the public handler waits on the test-owned
canonical tenant guard. Both holder and HTTP jobs are consumed before those
assertions. The actual close run yielded 107 passes and two desired-order failures,
with no ignored or filtered tests. Both probes returned `55P03`; panel success
and minimum refusal retained the two admissions and their late-response behavior.
The closing task and decision record preserve the observed backends and effects;
no future-patch deadlock is inferred.

The public patch check and application have been exercised on project-local
copies of both exact base files. Each reconstructed test source matches its
frozen baseline hash. This verifies producer identity; it does not rerun the
historical database observations. Full local logs and receipts remain under
`target/peer_recruitment_revocation_proof.json` and
`target/peer_recruitment_close_guard_proof.json`. Those outputs are machine-local
evidence, while these tracked producers and the task/decision records survive
clone or session loss. The complete guarded implementation and its ordinary
green controls remain owned by `.3.9.2.2`.

The open-admission baseline passes127 controls and fails exactly two desired
ordering assertions, with zero ignored or filtered tests. Grant and parent
boundary writers each commit while the earlier open waits at its INSERT;
release then commits one call/local offer. Both writer-first controls and the
live positive pass. All124 existing profiles controls pass. The12331-byte
published producer (two blank context spaces removed from the saved12333-byte
raw diff)'s public forward check/apply and reverse identity check pass; both
reconstructed sources match the frozen bank. Sources are restored byte-exact,
and the temporary support module is absent from the ordinary suite. This is a
qualified baseline, not the repair; `.14.3` owns complete open integration after
`.14.2`'s directory observations. Exact local evidence and the stopped retained
cluster are named in `target/peer_recruitment_open_admission_proof.json`.

The directory-clock baseline passes128 controls and fails exactly two desired
exclusion assertions, with zero ignored or filtered tests. Both directions have
finite public proposals and acceptances; only controlled expiry metadata bypasses
public writers. The database's actual BEGIN/blocker and clock-before-release
observations qualify one local and one foreign offer after expiry. Finite live,
both already-expired and tenant-scope positives pass; all124 existing controls
pass. The published13088-byte patch (two blank context spaces removed from the
saved13090-byte raw diff) passes public forward check/apply/reverse, and both
reconstructed sources match the frozen bank. The temporary module is removed
and original sources restored exactly. Full evidence and stopped retained cluster
are named in `target/peer_recruitment_open_clock_proof.json`. This is the clock
baseline; the separate public direction baseline is below, and complete repair
remains `.14.3`.

The direction-order baseline passes127 controls and fails exactly two desired
writer-wait assertions, with zero ignored or filtered tests. Finite public
bilateral directory_visibility:true/recruitment:false consent remains live. A trigger holds
only the actual selected foreign role's offer, independently of local-row order.
Either public direction writer finishes200/revoked1 with coupled admission/effect
while held; release commits open200/local1/foreign1. Both writer-first local-only
controls and the live selected-foreign positive pass; all124 existing controls
pass. The17046-byte published patch (two blank context spaces removed from the
17048-byte raw diff) passes public forward/apply/reverse identity checks, with
both reconstructed sources matching the frozen bank. Temporary sources are
restored/removed exactly. First compile-only RoleId errors are archived and the
verified exported AgentRoleId is used in this qualified producer. Full local
proof and both stopped retained clusters are named in
`target/peer_recruitment_open_direction_proof.json`. Production repair remains
P1 `.14.3`; these controls qualify the gap.

The principal-retirement baseline passes126 controls and fails exactly two
required retirement-order assertions, with zero ignored or filtered tests.
The published trusted Rust create_grant service issues a finite A ThreadInvite
grant for a real B role; no private policy SQL or untrusted HTTP issuance is
claimed. Public B retirement completes while the earlier A call INSERT or queued
A guard wait is held. The A grant survives and release commits open200/call1/
local offer1; B's own grant is revoked/epoch advances with coupled admin effect.
The live open and fresh-request retirement refusal pass, as do all124 existing
controls. The20057-byte patch (two blank context spaces removed from the saved
20059-byte raw diff) passes public forward/apply/reverse checks and reconstructs
both frozen sources exactly. Original sources are restored; the ordinary suite
has no temporary baseline module. Full logs and stopped retained cluster are
named in target/peer_recruitment_open_role_retirement_proof.json. Complete P1
repair remains .14.3.2.

## Accepted thread identity replay (R0730)

The authored `recruitment_identity_recipe.py` reconstructs the original
accepted-thread-spelling negative from the R0730 implementation core. It reverses
exactly five canonical-spelling uses; the generated diff is no longer tracked.
The original experiment used R0730's ordinary
`accepted_thread_aliases_use_the_checked_canonical_identity` control rather than
adding a temporary fixture module. Generate the local diff and verify standalone
apply/reverse/reapply against complete source images:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_identity_recipe.py target/FRESH-recruitment-identity/identity.patch
```

The adjacent JSON receipt records the source revision, both full source hashes,
patch hash, six native Git statuses and ignored source-image/log location. No
stored patch blob or Git index is used; production files are untouched. Fresh
Rust compilation and PostgreSQL replay are not part of this source-only check.
A new native replay needs its own task and historical build/schema provisioning;
the actual historical qualification below remains explicitly historical.

The1997-byte producer SHA-256 is
`f5981f7c7819ce6bd08b277967bf822aa45e46eeac050983125ee697973d77e8`.
The complete final core is13620B SHA-256
`bd81d00f569a1239e47f6cebd9a51ea598bd2282cdcd2ddd90741612e6092a7a`;
the reconstructed negative core is13582B SHA-256
`a521c70bbc2e5a3b1b47995e8cd6974b03e34d4b6da89533aad9206ee1f77944`.
Public check/apply/reverse on a project-local isolated copy matches both full
source identities; the actual frozen source is untouched. The negative identity
matches the already qualified attempt5 exactly (178 pass/one desired failure).
Canonical requests join the real thread; uppercase/compact requests return200
but retain raw IDs with false literal joins, and a429 refusal stores the compact
alias. Corrected attempt6 passes all179 profiles and86 adjacent controls.
This is an additional replay producer; the six historical producers above stay
byte-identical. Evidence: `target/peer_recruitment_open_integration_proof.json`;
protected stopped negative workspace: `target/pg-tests/run-r6ya7mzq`.

## Global actor-cap producer — R0731

Owner: `PEER-COLLAB.4.3.2.2.2.3.14.4.1`, base R0730
`73faae41511797d9808ef8158e91d9151d7f8f71`. Exact12319B producer SHA-256
`994c3cde5a9e4369a564eb61d1c812f0cb1c1c13a7da11ed3a9e11d3bc6f7058`.
It adds three temporary ordinary-style controls through one profiles module.
Actual qualification:181 passes/exact1 desired race failure/zero ignored,
filtered or compiler warnings. Sequential cross-tenant cap429 and distinct
actors’ separate allowances pass. Same actor’s two distinct held A/B INSERTs
both return200, with5 calls/5 offers/5 allowed invitations/0 denials/0 refusals.
Public trusted grant issuance is qualified; untrusted HTTP grant issuance is not.

The generated diff is untracked. Reconstruct it from authored R0732 fixture
source and the original hand-written last-slot assertion seam:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_actor_cap_recipe.py target/FRESH-actor-cap/actor.patch
```

The recipe removes later refusal helpers/readbacks and the later independent
concurrency control, restores the original observer and order-independent
outcome assertions, and appends the module registration to R0730 profiles in
its original position. All three original tests survive. The 12,319-byte raw/
published diff reproduces exactly without blank-context normalization. Six
standalone operations verify complete source populations and bytes, including
module deletion/recreation. The adjacent ignored receipt reports source and
mechanics only; it performs no Rust compilation or PostgreSQL replay. A fresh
native result needs a separately owned historical build/schema setup.

Public isolated forward/reverse checks reconstruct both full frozen files and
exact base bytes. The original worktree is restored only after consumed actual
results/full raw/native absence. All332 original R0730 inputs and the previous
seven producers remain exact. Retained evidence and the corrected first-draft
observation are documented in
`docs/decisions/2026-10-05_global-actor-cap-escapes-across-call-tenants.md`.
Stopped target/pg-tests/run-2qnewzak and target/pg-tests/run-lyygow29 remain
protected. Immediate P1 `.14.4.2` owns the verified repair before live peer use.

### Ordinary controls promoted — R0732

The immutable R0731 patch above is unchanged. Its three cases now live as
ordinary controls in `crates/reasonbraid-server/tests/support/recruitment_open_actor_cap.rs`,
with exact stored refusal assertions, an actor-lock wait witness, and a fourth
unrelated-actor/distinct-tenant INSERT concurrency control. Actual profiles183
and fresh adjacent86 pass269 total. Strict lint consumes0; library293 pass/four
declared default ignores/zero failures/filters/warnings. Current repair qualification is in
`docs/decisions/2026-10-05_call-opens-serialize-the-global-actor-before-the-tenant.md`.

## Closing-principal retirement producer — R0733

Owner: `PEER-COLLAB.4.3.2.2.2.3.18.1`, base DOC0280
`8d887e2d46bb25b2e869297d423638b7018f26b0` (unchanged R0732 production).
Exact20854B producer SHA-256
`883c71a063a43023d9ad618ca0fb53c2a3cbf5be017a8be0cdca5958944f9e51`.
It adds five temporary controls through one profiles module. A's trusted public
Rust grant service issues finite ThreadInvite authority for a real enrolled B
role; B opens A's thread and A's own eligible role supplies the local panel.
No raw grant insertion or untrusted HTTP issuance is claimed.

Actual corrected run:186 passes/exact2 desired failures/zero compiler warnings,
ignored or filtered tests. Live close200, minimum409 with both admissions, and
fresh-retired403 controls pass. Public B retirement finishes while earlier close
waits at its actual panel INSERT, or while queued close waits at A's canonical
guard after middleware. Both then close200/one A panel. A's grant stays active
and epoch unchanged; B's grant is revoked/epoch+1 with allowed applied admin
effect. Actual blockers are captured and explicitly asserted; all holders and
HTTP jobs are consumed before desired assertions.

The generated diff is untracked. Recover its five original cases from authored
R0734 fixture source and the original appended registration:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_close_retirement_recipe.py target/FRESH-close-retirement/retirement.patch
```

Three guarded changes restore the original introduction/reason and remove the
later scope-refusal helper. The five original cases and explicit blocker
assertions remain. Against DOC0280 the recipe reproduces raw 20,855-byte/
published 20,854-byte diffs, with the original one blank context space removed.
Six standalone operations verify both complete source populations and bytes,
including support-module deletion/recreation. Production files are untouched;
the adjacent ignored receipt qualifies source/mechanics without a new Rust or
PostgreSQL run. A fresh native result needs separately owned historical
build/schema provisioning.

Public isolated forward/check/reverse/check0 reconstructs both whole frozen
files and exact original profiles. At R0733 baseline completion, the actual
worktree was publicly reversed after full capture and native absence; all337
original inputs and eight prior producers remained exact, and the temporary
module was removed. One blank context
space is removed from the retained20855B raw diff. Attempt1's single fixture
warning is corrected by explicit blocker assertions before this measured run.
Master: `target/peer_recruitment_close_role_proof.json`. Stopped clusters
`target/pg-tests/run-3vohcg21` and `target/pg-tests/run-v7wuww4r` are protected.
Canonical results and limits:
`docs/decisions/2026-10-06_close-can-commit-after-its-foreign-principal-is-retired.md`.
The working P1 `.18.2` repair promotes the five matched controls into the
ordinary profiles suite and adds principal coordination during scope refusal.
Its ordinary module uses the historical fixture's filename, with additional
retained coverage. Apply this immutable producer only at its named baseline,
not over the current retained module. Profiles188, library293/four existing
ignores and strict lint pass; all86 fresh adjacent PG controls also pass
(274 PG total). The repair leaves all nine historical producers unchanged.
Repair record:
`docs/decisions/2026-10-06_close-retains-its-principals-retirement-coordination.md`.


## Foreign-administrator retirement producer — R0737

Owner: `PEER-COLLAB.4.3.2.2.2.3.20.1`, named R0736 base
`a246f01b6ad2e72c667a88bffd5b0cf254b3441b`. Exact24086B producer SHA-256
`48bcbb4919861afde75c782b39ebdcd17289805bfe447dceb1ca0d1fbe369063`.
It adds four temporary controls to the retirement suite. Trusted public Rust
issuance gives a real B role finite TenantAdmin authority in A, under A's real
human and active allowed boundary; live HTTP A retirement then succeeds with
actual coupled admission/effect. No raw grant insertion or untrusted HTTP
issuance is claimed.

The generated diff is untracked. Recover its four original controls from
authored R0738 fixture source and append registration to the R0736 retirement
suite:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_role_recipe.py target/FRESH-admin-role/role.patch
```

The recipe restores the original Exclusive holder, removes the two later
self-retirement/reason controls and preserves trusted TenantAdmin grant issuance
and all four original cases. With the old archive absent it reproduces the
24,086-byte raw/published diff exactly, without blank-context normalization.
Six standalone operations verify both complete source populations and bytes,
including module deletion/recreation. The shared driver validates its explicit
repository-relative test source; this recipe targets retirement.rs. The adjacent
ignored receipt reports source/mechanics without a new Rust/PostgreSQL run.
A fresh native result needs separately owned historical build/schema setup.

The original qualified run consumed101:10 passes/two desired failures, with no
compiler warnings, ignored or filtered tests. Live/fresh-retired positives and
the eight existing controls passed; both ordering negatives failed as described
in the canonical record. This result remains historical.

Four public isolated replay checks consume0 with both whole files exact. After
native absence, actual public reverse restores361 original inputs, removes the
temporary module and preserves all nine earlier producers. Candidate and raw
diff are identical; zero context spaces removed. Frozen362-input bank/full
captures/native receipt are in `target/peer_admin_role_proof.json`.
Stopped workspaces `target/pg-tests/run-ygsslwzl`,
`target/pg-tests/run-3bmu4p_y`, `target/pg-tests/run-0s1fx8ge` and
`target/pg-tests/run-nwhkjgo_` are protected. The first three prototypes qualify
no runtime control result; the third compiled and launched tests before its
consumed interruption. See exact phases and limits in
`docs/decisions/2026-10-06_role-retirement-can-outlive-its-foreign-administrator.md`.
P1 `.20.2` owns the now-qualified bounded production repair; live peer use
retains the separate qualification limits below. This immutable
producer applies at its named baseline, not over future retained controls.

R0738 promotes the four controls to ordinary
`crates/reasonbraid-server/tests/support/admin_role_retirement.rs` and adds
same-tenant self-retirement and invalid-reason regression controls. Its queued
test holds A Shared so routing completes and the final Exclusive writer waits.
The actual repaired retirement suite passes14 tests, including the six new
and eight existing controls. Ten selected PG suites pass309 tests on the corrected
source with native teardown verified; strict lint rc=0/library293 pass with four
unchanged default ignores/fmt rc=0. Current qualification and the separate settlement limit are
recorded in
`docs/decisions/2026-10-06_role-retirement-retains-its-administrators-coordination.md`.
The24086B historical producer remains byte-exact.

## Administrative writer census at R0738

The generated `admin_writer_census_3ebf32f4.json` report is no longer tracked.
Regenerate its mechanical populations under ignored target storage:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_writer_populations.py target/FRESH-admin-populations/populations.json
```

The recipe resolves the authored R0738 implementation by work unit and derives
its17 operation kinds,15 source/writer pairs,16 route keys and route/writer
pairs without reading any report blob. The frozen source has140 registered
HTTP routes. These are distinct source populations, not a runtime replay or a
new liveness/guard qualification. Potential API-local reach uses the existing
lexical parser; external service terminals do not prove Rust callable binding.
Duplicate writer names, absent API children, malformed vocabularies and writers
without caller witnesses refuse.

The report mixed these derived values with authored review judgements. Guard
modes, historical qualification/owners, post-commit settlement, exclusions and
the reproduced classifier-label defect remain in the canonical record:
`docs/decisions/2026-10-06_the-administrative-writer-retirement-census.md`.
Its original editorial JSON encoding is retired, not promised as exact replay.
R0739's comment-only strict lint/library/format results remain historical;
this migration runs no new native product verification. Other historical patch
producers and their separately owned migration remain unchanged.

## Admission gate mention producer and corrected census — R0740

Owner: `PEER-COLLAB.4.3.2.2.2.3.20.10.1`. Original source/tool base:
`305dbb509d578b4f520781634a58dfe2ad9ec59d`. The original
admission baseline adds eleven ordinary test methods to that base's21 controls:
32 tests reproduce20 failed assertions/subtests and one error, exit1. Negative
comments/literals/non-call references/following items can credit unused gates or
false API children. The original seven self-controls pass without covering this
defect. The generated patch is no longer tracked. Reconstruct it and replay the
Python controls in an ignored source image:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admission_baseline_recipe.py target/FRESH-admission-baseline/baseline.patch --replay
```

The recipe reads the original authored test source at R0739 and the original
selected helper/eleven test methods preserved unchanged at R0740. It reads no
patch blob. Native Git --no-index generates the exact5045B published patch,
SHA256 `951bccc824831b3d407accaa4d428886b13022628e6d0f242021b799cd8d9f95`.
The documented two blank-context space normalizations also reproduce the raw
5047B producer exactly. Standalone checks/apply/reverse/reapply all pass with
exact before/after source identities; no Git repository or index is created.

With --replay, the original flat imports plus the reviewed literal binding-module
root populate an ignored source image. The original21 controls pass/native0;
the selected32-control red source returns native1 with exactly20 named assertion
failures and the one original literal-module error. The recipe verifies those
outcomes and returns0. Its adjacent JSON receipt and source-image logs retain
actual native statuses and complete output, including refusals. Omitting
--replay qualifies only reconstruction/mechanics. No product/PG/runtime admission
qualification follows, and production sources are never overwritten.

An isolated project-local replay preserves reverse/apply identity, six actual
mechanical commands0, and the same32/20/one-error outcome. Production sources
are not overwritten. Final ordinary source contains36 passing controls,
including the draft struct-field regression's positive; admission SELF18 and
token SELF17 pass. Draft28-row differences are withdrawn after restoring four
genuine `site_name` calls; final24 differences comprise four gate labels and20
closure-only rows.

The generated `admission_gate_census_305dbb50.json` report is no longer tracked.
Regenerate its complete before/after source populations and differences:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admission_predicate_comparison.py target/FRESH-admission-comparison/comparison.json
```

The recipe re-executes the exact authored R0739/R0740 predicate sources against
one historical API revision: all140 rows per predicate,73 declared mutation
verbs,24 individual before/after differences (four labels) and both eleven-input
fingerprint sets match the original measurement. It reads no generated report
or patch blob. Tool copies and outputs remain under ignored target storage;
missing/ambiguous source, failed/invalid predicate output or changed route facts
refuse. This is source measurement, with no original red-patch or native runtime
replay. The prior report's editorial/auxiliary witness JSON encoding is retired;
canonical source witnesses and limits remain in the decision record below.

At R0740 the R0739 generated report and ten prior producers were byte-exact.
The report has since been replaced by the source recipe above; those original
native results are historical, not a new report/producer replay.
Complete raw/source/replay custody is in `target/peer_admission_mentions_proof.json`;
tracked canonical method and claim adjudication:
`docs/decisions/2026-10-06_route-gate-labels-require-call-tokens.md`.

The original raw5047B producer is preserved unchanged at
`target/peer_admission_mentions_original_producer.patch`, SHA256
`427402f03b6bc5ff872dcf912874c3766c91c8d8e5c914d527b505114d8f044f`.
The final whitespace check reports two blank context spaces. Only those spaces
are normalized in the published5045B patch, following the R0725 precedent;
red test payload is unchanged. Six new check/apply/reverse/reapply commands0
reconstruct both base and frozen original red sources exactly, and the
normalized replay again yields32/20/one-error/exit1.

## Post-commit retirement settlement producer — R0741

Owner: `PEER-COLLAB.4.3.2.2.2.3.20.4.1`, named R0740 base
`55138bf6a75b1603ef96c214f80aa35c5cc274e8`. Exact19750B producer SHA-256
`bef24dae4159d29fd41eb2aec7482676103a4b828dbdb0b3866b26192fc86a16`.
Raw/published bytes are identical. Five appended controls leave the original14
controls/helpers byte-exact. Each target has an actual HTTP pending invitation
and accepted seat; finite TenantAdmin authority uses the trusted public Rust
service, a real foreign/self role and the actual permitted enrollment parent.
No untrusted HTTP issuance or provider activity is claimed.

The generated diff is untracked. Recover the original pre-repair experiment
from shared authored R0743 setup and the preserved original observer/assertion
source seams:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_settlement_recipe.py target/FRESH-admin-settlement/settlement.patch
```

`admin_settlement_inputs.py` preserves only the original hand-written observer
and assertion statements replaced by the owner-accepted cleanup contract.
Shared setup and five tests derive from authored R0743 source; the recipe restores
old `retire:` keys and fresh-admission expectations, then appends all 509 lines
to the byte-exact R0740 support file. All 19,750 raw/published diff bytes reproduce
without context normalization. Six standalone operations verify the complete
original/expanded file at every state. The ignored receipt qualifies historical
source/mechanics, without Rust compilation or PostgreSQL replay. A fresh native
result needs separately owned historical build/schema setup.

The original run consumed101:16 pass/exactly three desired failures, zero
warnings, ignored or filtered tests. All14 old controls and live/fresh-retired
positives passed. Both foreign post-commit holds allowed removals after caller
retirement; self-retirement and eligible-human retry stranded participation.
Those outcomes remain historical. R0743 implements the separately accepted
restricted committed-consequence contract; this recipe preserves the preceding
experiment and its original fresh-admission assertions.

Six isolated apply/reverse/reapply mechanics0 reproduce both support files;
actual working-tree reverse-check/reverse0 restore all362 original inputs.
Original/test banks each freeze362 explicit own inputs, not complete transitive
compiler identity;11 historical producers and the new raw/published producer
remain exact. Full79214B outer/78120B command and native receipt are retained in
`target/peer_admin_settlement_proof.json`; observed34 IDs/12 groups absent,
62854 refused61. Stopped `target/pg-tests/run-u6am8ops` is protected evidence.
The bounded R0743 cleanup implementation and qualification are documented in
`docs/decisions/2026-10-06_retirement-cleanup-is-a-restricted-committed-consequence.md`.
Original baseline: `docs/decisions/2026-10-06_retirement-settlement-re-admits-a-retired-administrator.md`.
Apply this producer at its named base, never over future promoted controls.


## Revocation and breaker caller-retirement producer — R0744

Owner: `PEER-COLLAB.4.3.2.2.2.3.20.5.1`. Original source:
`fcd25ebfae8a3a591bdcc1bad47fde5fd9d01eb0`. The regenerated original patch is23594 bytes,
SHA256 `ed73a06551aba01a9b395efe575d26ca053df86ad9ac8d4cc22ca171da787202`.
It adds sixteen public controls to the existing administrative-effects suite:
grant revoke, boundary revoke, breaker arm and breaker reset, each with a live
foreign administrator, freshly retired caller, queued caller-retirement-first,
and admitted action-first order. Finite TenantAdmin issuance uses the published
trusted Rust API under the actual enrolled A boundary. Caller retirement is an
actual B HTTP retirement, not revocation of the selected A grant or boundary.
Reset's established fixture arms over HTTP then trips the latch directly;
its setup effect belongs to A's Human, outside the controlled role-actor rows.

Reconstruct the original sixteen-case experiment without a stored patch:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_revoke_breaker_recipe.py target/FRESH-revoke-breaker/baseline.patch
```

The recipe composes shared authored R0745 revocation and R0746 breaker source
at R0746, restores their original combined population and weak refusal assertion,
and preserves only the replaced hand-written holder-discovery statements in
`admin_revoke_breaker_inputs.py`. Later same-tenant/audit controls are excluded.
All 23,594 raw/published diff bytes reproduce without context normalization.
Six standalone Git operations verify the complete original/expanded suite and
new module extent, including deletion/recreation. The ignored receipt identifies
both authored fixtures and qualifies source/mechanics only. No Rust compilation
or PostgreSQL replay is added; fresh native results require separately owned
historical build/schema setup.

The original test run retained its full output and consumed its actual exit.
Actual run consumes101:34 pass/exactly eight desired failures,0 warnings,
ignored or filtered cases. All26 old controls plus four live/four fresh-retired
positives pass. The preliminary router refuses fresh403/no receipt. For every
verb, the queued action applies200 after B retirement200; the earlier admitted
action fails to hold B retirement while its final A effect INSERT is blocked.
Exact committed target/admission/effect/epoch snapshots and actual blocker edges
qualify those original races. R0745/R0746 subsequently qualify their bounded
repairs, documented below. Historical source/custody:
`target/peer_admin_revoke_breaker_proof.json`,364 original/365 producer inputs
and12 prior immutable producers. Before launch, five actual reverse-check/
reverse/apply-check/reapply/reverse-check commands pass; every original input
is byte-exact during reversal.

Final actual reverse-check/reverse0 restores all364 original inputs; the temporary
module is absent. Full185373B outer/185026B command raw is pinned, observed10
owned IDs/eight groups are absent,53780 refuses61 and the stopped failure cluster
`target/pg-tests/run-gmqc9lr1` is protected evidence. No production Rust retained.
Canonical: docs/decisions/2026-10-06_revocation-and-breakers-need-their-foreign-administrators-lifetime.md.

## Ordinary revocation repair controls — R0745

R0745/.20.5.2 promotes only the eight grant/boundary cases into
`crates/reasonbraid-server/tests/support/admin_revocation_retirement.rs`, with
strongest same-tenant source and invalid-reason controls added. All ten new/36
administrative-effect controls and168 required PG tests pass; strict lint0 and
library293/four unchanged ignores qualify the frozen365-input repair. Complete
outer263403B and all seven raw command replays match; original364 inputs/13
historical producers remain exact,55 observed native IDs/15 groups close and
55596 refuses61 after successful runner removal. Custody:
`target/peer_admin_revocation_repair_proof.json`.

This is a committed production repair and ordinary coverage, not a rewrite of
R0744's original producer or failed observations. Replay the archived four-verb
producer only at its named original source above. Breaker controls remain archived
and .20.5.3 owns their ordinary promotion/repair. Current contract:
`docs/decisions/2026-10-06_revocation-retains-its-administrators-coordination.md`.

## Ordinary breaker repair controls — R0746

R0746/.20.5.3 promotes only R0744's eight breaker cases into
`crates/reasonbraid-server/tests/support/admin_breaker_retirement.rs`, with
same-tenant Exclusive arm/reset and threshold/idle-reset audit controls added.
Ten new/46 administrative-effect controls and192 focused PG tests pass;
strict lint0/library293+four unchanged ignores/fmt0 qualify frozen366 inputs.
Complete419777B outer and all eight command logs agree with full replay;
original365 inputs/13 producers remain exact. Observed31 IDs/17 groups
close;59828 refuses61 after successful runner removal. Master:
`target/peer_admin_breaker_repair_proof.json`.

This committed production repair and ordinary coverage preserve the immutable
R0744 producer and original failed observations. Replay that archived producer
only at its named source, never over later promoted controls. Current contract:
`docs/decisions/2026-10-06_breaker-administration-retains-its-callers-coordination.md`.

## Node-administration caller-retirement producer — R0747

Owner: PEER-COLLAB.4.3.2.2.2.3.20.6.1; named original
7297008504fc9897e5b01102c091e6d72c5a902d. The regenerated original
published diff is42614 bytes, SHA256
8913820bcd82f5e82d75adfd8b7d3fe639ca825796cd349813b99b9511f52ac4.
Raw42615B SHA256261985f47543231808dc5f80aeea51c78a6b0541e2d2bd4db4878c2089e5d509
was retained in the original custody; the recipe reproduces that raw form.
Only one blank context space is normalized for archival whitespace. Six
original archived mechanics0 reconstruct the frozen candidate
exactly and restore all366 originals; no Rust change is retained.

Regenerate the original combined test program without reading its archive:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_node_recipe.py target/FRESH-broad-node/baseline.patch
```

`admin_node_inputs.py` preserves original hand-written combined dispatch,
fixture budgets/setup, domain SQL and cross-family assertions. Individual later
fixtures narrow or replace that program structure; these are authored inputs,
with no diff, generated source snapshot or measured result stored in them.
Shared helpers and run logic derive from authored R0748 token controls. All
1,056 lines/40,715 bytes reproduce, along with both exact raw/published diffs.
Six standalone Git operations verify complete source/extent states, including
module deletion/recreation. The ignored receipt qualifies source/mechanics,
without Rust compilation or PostgreSQL replay. Fresh native results require
separately owned historical build/schema setup. The generated broad archive is
untracked/ignored, and all three readers regenerate original source. Both prune variants expose the
source/projection mode in `prune-baseline.md`; adjudication exposes the same
mode in `adjudication-baseline.md`. No native full-proof replay is implied.

The unfiltered run adds28 public controls to46 original tests: seven node-admin
kinds, each live/fresh-retired/queued retirement-first/earlier admitted-action.
Trusted public Rust issuance gives a real public B role finite A TenantAdmin
under its actual issuer/parent. Real B HTTP retirement is independent of that
selected A grant. Explicit stored token/certificate/inbox/reservation/prune/open-
attempt fixtures delimit the results; no runnable dispatch/provider/journal or
billing outcome is established. Possible-duplicate replay explicitly accepts
its flag/reason and retains the original unknown-outcome hold while buying a
fresh bounded reservation; no duplicate-risk waiver is inferred.

Actual native2559 consumes101:60 pass/exact14 desired race failures,0 warnings,
ignored or filtered cases,88.92s runtime. All46 old plus seven live/seven fresh
positives pass. Every queued A action applies200 after independently committed
B retirement200. Every earlier action allows real B retirement to finish while
A's own effect INSERT is held. Full raw676877B outer/676530B command agree;
all28 structured bounded readbacks qualify21 exact effects/seven fresh403,
selected source/parent/actor/receipt/epochs and precise domain transitions.
The original run pinned raw/source/own receipts before interpretation, consumed
every native/HTTP/holder, proved its process/port closure and restored source.
Those native observations remain historical; current source-only receipts do
not recreate their raw or qualify a new PostgreSQL result.

Original366/candidate367 explicit own inputs and13 historical producers remain
exact; no full transitive compiler identity or full debug-dump inspection claim.
Own stopped101 receipt/postgres9790/-D/ancestry binds target/pg-tests/run-4jmuipby/
62605. Observed12 IDs/ten groups are absent,62605 refuses61/postmaster.pid absent;
protect that failed cluster. V1 is separately preserved compile-only101
(missing Arc/private paths), not a runtime qualification; public exports and
explicit fixture dimensions correct it in frozen v2. Protect its stopped
target/pg-tests/run-5cr683zr/61954 as well. No required job was cancelled.
Master: target/peer_node_admin_retirement_proof.json. Immediate P1 individual
repairs .20.6.2/.20.6.3/.20.6.4.1–.5; replay this original producer only at its
named base, never over future promoted controls. Canonical:
docs/decisions/2026-10-06_node-administration-caller-retirement-baseline.md.

## Ordinary token repair controls — R0748

R0748/.20.6.2 promotes only R0747's four token orders into
`crates/reasonbraid-server/tests/support/admin_token_retirement.rs`, with Human
and Role compatible Shared-holder controls added. Six new/52 effect controls
and210 focused PG tests pass; strict0/library293+four unchanged ignores/fmt0
qualify frozen367 inputs. Complete source/raw/bounded readback/native closure:
`target/peer_admin_token_repair_v2_proof.json`. Both interrupted frozen-v2
launches and v1's resolved three-borrow lint failure remain separate evidence.

The original42614B R0747 producer and failed observations remain immutable.
Replay that archived producer only at its named original, never over later
promoted controls. Current ordinary reproduction uses the eight-suite command
in `docs/decisions/2026-10-06_token-issuance-retains-its-callers-coordination.md`.
Node-revoke .20.6.3 and the five inbox/attempt repairs remain pending. The
2026-10-08 checkpoint request stops after R0748's committed clean handoff.

## Quarantine caller-retirement baseline — R0750

Owner: PEER-COLLAB.4.3.2.2.2.3.20.6.4.1; named original
b1ebb949810cda7e940e028d19b3c2b4db5639db. Regenerate the four-case experiment:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_quarantine_recipe.py target/FRESH-quarantine/baseline.patch
```

The original 613-line/23,276-byte program is an exact prefix of authored R0750.
Keep its structured readbacks, Serialize derives and corrected Arc import;
exclude only later Shared-holder controls. The source recipe registers it against
DOC0284 and restores the historical omission of the new-file index header.
All 24,694 published bytes reproduce, SHA256
`3b162659814a5ab86cff523a1d73397da7ca93692e469c47807c64c4701a5f3e`;
raw 24,695 bytes retain one extra blank context space. Six standalone Git
operations verify complete suite/module states and deletion/recreation.
The generated archive is untracked/ignored; output and receipts stay under
target. This qualifies source/mechanics only, with no new Rust/PostgreSQL run.
Fresh native results need separately owned historical build/schema setup.

The original corrected native baseline consumed101:61 passes/exactly two
desired queued/earlier failures, no ignored/filtered tests. The first missing-Arc
compile failure remains a separate historical attempt. These results and the
repaired ordinary suite's seven controls remain distinct. Original failure
interpretation, bounded stored-work/provider limits and current contract:
`docs/decisions/2026-10-21_quarantine-retains-its-callers-coordination.md`.

Completed qualification (DOC-0285, 2026-10-22): all seven quarantine controls
pass among 66 administrative-effects tests; the full ten-suite runner passes
286 tests with no failures, ignores or filters. Strict all-target lint, library
293 passes/four unchanged ignores and formatting pass. All ten raw command logs
occur exactly once in the retained outer log; the 505-input/three-producer bank
and four independently checked lifetime readbacks agree. The runner and final-log
collector exit 0, sampled native processes close, port 64355 refuses and the
successful cluster is removed. Custody: target/peer_quarantine_r0750/.

The adjacent validation_load_probe.py records only loader diagnostics. Invoke
it through scripts/project_env.py with an existing repository-relative dylib
below target/ and a sandbox/native label. Its optional --compiler arm uses its
own metadata directory and a declared 30-second child budget. The producer
creates its local receipt root when needed and refuses linked storage. Timeouts are
censored observations, never Rust gate verdicts. Receipts pin the producer and
library hashes; no macro entry point, provider or security setting is involved.
This diagnostic does not replace strict Clippy or the native test suites.

## Historical fcntl diagnostic producer

DOC-0288's exact authored controller, private child and LLDB reader are preserved
as readable canonical inputs under
`docs/tasks/artifacts/peer-collab/fcntl_reference_inputs/`. Their bodies are
4052,987 and1934 bytes, respectively (89/24/42 lines). They were recovered before
removing generated framing; these frozen inputs preserve the original behavior.

Reconstruct the three source images and complete historical patch without
executing the diagnostic:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/fcntl_reference_recipe.py target/FRESH-fcntl-source/reference.patch
```

The saved reference.json receipt and matching JSON stdout identify all three
full inputs, eight unchanged current producers and six successful public Git
check/apply/reverse/reapply states. AST parsing runs without importing or executing
any diagnostic program. The recipe restores the historical omission of exactly
three new-file index headers and reproduces all7830 bytes, SHA256
2751162e6a0b477166f2a9286b515688fa943a3c6b39d0bf9e175cb235b1b5a7.
Complete generated source images, raw patch, output and failed/successful receipts
stay ignored under fresh target custody; existing output or receipt refuses
overwrite. A failure cannot qualify successful earlier source mechanics.
The old generated archive is untracked, ignored and absent after
GENERATED-ARTIFACTS.3.2.3.5.2. All three authored inputs remain committed; the
current recipe reproduces the complete patch without reading its old path.

This is source reconstruction only. It launches no child, debugger attach or
native probe and changes no old diagnostic custody. The frozen program is the
original macOS arm64/Python3.14 reference with its installed SDK's24-byte flock
ABI. Fresh native execution/root-cause repair remains owned by
PEER-COLLAB.4.3.2.2.2.3.16.1 and requires separate current lifecycle verification.
The old stored-patch/direct-probe commands are retired from this source workflow.

Original result: driver99438 exit1. Known descriptor9/command9 produces raw
stopped x0=4/x1=0; raw stopped registers do not validate original arguments.
Debugger0/detached and worker blocked through detach qualify that bounded
negative. After parent unlock the worker times out, then is reaped-15;
debugger reaped0. Normal lifecycle remains unqualified and is owned by .16.1.
Never infer a blocked compiler file from its raw0/0 snapshot. No host security,
shared-cache or foreign-repository mutation is part of this reproduction.

## Plain replay repair readback checker (R0753)

The companion `plain_replay_source_identity.py` verifies preservation directly
against the retained DOC-0288 Git object, independently of local source banks:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/plain_replay_source_identity.py --from-git target/FRESH-plain-preservation/source.json
```

This current-checkout mode checks the named DOC0288/R0753 source pair, regenerates
the original producer under target and verifies all four original cases, body,
siblings and six complete Git states. All eight copied-source faults refuse.
Fresh receipts refuse overwrite; no stored patch, compiler or PG is required.
The no-argument mode remains a checkpoint checker for the exact R0753 checkout;
later sibling repairs intentionally refuse that mode. Neither mode qualifies
later production code or supplies a fresh native result.

Owner: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.2`.
`plain_replay_readbacks.py` preserves the exact reader qualified during DOC-0288;
its SHA-256 is `57ff25749080db7da6b3e85a7b2d11aebf8a95595416a1b7334f28817c158e43`.
The original baseline's real bad orders and declared copied-reader mutations
remain historical controls. The `plain-repaired` source profile reconstructs
exactly73 names:66 prior names, four original lifetime cases and three Shared
cases, with the authored all-pass rule and original sorted serialization. The
derived5499-byte catalog is untracked/ignored; it is never a source input. A
different checkpoint needs its own reviewed population rather than a live count
of future suites.

Prepare fresh source custody without native inputs:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py plain-repaired target/FRESH-plain-population/expected.json
```

Thirteen current generator sources plus paired data/receipt bind15 files. The
receipt authenticates named R0753 membership and original full output identity,
records `native_qualification:false`, and refuses missing/changed source/data/
self/provenance or existing output paths. It starts no compiler, listing or PG.

Use that checked receipt with the unchanged reader and complete raw command log:

```bash
python3 -B scripts/project_env.py python3 -B - target/peer_plain_replay_r0753/repair/pg_raw.log target/FRESH-plain-population/expected.receipt.json <<'PY'
import hashlib
import json
from pathlib import Path
import runpy
import sys

ROOT = Path.cwd()
base = ROOT / 'docs/tasks/artifacts/peer-collab'
sys.path.insert(0, str(base))
import expected_registry_sources as registries

source = json.loads(Path(sys.argv[2]).read_text())
expected = registries.verified(ROOT, source, 'plain-repaired')
reader_path = base / 'plain_replay_readbacks.py'
assert hashlib.sha256(reader_path.read_bytes()).hexdigest() == '57ff25749080db7da6b3e85a7b2d11aebf8a95595416a1b7334f28817c158e43'
reader = runpy.run_path(str(reader_path))
result = reader['native'](Path(sys.argv[1]), expected)
for row in result['readbacks']:
    reader['desired'](row)
print(result['summary'], 'all four bounded replay readbacks qualified')
PY
```

Rechecking retained raw output establishes no new PostgreSQL execution or full
current bank/source/closure qualification. Keep the original native custody
immutable; full historical build/native restoration remains separately owned.

The suite itself checks the three Shared cases. The independent reader checks
the four complete lifetime snapshots and exact unfiltered native population;
it does not claim provider dispatch, a node journal or a billing result. Full
runner output, held raw-log capture, source bank and sampled native closure
remain local historical custody. Canonical qualification and limits:
`docs/decisions/2026-10-22_plain-replay-retains-its-callers-coordination.md`.

DOC-0292 consumes the separate nine-suite adjacent confirmation on the same
507 recorded own inputs and three historical producers:220 exact prior named
outcomes pass, with zero failures/ignores/filters. All nine raw captures occur
once in the complete outer output; sampled native/port/cluster closure and the
public handoff check pass. Retained focused73/four bounded readbacks reconsume
through the unchanged reader above. The six modified parser fixtures are
explicitly synthetic controls, not additional PostgreSQL tests. Full local
custody: target/peer_plain_replay_r0753/adjacent/. The canonical record carries
the consumed tool status, output pins and scope; preserve the original baseline.

## Possible-duplicate replay original baseline (DOC-0293)

Named original: e2bed34c3f3ff0893ad52aa78b150758d97d24c0. Recover the original
experiment and its narrow source-preservation check without a stored diff:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_duplicate_replay_recipe.py target/FRESH-duplicate-replay/baseline.patch
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/duplicate_replay_source_identity.py --from-git target/FRESH-duplicate-replay/source.json
```

The authored R0756 source preserves the four original cases. The recipe excludes
later Shared-holder controls and restores only the three redundant borrows
removed at promotion, recovering all 723 lines/27,391 bytes. The exact 28,981-byte
published diff reproduces, SHA256
`893e1f2e1933e3e7f9746708f795e5c92addee1d8f42da203658f00f383c47a3`;
raw 28,982 bytes retain one extra context space. Six standalone Git operations
verify the complete suite/module states and deletion/recreation.

The checker uses regenerated controls for the named DOC0293/R0756 source pair,
keeps the 8,717-byte body and 27,391/27,388-byte original/promoted prefixes exact,
and refuses all eight copied-source faults. Its no-argument current-checkout
mode remains scoped to R0756; later changes refuse. Failed source checks remain
unqualified despite successful mechanics; existing receipts refuse overwrite.
The archive is untracked/ignored. Neither command compiles Rust, runs PostgreSQL,
mutates production source or qualifies later code. Fresh native results require
separately owned historical build/schema setup.

The original native run intentionally consumed101:75 passes/two desired races,
all73 prior names passing, no ignored/filtered cases. Its existing native
qualification and the repaired ordinary suite remain distinct from these
source-only receipts.

The `duplicate-original` source profile regenerates all77 original outcomes
from named DOC0292 sources and the authored four-case fixture. Its explicit
judgments preserve the queued/earlier-action failures, prior-then-new ordering
and all5844 original serialized bytes. The derived catalog is untracked/ignored.
`duplicate_replay_readbacks.py` checks the four structured snapshots,
including complete unknown/fresh holds, finite dimensions, reference window,
payload/cursor, authority/receipt and decision clocks. A repaired checkpoint
needs a different reviewed outcome population; this profile is not a live count.
The reader's13 copied state mutations and three synthetic protocol faults are
reader controls, not additional native tests. No provider, journal or billing
result is inferred from these stored fixtures.

Prepare fresh source custody without a native input:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py duplicate-original target/FRESH-duplicate-original/expected.json
```

Thirteen producer sources plus paired data/receipt bind15 files. Readback
recomputes the named source population and authored judgments, authenticates
complete data/canonical self bytes and refuses changed source/provenance or
existing destinations. The receipt records `native_qualification:false`.

For the retained original output, verify that receipt and the unchanged reader:

```bash
python3 -B scripts/project_env.py python3 -B - target/peer_duplicate_replay_r0756/command-1.log target/FRESH-duplicate-original/expected.receipt.json <<'PY'
import hashlib
import json
from pathlib import Path
import runpy
import sys

ROOT = Path.cwd()
base = ROOT / 'docs/tasks/artifacts/peer-collab'
sys.path.insert(0, str(base))
import expected_registry_sources as registries

source = json.loads(Path(sys.argv[2]).read_text())
expected = registries.verified(ROOT, source, 'duplicate-original')
reader_path = base / 'duplicate_replay_readbacks.py'
assert hashlib.sha256(reader_path.read_bytes()).hexdigest() == 'ee73c24d26c8a763de109fb23b42755f7f43ef998e969d91984a635c9b928041'
reader = runpy.run_path(str(reader_path))
result = reader['native'](Path(sys.argv[1]), expected)
for row in result['readbacks']:
    if row['order'] in ('Live', 'FreshRetired'):
        reader['desired'](row)
    else:
        reader['applied'](row)  # qualify the actual bad transition first
        try:
            reader['desired'](row)
        except AssertionError:
            print(row['order'], 'desired contract refused on original')
        else:
            raise AssertionError('the named original race was not reproduced')
print(result['summary'], 'two positives and two unsafe-original readbacks qualified')
PY
```

These source/input and retained-readback commands start no PostgreSQL process
and establish no new native outcome or full current bank/source/closure signoff.
Keep the old native custody immutable; historical build/native replay remains
separately owned. The repaired80-name profile has a distinct all-pass rule.

All507 original inputs are restored after six public replay operations, and the
temporary Rust module is absent. Complete local custody remains under
target/peer_duplicate_replay_r0756/, including the actual stopped fixture at
target/pg-tests/run-mlo1zi8n. Canonical scope and native closure:
`docs/decisions/2026-10-23_possible-duplicate-replay-caller-coordination.md`.
R0756 owns the immediate repair after the clean baseline commit.

## Possible-duplicate replay repair checkpoint (R0756)

Owner: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.3.2`.
`duplicate_replay_source_identity.py` checks this repair against DOC-0293's
committed original659375f8, independently of the local source bank:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/duplicate_replay_source_identity.py --from-git target/FRESH-duplicate-repair-preservation/source.json
```

This current-checkout mode regenerates the narrowed producer under target and
checks the named DOC0293/R0756 source pair. It preserves the original8717B
decision body, surrounding siblings/API/exports and27391B four-case prefix,
then checks the27388B promoted prefix after exactly three declared redundant
path-borrow elisions. Request type, payload and assertions remain unchanged;
no lint suppression is added. Six complete Git states and all eight copied-source
faults pass their intended checks. Fresh receipts refuse overwrite. No stored
patch, compiler or PG is required. The no-argument mode remains a checkpoint
checker for the exact R0756 checkout; later sibling repairs deliberately refuse
it. These historical source checks supply no new native result or qualification
of later production code.

The `duplicate-repaired` source profile reconstructs this checkpoint's80 names:
prior73, four original lifetime cases and three compatible Shared-holder cases,
with the authored all-pass rule and original sorted serialization. All6126
serialized bytes remain exact; the derived catalog is untracked/ignored. The
original77 profile retains its separate two-failure rule. The narrowed patch
regenerates separately and `duplicate_replay_readbacks.py` remains unchanged.

Prepare fresh source custody without native inputs:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py duplicate-repaired target/FRESH-duplicate-repaired/expected.json
```

Thirteen producer sources plus paired data/receipt bind15 files. Readback
recomputes named R0756 membership and the all-pass rule, authenticates complete
data/canonical self bytes and refuses missing/changed source/provenance or
existing destinations. The receipt records `native_qualification:false`.

Check retained raw output with that receipt and the unchanged reader:

```bash
python3 -B scripts/project_env.py python3 -B - target/peer_duplicate_replay_r0756/repair/final/native/command-1.log target/FRESH-duplicate-repaired/expected.receipt.json <<'PY'
import hashlib
import json
from pathlib import Path
import runpy
import sys

ROOT = Path.cwd()
base = ROOT / 'docs/tasks/artifacts/peer-collab'
sys.path.insert(0, str(base))
import expected_registry_sources as registries

source = json.loads(Path(sys.argv[2]).read_text())
expected = registries.verified(ROOT, source, 'duplicate-repaired')
reader_path = base / 'duplicate_replay_readbacks.py'
assert hashlib.sha256(reader_path.read_bytes()).hexdigest() == 'ee73c24d26c8a763de109fb23b42755f7f43ef998e969d91984a635c9b928041'
reader = runpy.run_path(str(reader_path))
result = reader['native'](Path(sys.argv[1]), expected)
for row in result['readbacks']:
    reader['desired'](row)
print(result['summary'], 'all four bounded duplicate-replay readbacks qualified')
PY
```

These source/input and retained-reader commands start no PostgreSQL process
and establish no new native outcome or current full-bank/source/closure signoff.
Prune's two bounded setup entries independently consume checked predecessor
custody with22 producer sources/24 bound files; their collector/qualifier guards
retain the full native prerequisites. Old banks stay immutable.

The suite checks Shared compatibility for Human, same-tenant Role and foreign
Role callers. The independent reader checks full lifetime/reservation snapshots
and exact unfiltered outcomes. The first native80 and all four readbacks qualify; the
exact prior73 outcomes pass, and six copied-output parser faults refuse without
changing the actual raw. These are not additional native outcomes. Strict lint
signoff has passed on the normalized fixture. First strict101 exposed the three
inherited borrows; final native80/four readbacks and fresh library293/four
unchanged default ignores (all297 names exact) qualify. Final component/native
signoff and public handoff pass. Broader adjacent confirmation remains separate.
Final custody is under the final/ subdirectory.
Local custody:
target/peer_duplicate_replay_r0756/repair/. The canonical record above retains
the original failure and the boundary excluding provider, journal and billing
claims.

## Native handoff visibility control (R0754)

`handoff_visibility_native.py` exercises the public checker in a context with
native process/open-file access. It requires an initially clean census, runs
the existing real-process self-test, holds a repository file in a child whose
command names no checkout, requires that child to block handoff, then consumes
its normal exit and requires clean handoff. Complete observations, source pins
and the producer hash are retained in an exclusive on-volume run directory.

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/handoff_visibility_native.py
```

`--hold-for-control` additionally keeps the holder alive for at most45s after
printing HOLDER_READY. During that window a separate restricted invocation can
be bracketed by native PID/start observations; touch `release` inside that
unique run directory afterward. active_native.json in the custody parent names
the run and its holder, and is a retained coordination record, not evidence that
the holder remains alive later. Verify its lifetime before using it. The
producer closes/reaps the holder on failure and stops owned command groups if
Python command supervision is interrupted. It never changes host permissions
or kills unrelated jobs. Source and bounded qualification:
`docs/decisions/2026-10-22_handoff-census-requires-process-visibility.md`.

## Possible-duplicate replay adjacent confirmation (DOC-0294)

Nine public suites pass220/exact prior names on unchanged R0756 source508/
history19. Full nine raw captures occur once in146414B outerbe95ba02; separate
focused80/four bounded snapshots, strict/library293+4 exact297/fmt reconsume.
Native683 identities absent/62694 refuses61/cluster removed/known visibility0.
One copied parser positive/six synthetic faults qualify; not extra native tests.
Actual exits, producer/evidence pins and full hashes: target/peer_duplicate_replay_r0756/adjacent/final_verified.json.
Canonical: docs/decisions/2026-10-23_possible-duplicate-replay-caller-coordination.md.
No historical producer, reader or expected population is changed.

## Prune caller-lifetime checkpoint (DOC0299)

Producer, reader and replay instructions:
`docs/tasks/artifacts/peer-collab/prune-baseline.md`.
Only the four prune orders are specialized from the unchanged R0747 archive;
current-original qualification and the later caller/range repairs have separate
owners under `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4`.
