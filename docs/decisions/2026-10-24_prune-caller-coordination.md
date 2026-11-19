---
answers:
  - How does inbox prune retain its caller's authority through commit?
  - Which prune decision and retention behavior does the caller repair preserve?
  - Which native and source checks qualify the prune caller repair?
  - Which adjacent suites qualify the prune caller repair?
---
# Prune caller coordination

- **Type:** qualified caller repair and adjacent confirmation; range validation pending
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.4
- **Repair:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.2 / R0757
- **Adjacent confirmation:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.3 / DOC0301
- **Date:** 2026-10-24
- **Named predecessor:** `acc737450534e13219e241d8576c3763e54e70c0`

## Original premise

DOC0299 qualifies the current-original writer's two caller-retirement races:
82 native passes and exactly two desired failures, with four complete bounded
stored-state readbacks. A grant issued independently by target A for caller B
stays active after B's own tenant retires that role. The original writer retains
only A's Shared guard. A queued request can therefore prune after retirement
commits, and retirement can overtake an earlier admitted prune held at its
effect write. The immutable baseline and its limits remain in
`docs/decisions/2026-10-24_prune-caller-retirement-baseline.md`.

## Bounded caller change

Prune uses the same minimal principal-route contract as the already repaired
inbox writers. A role first discovers enrollment/retirement tenant IDs under
the target's Shared guard, without decoding foreign policy. The final guarded
transaction acquires the target and each distinct caller scope in Shared mode,
ordered and deduplicated by the existing transaction layer. A Human keeps its
direct target acquisition. Routing and the final operation share one15-second
budget rather than each receiving a fresh full budget.

After guard waits, the transaction reloads the route and checks enrollment and
scope coverage, then checks role retirement before admission. Private PruneError
preserves transaction errors and commit uncertainty. Its typed retired-principal
refusal maps to403 and a changed binding maps to409 with inspection guidance;
neither invents an authorization receipt. The HTTP handler is byte-exact. The API module adds only the separate error
conversion before it.

The original post-guard clock/admission/decision/deletion/count/effect/result
body is7653B/SHA256
`9da559adbb4df759fc552781f305ac9c6a780ad6e876f5e5bc7dcccfbd01459b`.
It remains byte-exact, as do the preceding/following writers and HTTP siblings.
This caller change preserves the three retention classes, quarantine evidence,
window behavior, tenant binding, result fields and audit semantics.

## Source and native qualification method

The four permanent lifetime controls begin with the exact24646B DOC0299 module,
SHA256 `5562cea422d6786227bda5b096229d329c35b67c75e6aba3991ec6a3a99fbc5f`.
Three appended controls exercise Human/same-tenant role/foreign-role requests
while the relevant canonical Shared guard is held. Complete target, selected
source/parent, admission/effect clocks, receipt and tenant epochs are emitted
for an independent reader. No test assertion or lint suppression is weakened.

The historical source instrument reconstructed the immutable narrowed producer
through four public Git check/apply/reverse operations in an exclusive same-project
proof directory. It verified the original body, surrounding writers, HTTP source,
re-export change, ordinary registration and original four cases. Eight copied
source faults refuse. Frozen519 direct/runtime inputs and19 earlier archived
producers remain separate from the new baseline archive. The expected current
population is87 names: all80 older controls plus four matched lifetime and three
Shared-compatibility controls. The actual native run passes all87 names with zero failures, ignores,
filters or warnings. The original84 outcomes and repaired87 expectations stay separate.

The complete raw native command must occur once in the captured outer output.
The unchanged lifetime reader must qualify both original unsafe states and all
four desired repaired states; the Shared reader checks three complete snapshots
and rejects ten copied faults. Five copied completion faults refuse. Required
actual exits, native process/socket closure and successful public fixture removal
precede sequential strict all-target server Clippy, exact prior library results
and workspace formatting. Pending qualifiers refuse2.

The current preparer also exposes --expectations-only target/FRESH/source.json.
It regenerates original84/two authored failures and repaired87/all-pass maps
from named source recipes, retaining exact6383/6632 bytes and their distinct
ordering. Canonical outer and paired receipts bind22 producer sources/27 files;
readback checks source membership, judgments, full data/self identity and the
complete original R0757 collector AST. Only one declared import and an immediate
post-bank guard are permitted; changed native commands, process launch, exit,
missing/moved guard or extra statements refuse. Full preparation carries that
custody into new banks. Collector and qualifier verify it, exact repaired suites
and every required producer pin before setup/output or raw use; qualification
uses the separate checked original map for its unsafe-state controls. Old banks
remain immutable and refuse missing custody. Native/input/archive/raw/Shared/
sibling/completion requirements remain. Both prune catalogs are untracked/ignored
after checked consumer closure and fresh original retained-control migration.
The guide's repaired-reader example verifies22/27 source custody, unchanged
lifetime/Shared/foundation reader hashes and the complete870063-byte raw before
checking87 all-pass names, four lifetime/three Shared snapshots and all ten copied
Shared refusals. Actual
documented producer/reader and adjudication source preparation pass with permanent
catalog absence; damaged data/inner/outer receipt or private raw copy refuses.
Old banks/logs/reports stay immutable. These source/retained checks renew no
native result or full current/historical bank signoff.

**Historical R0757 verification:** native driver3248/public runner consume0. All87 names,
four desired lifetime and three Shared snapshots qualify; all80 prior names and
the prior plain/possible-duplicate snapshots pass. Ten copied Shared state faults,
three framing faults and five completion faults refuse. The same reader still
identifies both exact unsafe original orders. Full870063B command output occurs
once in870391B outer output. Native546 sampled identities absent, port53717
refuses61 and the successful fixture is removed. Strict all-target server Clippy
passes with -D warnings, library regression
passes293 with four unchanged default ignores and all297 prior named outcomes
exact, and workspace formatting passes. Tool7796 consumes0; final signoff joins
all actual exits, complete output/source/observer pins and native closure on the
same519 runtime inputs. Cargo reports38m10s compilation/169.35s native tests;
this establishes no whole-delay cause.

Raw command SHA256: `5b6122311abcde34f9beab2a9ab5c8f0d7b0684a90dd0304214a4b2e2c2f9a80`.
Outer output SHA256: `eee193bddf98ebc1da7ba8679b0aa1ad971536d6c96bfce34f03b3e0fbc31b30`.

Tracked replay and qualification instructions: `docs/tasks/artifacts/peer-collab/prune-repair.md`.
Generated custody: target/peer_prune_r0757/repair/.

## Adjacent confirmation

The maintained adjacent preparer now regenerates its separate prune archive
from authored source instead of reading that generated Git blob in its generic
archive loop. Its current --source-only mode, documented in
`docs/tasks/artifacts/peer-collab/prune-adjacent.md`, reproduces all26036 bytes
and six complete Git states without old native banks/logs. Full preparation
retains source519/history20/prior220 checks and stores the regenerated prune
entry under ignored target storage, with explicit source fingerprints. The
other nineteen historical-input prerequisites remain separately owned. The
freezer now binds regenerated archive custody, writes the manifest under target
and records its path/fingerprint; the verifier follows that current bank path.
Its --source-only mode now reproduces all23635 original plan bytes through the
checked source/input recipe, requiring nine full-pinned raw inputs and named
DOC0301 populations. The standalone producer remains available in the guide;
its15-source/26-file paired custody contains four named source files including
support modules. Freeze preparation checks20 current sources; scoped provenance
binds36 files and full native provenance binds37 including the full control
report, preserving the exact original eight observer names.
This replaces ambiguous prefix discovery that counted the new support helper
as a ninth observer. Every original native population/closure/reader-fault
prerequisite remains and the actual population must match the checked plan.

Qualifier --expectations-only regenerates and authenticates the plan without old
native banks. Full qualification checks the source receipt, exact suite map,
manifest descriptor and complete plan/collector source custody before native
readbacks. Native/focused predicate source remains unchanged, as do full
source/raw/completion/closure requirements. Six focused controls and actual
catalog-absent writer/qualifier preflights pass with no new native result.
Failure stays unqualified; old banks remain immutable and refuse missing current
custody. Downstream window/adjudication selectors now bind checked first-nine
version2 custody and complete original module guards before native setup or old
evidence. The derived catalog is untracked/ignored after all eight bounded
commands pass with permanent absence; exact23635-byte regeneration and strict
retained inputs remain. These source/input modes are native_qualification:false; the native
results below remain historical.

The collector now imports without native I/O or jobs and exposes its own scoped
--expectations-only command. Its source contract checks all17 original native
statements against named DOC0301, exact undecorated helpers, the original imports
plus custody dependency and a complete fixed main delegation. Only one post-bank
custody guard and terminal return bridge are allowed. Fresh source/plan custody
binds18 sources/30 files; both native freeze and qualification require that same
checked pair before setup/readbacks. Six collector and six freeze controls plus
three actual catalog-absent preflights pass with no compiler/PG/observer run.
All original native predicates/prerequisites and immutable old banks remain.

Reader controls now import safely and expose --retained-controls target/FRESH.
They bind16 sources/28 files, all nine authenticated raw inputs, two explicitly
synthetic source populations and the complete original eight-fault AST block.
Native/focused reader declarations and source remain exact. The canonical report
refuses overwrite and failed preparation stays unqualified. Retained mode cannot
satisfy native freeze/launch/qualification: each requires full-mode controls,
exact current population sources, original focused87 evidence and the same
checked plan receipt with complete control/report producer custody. This retains
the original focused prerequisite without rewriting old proof or inventing a
new native outcome.

DOC0301 consumes native97620/public runner0 without an observer error. Eleven
unfiltered suites pass260 exact named outcomes: node_enrollment26,
node_channel60, node_replacement2, retirement34, authority22,
authority_transaction16, command_api46, command_ordering7, mcp_write7,
node_inbox12 and node_work28. The nine earlier suites preserve220 names and
outcomes. The two added suites cover existing prune refusal/acknowledgement,
expired/revoked grant clocks and dispatch integration under their fixture limits.

Before that run, actual public Cargo listings name all12/28 added tests,
independently matched to their root declarations. Metadata tool4473 consumes0;
four copied registry faults refuse and532 sampled metadata identities close.
This listing does not execute the tests. The fresh public runner uses its
normal workspace preparation and retains every complete per-suite raw log.
All eleven occur once in156929B outer output, SHA256
`4775f423d39202c85c8fcd49901b5cdd0c2f38eb6fc881027ad3e2443f9fefa1`.
There are no warnings, failures, ignored or filtered tests. Eight copied output
faults reject lost/changed names, bad statuses, incomplete/duplicate summaries,
wrong counts and warnings.

All519 runtime inputs match Git2fe5fa14 exactly;20 baseline archives remain
exact, including the separate prune producer. The focused87, four lifetime and
three Shared observations plus all297 library names and strict/fmt results are
reconsumed separately on unchanged runtime inputs. They are not added into the
fresh260 population. Native closure joins the metadata and PG sampled cohorts:
1123 identities absent, own process/known repository descriptor visible,
port56805 refuses61 and the successful fixture is removed. No final stopped
receipt or exhaustive process history is claimed.

The first evidence join refuses a tuple/list summary mismatch in its new
focused helper. Exact V1/V2 functions on the real retained output reproduce
that failure and prove identical parsed values after JSON normalization. The
corrected boundary and JSON-roundtrip check pass. Original bank/V1 source and
failure are preserved; a separate qualified observer bank changes only the
verifier and its control pins. The native/test inputs and all semantic outcome
checks remain unchanged. Replay and instruments:
`docs/tasks/artifacts/peer-collab/prune-adjacent.md`.
Custody: target/peer_prune_r0757/adjacent/.

## Corrections and limits

The authority chapter's two-class retention summary originated at41d9f2fd;
b01d3b9b added a third class below it without updating that sentence. The book
now names all three existing classes and receipt fields, using acknowledgement
state directly. The SQL has no offered_at predicate for the unacknowledged
classes, so the text does not infer physical delivery from a missing receipt.
This is a source-derived definition, not new offered-row native qualification.
The original SQL and
retention behavior are unchanged by this correction.

The actual Human Shared observation begins after the harness's test-name prefix
on the same line. The initial column-zero reader misses it and the qualifier
refuses1. The corrected reader changes only that framing expression; all state
predicates remain byte-exact. Actual prefixed and unprefixed copies agree, and
missing/duplicate/malformed records refuse. The actual native bank and exact v1
observer are retained; a separate qualified-observer bank changes only that
reader pin, preserving all519 runtime and19 earlier producer identities. The
Git-based builder reproduces this qualified bank exactly. No Rust rerun is
inferred or needed for this observer-only correction.

The first source proof used a mislabeled0756 output directory in this same
repository; the label was corrected before final verification/freeze. Initial
Git-based reconstruction counted the new archive among the earlier producers
and refused; excluding it reproduces the exact frozen bank. Both initial logs
remain. One bounded native compiler sample collected its interval but timed out
in reported symbol processing, leaving no stack file; only the diagnostic was
terminated/reaped and the required compiler identity was preserved. Existing
P2 host/build-delay ownership retains that investigation; no whole-delay cause
is inferred.

Very large retention-window validation remains a separate child before
prune-parent closure. The stored fixture has NULL work-admission
metadata and establishes no provider invocation, runnable dispatch, node journal
or billing result. No dependency, schema, roadmap or macro qualification change.

## Later range checkpoint

DOC0302 separately qualifies three uncontrolled original window outcomes and
seven complete HTTP/state/recovery cases, restoring all original runtime inputs.
The caller qualification above is unchanged. Range evidence and the owned
checked repair: `docs/decisions/2026-10-24_prune-window-baseline.md`.
