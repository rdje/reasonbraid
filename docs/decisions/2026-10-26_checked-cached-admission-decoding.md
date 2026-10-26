---
answers:
  - What happens when a durable cached-admission epoch is negative?
  - Was an extreme stored timestamp reproduced as a Worker expiry panic?
  - Can future atomic admission read cached metadata on its existing connection?
  - Which valid and missing-decision semantics remain unchanged?
  - Does a cached admission record itself grant host execution permission?
---
# Checked cached-admission decoding

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.1; REASONBRAID-REPAIR-0797.

The trusted issuer needs cached admission inside its scope transaction without
reentering the journal's one-connection pool. e8885f/df07bb recovers the existing
public reader: signed durable epoch was cast as u64, RFC3339 time parsed before
core CachedDecision::allow. Initial source concern also named unchecked expiry
arithmetic at a Chrono-extreme time. Diagnose before repair; no live corruption
or provider dispatch is claimed.

Baseline1 7de463 returns101/full:0pass/1fail/13filtered,46.59s compile/0.01s test.
The proposed last-safe Chrono-extreme golden row already returns commands.
decided_at CorruptState at RFC3339 parsing, before the core constructor. This
is a bad test expectation, not a reproduced Worker timestamp overflow. Retain
the evidence and existing timestamp refusal; do not ship a speculative expiry
repair. Correct the golden to a parsed year9999 value and retain extreme
stored time as an expected typed refusal.

Unchanged-production baseline2 196e73 returns101/full:0pass/1fail/13filtered,
45.43s compile/0.03s test. Valid year9999 plus signed-i64MAX epoch and the
existing extreme-time refusal pass. Negative epoch reaches ordinary missing-
tenant-epoch refusal and returns Worker Ok, writing failed-before-dispatch,
rather than reporting malformed commands.revocation_epoch. Source's cast also
shows its unsigned wrapping, but no actual successful unauthorized dispatch or
Worker unwind is asserted. Baselines and failed fixtures remain retained under
target/cached_admission_range_2026-10-26 and target/cached-decision-tests.

The private cached_admission::read takes a caller-owned SqliteConnection and
preserves the query, missing row/metadata None semantics, RFC3339 parser and
valid core constructor/TTL behavior. Checked u64 conversion now rejects negative
epoch with commands.revocation_epoch CorruptState. The public Journal getter
acquires a connection and delegates. No new public permit or policy evaluator,
expiry change, current-epoch inference, schema/wire/SDK or provider route exists.
Caller transactions remain responsible for freshness, current tenant epoch,
original physical binding, node schedulability, finite holds and exact producer
identity. Actual borrowed-transaction issuer composition is the next slice.

Final cargo test -p reasonbraid-node --test worker_cached_decision
cached_admission_range --locked returns0/789944, full output consumed:
1pass/0fail/13filtered,1m03s compile/0.03s test. No Rust source changed after
launch. Native process/log/result final-1 retained alongside both baselines.
It checks valid/missing rows, exact i64MAX epoch, year9999 TTL, extreme time and
negative epoch without task unwind, adapter calls or attempt/event writes on
invalid rows. No HTTP/PG/provider/VM/full suite/strict lint/fresh Rustdoc run.
Rust8/Python7/SDK1/server source8/7/journal10/macros stay unchanged.

The journal book documents typed decoding versus issuer authority. The scoped
adapter-boundary producer paragraph also drops its stale current7 claim and
links prepared8 conservation with actual central/producer/issuer/native limits.
This is doc synchronization, not new live qualification. Fresh admission/hold
ownership is .3.3.3.2.2; exact producer/cleanup integration and later native3.3.4/
full CI38.3 still precede activation. README commands unchanged; no generic
lesson promoted. The initial timestamp hypothesis and its falsification were
both surfaced to the director and retained here rather than silently relabeled.
