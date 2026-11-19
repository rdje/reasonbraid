---
answers:
  - How are extreme inbox-prune windows reproduced before repair?
  - What distinguishes a controlled prune-window refusal from a handler panic or storage error?
---
# Original prune-window qualification

- **Type:** original public HTTP checkpoint; checked repair separately owned
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.1 / DOC0302
- **Date:** 2026-10-24
- **Named original:** `9adcbfa8c0d0ad66c2155def2884bbacd12b1c45`

## Contract and source premise

The JSON request accepts an `i64` age. The current original admits an eligible
administrator, refuses a negative age, then calls unchecked duration construction
and timestamp subtraction. The caller-lifetime repair deliberately preserved
that body. Scoped blame traces the negative check and unchecked calculation to
55d5f9edf,2026-09-12; the caller repair did not introduce them. This checkpoint
measures range behavior separately from its already
qualified caller ordering and three retention classes.

The lockfile pins Chrono0.4.45. Its public
[TimeDelta contract](https://docs.rs/chrono/0.4.45/chrono/struct.TimeDelta.html)
documents a finite duration range, a panicking seconds constructor and a checked
alternative. Its public
[DateTime contract](https://docs.rs/chrono/0.4.45/chrono/struct.DateTime.html)
also distinguishes checked subtraction from an overflowing subtraction.
[PostgreSQL16 timestamp types](https://www.postgresql.org/docs/16/datatype-datetime.html)
have their own finite range. Its
[Julian-date description](https://www.postgresql.org/docs/16/datetime-julian-dates.html)
distinguishes Julian and Gregorian calendar dates and its midnight-based Julian
input. A broad range-table year is insufficient to invent an exact lower bound.
The native fixture reports its Julian-zero date and UTC epoch; exact repair
boundary acceptance must be verified separately.

The transaction runner uses a connection lease that closes an unconfirmed
connection on unwind. No transaction leak is established by reading the unchecked
arithmetic. Actual response, persistent state and recovery determine the impact.

## Reproducible bounded method

Seven cases exercise negative, zero, ordinary, supported-large, duration-overflow,
date-overflow and database-unsupported ages through the public HTTP endpoint.
The supported-large case is86400 seconds relative to two-hour-old fixture rows;
it checks a valid no-op, not the upper acceptance boundary.
Each owns a human administrator and a stored inbox with one old acknowledged
row and one old acknowledged quarantined row. The first request and a valid
60-second follow-up each have full bounded target, authority source, admission,
effect and receipt readbacks. Whole unaffected fields and tenant epochs must
remain exact. These fixtures establish no node execution, provider, journal or
billing result.

Before mutation, public Git objects freeze the519 original runtime inputs and20
historical archives. The temporary registration/module is a two-path archive;
public apply/reverse/reapply reconstructs it in a same-project proof directory.
The public PostgreSQL runner and cleanup policy remain unchanged. Complete raw
command descriptors and a sampled native cohort are retained. A generic error
cannot qualify a panic or storage failure: the independent reader ties each
diagnostic to its request, checks the exact native names and full state, and
rejects damaged copies. The actual consumed tool exit, native closure and public
source restoration are required before checkpoint completion.

The original source now also regenerates from authored R0758 with
`prune_window_recipe.py`; current command and limits are in the guide below.
Guarded removal of later receipt/state helpers and BC/binary-codec cases preserves
all seven original requests, recovery and response assertions. Restoring inline
JSON print framing yields the exact169-line/6643-byte module, SHA256
89ab3f43f783c4de6e6a1732ebf5be4892dfe7154a042d288fc90396b8f26fbc.
Named DOC0301 registration reproduces all7530 published bytes and7532 executed
bytes; only the two blank-context spaces at zero-based7/13 differ. Six complete
published-patch source states pass with the old archive absent. Fresh ignored
outputs refuse overwrite. This establishes source/archive mechanics, no new
Rust/PG result or full historical replay. Consumer migration remains
GENERATED-ARTIFACTS.3.2.3.4.3–.4.5; historical restoration remains .3.2.5/.4.1.

Current checkpoint --source-only preparation also checks the executed form
through six complete states, in addition to the published six. It fingerprints
current sources and records both archives under guarded target custody; failure
cannot qualify from published success alone. Full seal regenerates the executed
archive and binds its receipt/source provenance. Restore follows the checked
bank target entry. Existing replay custody refuses before preparation writes;
bad/conflicting usage exits2 without a traceback. Full519/history20/native
prerequisites remain strict, and the historical observer inverse/publication
join remains separately owned. No new full seal, Rust/PG or native-bank replay
is established.

Tracked instruments and cold replay:
`docs/tasks/artifacts/peer-collab/prune-window-baseline.md`.
Generated custody: `target/peer_prune_window_r0758/original/`.

The maintained reader now also exposes --retained-controls into a fresh ignored
target receipt. Checked named DOC0301/fixture expectations reproduce19 names,
three authored failures and1114 bytes. It authenticates complete raw/outer/
result/tool inputs before all seven original states/recoveries and15 copied
faults. A complete source bridge preserves frozen V2 predicates and the full
extracted controls/entry, while keeping historical V1/V2 identities distinct.
Sixteen producer sources/24 total files bind expectation data/pair, fresh report
and canonical self; readback rechecks all outcomes. Old banks/reports stay
immutable. This is retained reader verification only, native_qualification:false,
with no new compiler/PG/native/closure/full historical join. Original-window
native-bank custody now uses the separately checked source receipt described
below; catalog removal is complete.
Current command and required retained custody are in the baseline guide.

Checkpoint --expectations-only prepares the19-name/1114-byte source pair with
three authored failures,21 producer sources/24 total files and native_qualification:false.
It requires complete collector/checkpoint/reader/observer/final source bridges
and canonical pair/self custody, with no raw/compiler/PG input. Full seal keeps all original
519/520/history20/archive prerequisites, binds the receipt/producers and exact
named suite, and refuses existing native/replay custody before new preparation.
Collector validates immediately after bank load, full-bank reader before raw/
report access, and restore before source/inverse access. Empty source/history/
producer collections refuse. Old banks lacking the receipt are preserved and
refuse; this source preparation renews no native or historical proof.

The original19-name/1114-byte catalog is now untracked/ignored after permanent-
absence checks across all maintained source/readback entries. Checked source
expectations retain all three authored failures, seven original cases/15 faults,
four frozen observer forms/five faults and18 source Git states. Six historical
default entries refuse before mutation, and old custody stays immutable. Current
commands are in the guide; this closes the reviewed ten catalogs, without a
new native outcome, historical replay or history purge.

## Actual result and remaining work

The consumed native tool22690/public runner both return101 with no collector
error. The complete19-test corpus has16 passes and exactly three desired
failures, with no ignores, filters or compiler warnings. All12 prior names pass.
Cargo reports33m38s compilation and44.08s native tests; no cause is established
for the whole compilation delay.

| Age in seconds | Actual initial outcome | Committed admission/effect |
| --- | --- | --- |
| -1 |400 `invalid_command`, original negative-age message and receipt |one allowed admission; no effect |
|0 and60 |200, exactly one acknowledged row removed |one allowed admission and applied effect each |
|86400 |200, measured no-op on this two-hour-old fixture |one allowed admission and no-op effect |
|9223372036854775807 |handler duration panic; incomplete HTTP response |none |
|9223372036854775 |handler date panic; incomplete HTTP response |none |
|315360000000 |500 `dependency_unavailable`; native timestamp-out-of-range error |none |

Both transport errors are non-timeout/non-connect errors with an incomplete
message diagnostic, tied to their exact native panic between the case's BEGIN
and state record. Date overflow reports the original caller at
`crates/reasonbraid-server/src/authority/node_admin.rs:1731:26`. The store-error
case has a500 response without an authorization receipt and no handler panic.
All three leave the complete target unchanged; their admissions roll back.
Every valid follow-up returns200 with its correct receipt and effect. Old
quarantine evidence, cursor, source authority and tenant epoch remain exact.

The actual backend reports PostgreSQL16.15, session UTC, and Julian zero as
Gregorian4714-11-24 BC with UTC epoch-210866803200. The unsupported store cutoff
is before that value. This metadata does not qualify the exact API acceptance
boundary; the checked repair owns that separate proof.

The initial reader refuses1 because it requires a Chrono source frame for both
panics. The actual date panic reports its caller instead. V1 sources, bank and
refusal are preserved; V2 accepts only that exact caller frame for the date
case. All state/admission predicates are byte-exact and both readers pass all
seven complete states. A separate qualified bank changes only reader/restore
observer pins and adds the correction producer; runtime/archive pins remain
exact. The final join reconstructs V1 from tracked inverse transformations,
independently of its retained local copies. Fifteen damaged state/completion/
diagnostic copies and six final-join faults all refuse.

The full137509B command output, SHA256
`9bf0de505ba71a05b5d655ca8453d2023dc5621801aa2a7b2b5e5a803010e480`,
occurs once in137844B outer output, SHA256
`7c39b4237707e899881887f07487400b2b7bc96d3113a4362c15649845ce6598`.
All443 sampled native identities are absent, the known-present process and file
are visible, and port59168 refuses61. The public runner's actual stopped
fixture `target/pg-tests/run-kel08sp4` is retained. This is a sampled-cohort
closure claim, not an exhaustive process-history claim.

Six proof-directory public Git operations reconstruct/reverse/reapply the
candidate; two public inverse operations then restore the live workspace.
All519 original inputs and20 historical archives are exact, with no temporary
module or crates/migrations diff. The new archive remains separate. The final
restored join consumes0. Checked arithmetic/storage-range handling, exact
boundary checks and API rustdoc correction remain owned by
PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.2 / R0758.

The maintained correction producer also exposes --source-only recovery of
frozen DOC0302 observer sources. It reads three authored own Git sources,
extracts six literal transformations without executing historical Python,
derives reader/checkpoint V1/V2 forms and checks exact inverse/forward source
roundtrips. The reader's state/admission prefix stays byte-exact and five copied
source/binding faults refuse. Fresh generated source images/receipt remain
ignored; producer fingerprints must stay unchanged and failures stay unqualified.
This establishes source/inverse checks only, no archive/raw/native-bank read or
native outcome. The default historical mutation path requires exact frozen V1
source before native-bank reads or mutation, plus all original prerequisites;
later source refuses and remains preserved. Final-reader binding is implemented
under GENERATED-ARTIFACTS.3.2.3.4.4.3; historical restoration stays .3.2.5/.4.1.

The historical correction now authenticates checked original-window expectation
custody immediately after its native bank read, while retaining the exact frozen
V1 prerequisite before that read or any mutation. The final join authenticates
that same custody before raw/runtime reads, retaining its existing-final guard,
exact frozen V2 reader, inverse/source/publication/closure and six copied faults.
Complete whole-module bridges against POL0058/POL0059 permit only the declared
lazy import and early population injection. The expectation receipt now binds
21 producer sources/24 total files across all five consumers. Source-only
observer/final modes keep their existing frozen/archive scope and do not invoke
those historical paths. Old banks/reports stay immutable; the current reader is
not substituted for frozen V2 and no historical mutation/join is renewed.

## Published archive representation

The staged whitespace check refuses2 on two optional blank context markers in
the new patch. Existing archived patches use empty context lines instead. The
executed V1 archive is preserved; the published V2 removes exactly those two
marker spaces, at zero-based lines7 and13. Reconstructing V1 restores its exact
native-bank hash. Six additional public Git check/apply/reverse/reapply operations
produce the byte-exact same520-input candidate; four damaged archive copies
refuse. Runtime519 and historical20 remain unchanged. The actual and observer-
qualified banks stay immutable; a separate publication bank records the new
archive representation. The final restored join consumes0 across all three.
Tracked publisher: `docs/tasks/artifacts/peer-collab/prune_window_publish_archive.py`.

The maintained publisher now exposes --source-only from regenerated source.
Its actual writer creates a fresh target artifact and preserves executed bytes;
full publication likewise preserves native banks and uses a distinct output path.
The exact original inverse/four-fault body stays unchanged, with six complete
output states beyond reconstruction's 12. Current archive-only execution stages
nothing and establishes no native outcome or full final join. The old staged
artifact whitespace preflight is obsolete under the source-only policy; exact
source/representation checks replace that forbidden staging dependency. Existing
custody refuses overwrite, legacy source-path archives refuse before writes and
failures stay unqualified. Frozen observer/final migration is complete under
GENERATED-ARTIFACTS.3.2.3.4.4.2–.4.4.3; other historical restoration stays .3.2.5/.4.1.

The maintained final reader exposes --source-only source/publication preflight.
It checks the real regenerated archive pair, executed backup, complete replay
extent and all four frozen observer images, with unchanged producer fingerprints.
Its fresh receipt explicitly records native_final_join:false and stays
unqualified on a final binding failure even after successful inner controls.
This reads no native/raw/closure bank and establishes no runtime result. Full
mode retains every original source/native completion/closure prerequisite;
archive records and observer copies use checked target paths. Its V1 inverse
comes from authored DOC0302 source, and the executed reader must match frozen V2.
Existing final evidence is preserved before bank reads/execution and absent
native custody is not created. Original native replay remains unavailable and
unclaimed; source-only success does not alter historical banks or source pins.

The generated source-tree prune-window archive is removed and ignored after
all maintained scoped consumer migrations. The recipe, checkpoint preparation,
repair capture/checker, publisher, observer source recovery and final source
preflight run with permanent absence: seven actual CLI exits0, 82 successful
public Git source states, exact old published/executed identities and four
frozen observer forms. These are source/archive checks; old native banks remain
immutable, and full historical restoration stays GENERATED-ARTIFACTS.3.2.5/.4.1.
Use the baseline guide's current target commands; obsolete stored-patch commands
are retired. No historical native result or public history rewrite is inferred.

## Checked implementation owner

R0758's bounded checked implementation and its completed native qualification are
tracked in `docs/decisions/2026-10-24_checked-prune-windows.md`. The original
failures, raw hashes, source and observer/publication history above are unchanged.
