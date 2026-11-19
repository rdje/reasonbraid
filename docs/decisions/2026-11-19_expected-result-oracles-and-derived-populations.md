# Expected-result oracles and derived populations

- Date: 2026-11-19
- Status: all ten reviewed catalog outputs untracked/ignored after focused producer/consumer and permanent-absence checks; authored judgments and recipes retained; full historical verification remains separately owned
- Owner: GENERATED-ARTIFACTS.3.2.4
- Authority: GENERATED_ARTIFACTS.md; director's source-only rule

## Decision

Preserve authored outcome rules and test sources. Regenerate the catalogs of
test names, result maps, summaries and native fingerprints that those rules
consume. An expected-result file can contain both kinds of information; using
it as a reader input does not make its derived population an authored source.
Do not rename, encode or declare an existing generated catalog canonical to
retain it in Git.

The ten historical JSON files below all contain derived membership. Seven flat
maps also carry authored outcome judgments: ordinary prior/promoted controls
must pass, while seven specifically named original counterexamples must fail.
Those judgments survive as explicit recipe inputs alongside the original Rust
assertions. The library's new range-edge unit must pass; its prior four ignored
outcomes come from the authenticated prior corpus, not a new ignore rule.

No JSON is removed by this classification. Each migration must preserve its
authored inputs, replace actual writers and readers together, pass focused
checks and consume the real regeneration result before untracking the output.

## Reviewed dispositions

Paths in this table are beneath `docs/tasks/artifacts/peer-collab/`.
Introducing units are historical provenance, not fresh qualification.

| JSON file | Introducing unit | Derived population and retained intent | Migration owner |
| --- | --- | --- | --- |
| plain_replay_expected_results.json | R0753 | 73 names; authored all-pass rule and sorted serialization preserved by source recipe. Documented reader consumes checked paired target custody; derived catalog untracked/ignored. | .4.4.3.1 complete with focused source/retained checks; historical replay .4.1 |
| duplicate_replay_baseline_expected_results.json | DOC0293 | 77 names; two authored queued/earlier-action failure judgments and original ordering preserved. Documented reader uses checked target source custody; derived catalog untracked/ignored. | .4.4.3.2.1 complete with focused source/retained checks; historical replay .4.1 |
| duplicate_replay_repaired_expected_results.json | R0756 | 80 names; authored all-pass rule. Documented reader uses13/15 checked source custody, prune consumers22/24; catalog untracked/ignored after permanent-absence checks. | .4.4.3.2 complete with focused checks; historical replay .4.1 |
| prune_baseline_expected_results.json | DOC0299 | 84 names; two failure judgments/order preserved. Repair bank/qualifier22/27 and retained controls16/23 use checked source custody; test uses a fresh original pair. Catalog untracked/ignored after permanent-absence closure. | .4.4.3.3.2 complete with focused checks; historical replay .4.1 |
| prune_repaired_expected_results.json | R0757 | 87 names; all-pass rule preserved. Documented retained reader/repair consumers22/27 and adjudication predecessor26/28 use checked custody; catalog untracked/ignored after permanent-absence closure. | .4.4.3.3 complete with focused checks; historical replay .4.1 |
| prune_window_expected.json | DOC0302 | 19 names/1114 bytes; three authored duration/date/store failure judgments and original order preserved. Checked expectations21/24 bind all five consumers; retained16/24 preserves seven states/15 faults. Catalog untracked/ignored after permanent-absence checks. | .4.4.3.4 complete with focused source/retained/frozen checks; historical replay .4.1 |
| adjudication_repaired_expected_results.json | R0759 | Historical fixture writer combines87 prior names and seven promoted/Shared cases into94 expected passes. Maintained writer/controls/PG use the source-derived checked target pair; generated catalog is untracked and ignored. | .4.4.1/.4.2 complete with focused checks; full historical replay remains .4.1 |
| prune_adjacent_expected_results.json | DOC0301 | Eleven suites/260 names from nine authenticated raw populations and two named source populations; all metadata regenerates exactly. The generated catalog is untracked/ignored after complete scoped producer/consumer closure. | .4.4.2 complete with focused checks/eight permanent-absence commands; historical replay .4.1 |
| prune_window_repair_expected.json | R0758 | Writer derives PG21/28/87 from named sources/all-pass rules; seal/qualifier/PG collector/retry authenticate checked custody and exact suites. Derived catalog is untracked and ignored. | .4.3 complete with focused checks; historical replay .4.1 |
| prune_window_repair_library_expected.json | R0758 | Writer authenticates retained297-name raw and declared new unit, producing exact298 names/native metadata; seal/qualifier/PG/retry use paired custody. Shared Rust/adjudication use checked library/source custody; derived catalog is untracked and ignored. | .4.3 complete with focused checks; historical replay .4.1 |

All owner suffixes refer to GENERATED-ARTIFACTS.3.2. The table records current
completion and pending consumers; full writer/consumer inventories remain part
of their implementation leaves, including producer fingerprints and copied instruments.

## Source and input checks

Each file has one introducing commit and no later content change in current
history. Review of introducing Python sources and consumers shows the historical
adjudication and prune-window writers explicitly serialized derived registries
beneath docs. The adjudication writer/readers and prune-window writer now use
checked target custody; all reviewed consumer migrations are complete with
focused checks.
The baseline composer likewise derives prune's map. Several
other flat maps have no retained writer in their introducing changes; their
canonical records identify frozen native populations. Absence of a maintained
writer is not evidence of authored membership.

A read-only source probe enumerates registered test functions from named own
Git sources, using the existing Rust comment/string mask and original fixture
recipes for temporary baseline cases. It reproduces membership and outcome
values for all seven flat maps without reading their catalogs as producer
inputs. The only non-pass declarations are the seven original failure cases.
Four maps also reproduce byte-for-byte with global name sorting. The three
baseline files instead serialize sorted prior names followed by sorted original
experiment names; their exact roundtrip ordering is independently checked.
The maintained foundation now implements those source profiles through
`docs/tasks/artifacts/peer-collab/expected_registry_sources.py`. All seven
actual CLI profiles pass with all old catalogs absent together: exact original
bytes, 514 names and seven retained failure judgments. No native outcome is
inferred from that source result.

For example:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py adjudication-repaired target/FRESH-expected/adjudication.json
```

The target JSON contains the registry; the paired
`adjudication.receipt.json` and matching JSON stdout identify the selected
profile, complete authored inputs/overlays and thirteen unchanged producer
sources. Both paths must be fresh and ignored. The receipt explicitly records
`native_qualification: false`. Failed generation retains an unqualified receipt,
even if data already exists. Readback recomputes the source/rules, checks exact
output bytes and authenticates the canonical paired receipt. Changed profiles,
provenance, producers, files, links or receipt bytes refuse.

This is a bounded source grammar, not Rust compilation or native discovery.
It masks comments/strings, follows reviewed external modules in the owned
server crate and refuses unsupported inline, conditional, ignored, nested,
cyclic or ambiguous forms. Explicit path attributes resolve relative to their
containing source directory, as specified by the
[Rust Reference](https://doc.rust-lang.org/reference/items/modules.html#the-path-attribute).
Nested implicit modules beneath a path-loaded module require separate review;
ordinary nested file modules use the reviewed file/directory alternatives.

Required local inputs currently exist and match:

- The prior library record and its 24,667-byte raw log authenticate all 297
  unique outcomes; appending the declared new unit reproduces the 298-name map.
- The adjudication baseline record has 91 outcomes. Excluding its four original
  experiment cases yields the exact 87-name prune predecessor.
- All nine adjacent prior logs match their complete recorded byte/hash pins
  and the existing framed reader's names/results. DOC0301's two declared source
  files match their full pins and exactly supply the other 12/28 names. The
  eleven populations total 260.

An initial availability probe used a one-line result regex and missed two
node-enrollment tests that emit intervening diagnostics. Full raw identity
matched; the existing attributed multiline reader resolves all nine logs.
That was an analysis-probe limitation, not a product or historical-result
discrepancy. No reader guard is relaxed.

The ignored working reports are under
`target/expected-json-classification-2tdus2u4/`: inventory/introduction source
mentions, source-membership feasibility, historical ordering and available
native inputs. Keep concise conclusions here; reports and raw logs stay out
of Git. Availability today does not guarantee public historical replay. Missing
retained inputs must refuse honestly under GENERATED-ARTIFACTS.4.1 historical
restoration; no population or native success may be invented.

## Delivery order and limits

Source foundation .4.4.1 and adjudication writer/control/PG migration/removal
.4.2 are complete with focused source/custody checks. The catalog is untracked;
all three bounded commands pass with permanent absence. Prune-window's actual
writer .4.3.1 is complete: both exact outputs regenerate with five catalogs and
the derived prior library record absent, using18 producer sources and the
authenticated raw input. Prune-window .4.3.2 binds PG/library/original-window
custody (24 sources/33 files), preserving original predicates and checking the
original18-statement collector with one pre-run guard. Retry requires the same
expectation receipt. Shared Rust .4.3.3 is complete with focused checks: exact
named DOC0305 prefix plus the declared outer entry bridge, all three original
gate function texts and fifteen falsifiers unchanged. Version-2 shared custody
binds27 sources/31 files and the checked library map in both native seals.
Window entry and all adjudication native readback stages authenticate custody;
adjudication additionally checks independent PG archive/registry custody.
Actual bounded window/adjudication preflights and retained controls pass with
old catalogs absent. Decorated/async override gaps in the initial function
selector were reproduced and fixed before integration. No controller/Cargo
invocation or fresh native qualification follows; old banks stay immutable.
Both repair outputs are untracked and ignored after .4.3.4; actual writer,
qualifier, both Rust preflights and retained controls pass with permanent absence.
All ten reviewed catalogs are now untracked/ignored after checked consumer
closure, including original window19 under .4.4.3.4. Adjacent foundation .4.4.2.1
now reproduces the exact23635-byte/260-name plan from nine authenticated raw
inputs and named DOC0301 source populations (four source files including shared
support). Fifteen producer sources/26 bound files and canonical paired custody
verify; actual catalog-absent command and six controls pass without native work.
Freeze/qualifier and collector now consume checked custody (20 preparation
sources/36 scoped provenance files,37 full native files), preserve the original
eight observers explicitly
and authenticate before native readbacks. Original native/focused predicates
remain exact. Six controls and both catalog-absent bounded commands pass.
Collector .4.4.2.2.2.1 preserves all17 native statements/helpers with only the
declared guard/return bridge and fixed main delegation;18 source inputs/30 files
bind its checked source/plan receipt. Six collector/six freeze controls and three
actual catalog-absent preflights pass without native execution. Retained controls
.4.4.2.2.2.2 now bind16 sources/28 files, nine authenticated raw logs and two
explicit synthetic populations while conserving the original eight-fault block
and native/focused predicates. Retained-only custody refuses full native joins;
those require full controls, original focused87 evidence, current population
sources and the identical checked plan receipt with every control/report pin.
Shared first-nine selection and downstream joins .4.4.2.2.3 now project the
original nine-suite220 map through fresh version2 custody:20 sources/32 files,
including four complete original collector/qualifier module bridges with only
the declared import/post-bank guard. Both preparers replace disk/dedicated old-
JSON Git reads, bind the same map/provenance and expose bounded modes. Native
entry/qualification validate before setup/old evidence; original prerequisites,
adjudication scope inverses and independent Rust custody remain. Twelve focused
controls and three actual catalog-absent commands pass without old-bank mutation
or new native proof. Historical window correction stays frozen, with replay
restoration separately owned. Adjacent catalog removal .4.4.2.3 is complete:
all eight bounded commands pass with permanent absence, preserving exact23635
bytes/260 names, nine protected files and all scoped custody. The complete
460-line staged deletion matches HEAD and both independent local witnesses;
the old destination is explicitly ignored. No history purge or native replay
is inferred from tip removal.
Plain-replay .4.4.3.1 also removes its5499-byte/73-name map after migrating the
actual documented reader to checked13-source/15-file paired custody plus the
unchanged reader hash. Actual producer/retained-reader commands pass with
permanent absence; data/self tamper refuses and23 selected old reader/raw/JSON
files remain unchanged. Full historical/native replay remains separately owned.
Original duplicate .4.4.3.2.1 similarly removes its5844-byte/77-name map after
the actual documented producer/reader passes without it: both positives and
both unsafe-original states qualify, then the desired contract refuses the
two races. Two authored FAIL judgments/order remain; paired data/self tampering
refuses and28 protected reader/raw/JSON files remain unchanged. These focused
source/retained checks supply no new native result or full historical replay.
Repaired duplicate .4.4.3.2.3 removes its6126-byte/80-name map after actual
documented producer/retained-reader and both prune setup entries pass with
permanent absence. The reader stays unchanged; all four desired snapshots pass
with paired13/15 source custody, and downstream prune retains22/24 custody.
Paired data/self corruption refuses. No new native or full historical result
is claimed; old banks remain immutable.
Original prune .4.4.3.3.2 also removes its6383-byte/84-name map after migrating
the final test comparison to checked source custody and verifying the actual
retained/repair-expectation/both setup entries with permanent absence. Both
authored failure judgments/order remain, and no old native/control bank is
rewritten. Full historical replay and the old restored-verifier/report join stay
separately owned.
Repaired prune .4.4.3.3.4 removes its6632-byte/87-name map after the actual
documented producer/reader and downstream adjudication source entry pass with
permanent absence. Four lifetime/three Shared snapshots and ten copied Shared
refusals pass under unchanged readers and the full-pinned original raw. Data,
inner/outer receipts and a private damaged raw copy refuse; old banks stay
immutable and no fresh native result is claimed.
Original window .4.4.3.4 removes its1114-byte/19-name map after all current
consumers close. Standalone/source-custody, retained reader, frozen observer and
final source commands pass with permanent absence. All three authored failures,
seven original states/15 copied faults, four frozen V1/V2 images/five source
faults and18 source Git states remain. Expectation custody binds21 sources/24
files across five complete consumer bridges, retained custody16/24. Physical
data/pair/self corruption refuses; six historical default entries refuse before
mutation and54 selected old/source files stay unchanged. Old native banks and
full historical limits remain strict. The producer reads no old generated JSON
blob from Git; deletion leaves historical blobs for separately owned remediation.

This classification establishes input/source provenance and reconstruction
feasibility. It runs no compiler, PostgreSQL fixture, provider or new native
suite and requalifies no old full bank, closure or historical checkpoint.
Original expected failure judgments, focused repairs and deferred complete
verification remain distinct. Publication remains held by artifact/history
remediation and the required later full clean checkpoint.
