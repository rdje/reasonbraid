---
answers:
  - How does inbox prune refuse unsupported time windows without panicking?
  - Which timestamp boundary limits prune windows and how is it verified?
  - What admission receipt and effect accompany an invalid prune window?
---
# Checked prune windows

- **Type:** qualified bounded repair
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.4.2 / R0758
- **Date:** 2026-10-24
- **Named predecessor:** `8948249acc59898d52f86aa0d8b7e65640a2c6ca`

## Original failure and chosen boundary

DOC0302 preserves the exact original19-test result:16 passes and three desired
range failures. Duration/date overflow panic their handler and lose the HTTP
response; a Chrono-valid but PostgreSQL-unsupported cutoff produces500.
The three requests roll back admission and leave no effect or target change;
each valid follow-up succeeds. Original evidence and replay remain in
`docs/decisions/2026-10-24_prune-window-baseline.md`.

The repair validates the duration and derived UTC cutoff. It adds no business
retention cap. Chrono0.4.45's public checked seconds constructor and checked
date subtraction return an unavailable result for unsupported arithmetic.
The cutoff must also fall within the database timestamp range. The finite
PostgreSQL floor is represented as Unix seconds-210866803200: Julian day zero
at midnight UTC, Gregorian4714-11-24 BC (astronomical year-4713).
DOC0302 reports that metadata; R0758 additionally binds the exact floor and
preceding microsecond through the binary driver.

Primary contracts:
[Chrono TimeDelta](https://docs.rs/chrono/0.4.45/chrono/struct.TimeDelta.html),
[Chrono DateTime](https://docs.rs/chrono/0.4.45/chrono/struct.DateTime.html),
[PostgreSQL timestamp types](https://www.postgresql.org/docs/16/datatype-datetime.html)
and [Julian dates](https://www.postgresql.org/docs/16/datetime-julian-dates.html).
Response formatting is part of the tested path: an accepted BC cutoff must
produce a supported ISO8601 string after commit.

## Bounded behavior change

The existing negative-age refusal message remains unchanged. Other unsupported
ages return400 `invalid_command` with message
`min_age_seconds exceeds the supported retention window`.
Validation stays after eligible admission and before any delete or effect.
Consequently an eligible invalid request retains its allowed admission receipt
and has no administrative effect. Caller retirement/binding checks still precede
admission, and real transaction/storage errors retain their existing mapping.

The HTTP handler, DTO field types and all caller routing, retained guards,
admission, three tenant-bound deletion predicates, counts and effect writes
remain unchanged. The source docs correct three stale class counts in the
request, response and PruneResult. Retention descriptions use acknowledgement
state; `deleted_delivered` remains the existing wire field name.

These DTOs and `PruneResult` are inside private modules and are not re-exported.
The default library reference excludes their item pages; generated source pages
retain the implementation comments. The book remains the HTTP contract's home.

## Verification method and current status

The maintained repair preparer exposes current --source-only capture, with the
command in `docs/tasks/artifacts/peer-collab/prune-window-repair.md`. It rebuilds
the exact 7,530-byte published archive and 6,643-byte matched original module,
checks both archive forms through 12 complete source states, and records checked
target custody plus unchanged source fingerprints. Failure remains unqualified;
existing outputs refuse overwrite and bad/conflicting usage exits 2 cleanly.
Full freeze skips the selected generated blob before reading the other 20
archives and binds its replacement target entry/module/source provenance. Seal
re-verifies that capture. Original 519-source/21-archive/native prerequisites
remain strict; old banks stay unchanged. This is capture only, with no full
input bank, source inverse, Rust/PG result or historical native replay. Other
historical restoration remains .3.2.5/.4.1. Shared Rust/adjudication
consumers now use checked library/source custody. The actual expectation writer exposes --expected-only,
with commands in the instrument guide. It derives PG21/28/87 from named Rust
sources/authored outcomes and library298 from the fully authenticated retained
297-name raw plus the declared source unit. No old JSON catalog or derived prior
library record is a producer input. Fresh target outputs/paired receipts preserve
exact historical bytes and18 current producer identities; missing/changed native
input or stale/altered custody refuses. The outer writer remains unqualified if
either profile fails. This changes no current Rust/old bank and records
native_qualification:false. Seal/qualifier additionally expose --expectations-only
for PG136/library298/original19 custody, including three original required
failures. They run the actual writer/source producers and authenticate24 source
identities, every saved/paired receipt and exact PG suite binding; full seal pins
33 expectation-related files including retained raw. Full sealing refuses existing
native banks before new expectation writes. Full qualifier uses checked maps with the original
completion predicate exact and Rust predicate body unchanged apart from receiving
the map instead of reading a fixed JSON. Shared gate functions remain exact.
Failed or changed input/custody cannot qualify; no fresh native bank or new
result follows. Collector/retry also expose --expectations-only. Version-2
custody checks all18 original native collector statements, exact undecorated
hash/save helpers and the original imports plus only the custody dependency.
The entire new main is a fixed one-call delegation to the checked helper, which
owns scoped/native dispatch; no-op/bypass/extra entry bodies refuse. The native
body allows only one post-bank-load expectation guard and terminal
raise-to-return bridge. Module import reads no native bank and starts no job.
Launch validates custody before environment/run setup; retry checks both banks
and identical expectation custody before original lifecycle/inverse evidence.
Missing/changed source, metadata, suite or receipt layers refuse. All scoped
modes remain native_qualification:false; no process is signalled or native gate
launched. Shared version-2 Rust custody now binds27 sources/31 files and the
exact library map. Named DOC0305 permits only its exact outer entry bridge;
the complete preceding source and three copied function texts remain exact.
Decorators, duplicate/async/class overrides and rebinding refuse. Both seals
bind checked library/source custody; window native entry joins the independent
PG/library pair before calling the unchanged controller. Adjudication guards its
PG archive/registry independently and retains all fifteen original falsifiers.
Actual bounded window/adjudication preflights and retained controls pass with
old catalogs absent; no Cargo/controller is invoked. Both derived repair catalogs
are untracked and ignored after the producer/consumer closure. Actual writer,
qualifier, both Rust preflights and retained controls also pass with permanent
absence, preserving exact outputs and old banks. Full historical replay remains
unclaimed; old blobs/history repair and publication holds remain separately owned.

The maintained source checker now exposes --from-git for the exact named
DOC0302/R0758 own-source pair. Its without_docs/check predicates and eight-fault
body remain byte-exact to authored R0758. It regenerates capture, validates the
source inverse/eight copied faults, then executes four copied Git operations,
checking complete source extent/bytes at each state. Reconstruction keeps its
separate 12 states. Source fingerprints, raw command streams/statuses and a fresh
receipt preserve custody; failed inverse cannot qualify from capture success.
Default mode requires current capture metadata and exact current source, preserves
existing proof, and refuses absent/incompatible historical custody before new
proof writes. This establishes source/Git controls, no new Rust/PG outcome or
full native qualification. Publication/observer migration and archive removal
are complete; full historical native restoration remains .4.1.

Original519 runtime inputs/history21 are frozen from the named predecessor.
Candidate520 changes only the two production files, the inbox test registration
and its promoted module. The original seven-case fixture is recovered through
the public archived patch. The source inverse reconstructs its exact original
module, HTTP non-documentation tokens and original caller/admission/retention/
effect source after removing only the bounded helper, validation and unit test.
Eight copied source faults refuse; four public Git operations reconstruct and
reverse the original test patch.

The ordinary Rust controls retain the original response assertions and add
receipt/admission/effect/target checks. A supported BC window checks that large
valid values remain usable. A separate driver control tests the exact storage
floor, its preceding microsecond and a healthy query. One library test checks
duration/date overflow, negative/ordinary windows, exact finite floor and both
microsecond sides, plus response formatting and roundtrip.

The independent reader implements signed-year Gregorian arithmetic so it does
not depend on Python datetime's BC limitations. It agrees with48 independently
computed datetime cases, an offset conversion and the Julian-zero epoch. It
checks eight full before/after/recovery HTTP states and the separate codec
record, exact named native results and complete output occurrence. The original
three actual failures still fail the new desired-state predicate; all four
original healthy states remain accepted.

Strict all-target server lint passes with `-D warnings`. The fresh library run
passes294 tests with the same four default ignores and all298 exact named
outcomes, including the new edge/format-roundtrip unit. All297 prior outcomes
remain unchanged. Workspace formatting passes. The consumed Rust driver exits0;
its independent qualifier also reconsumes the prior library log and rejects four
deliberately damaged or incomplete result protocols.

The public PostgreSQL run passes all136 exact named tests across node_inbox21,
node_work28 and administrative_effects87, with no failures, ignores, filters or
warnings. Eight independent full HTTP state/recovery records confirm controlled
400 responses for all three formerly unsafe values, eligible allowed admission
receipts, no invalid-window effect or target change, unchanged quarantine and
source authority, and healthy valid follow-ups. The supported BC window returns
200 with a no-op on the two-hour-old fixture; no business age cap was added.

The binary driver accepts and round-trips the exact floor. Its preceding
microsecond returns SQLSTATE22008 `timestamp out of range`; the next query
succeeds. Seventeen copied state, codec and completion faults refuse. The
qualifier also refuses2 when required consumed results are missing.

Actual public tool12951 exits0 with no collector error. Complete raw logs of
160877B, 8226B and 870013B each occur once in the 1039813B outer output; pins
and full named outcomes are re-derived by the final qualifier. Native closure
verifies268 sampled identities absent, positive process/file visibility,
port64800 refusing61 and removal of `target/pg-tests/run-mb_66zc7` by the public
runner. This is a sampled cohort claim, not exhaustive process history.
Final source/raw/Rust/native join9f62a5 consumes0 on unchanged520 inputs and
21 historical archives. No node/provider/journal/billing execution or external
gate is promoted. Separate adjacent confirmation is qualified in
`docs/decisions/2026-10-24_checked-prune-adjacent.md`; the complete current API
reference remains the next owned child.

## Interrupted attempt and qualified retry

The first strict attempt is retained with its actual interrupted exit130 and
no lint verdict. Fresh recorded starts, complete ancestry/group membership,
command and repository cwd qualified interruption of only its owned group;
that group was absent afterward. Original source/observer banks and outputs
are preserved before retry. Three observer loader/reporting changes have exact
inverses to the original producers; four copied custody faults refuse.

The qualified retry records `CARGO_BUILD_JOBS=1` and identical Rust inputs.
All required gates then pass. Observed compiler progress and overlapping host
validation activity do not identify a blocked file or establish the whole delay's
cause. No cache deletion, host/security setting change or causal speedup claim
is part of this repair. Recovery custody and safe revalidation are documented
in the instrument guide below.

Tracked instruments and fresh commands:
`docs/tasks/artifacts/peer-collab/prune-window-repair.md`.
Generated custody: `target/peer_prune_window_r0758/repair/`.
