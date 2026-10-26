---
answers:
  - How does an original stopped worker resolve known, unknown or unused calls?
  - Can an exit code or caller usage dictionary authorize a refund?
  - How does resolution serialize a racing Dispatch and preserve replay?
  - What evidence and time survive a failed or canceled resolution future?
---
# Explicit original stopped-call resolution

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.4.2.2.1; REASONBRAID-REPAIR-0818.

Clean965e9245/c098d8 precedes selection b0fb43. Contracts e9af31/f07e95/7ce026/
19d362 recover canonical lifecycle, exact immutable scope/hold, raw overrun,
late evidence and one-write-lock composition. Pre-code e2ed85 includes the
stopped evidence bridge with the private facade as one coherent caller path.

HostCallControl retains an explicit reference to the exact original active
turn, through a private PendingHostCall lifetime getter; public turn getters
stay unchanged. Grant marks possible wire write immediately before the first
prefix byte attempt. That private flag never infers bytes sent from an exit or
I/O error: even a zero-byte failed write remains potentially granted. Dropping
a pending marker future cannot later run its grant continuation. No caller may
supply replacement evidence, counts, reasons, time, scope, call or a child.

StoppedHostFixture.resolve explicitly borrows the already stopped owner.
Cleanup alone writes no fact. On first resolve it freezes the original decoded
nullable counts (other dimensions unknown), possible-grant state and timestamp
before awaiting storage. No-grant proof on an actual started worker additionally
checks held original fixed source/work/interpreter after direct cleanup; a
prestart owner never launched a worker. Original decoded completion already
passed source checks at receipt admission. Failed/canceled resolution futures
leave the same owner and frozen intent for retry. A committed result is cached
as an immutable historical record, not a claim about another actor's later proof.
Representations stay private and the original local root is not settled here.

The crate-private Journal facade compares the exact stored immutable scope and
original hold/maxima/boundary1, then reads Dispatch and appends under the same
BEGIN IMMEDIATE transaction. Shared same_scope reuses the original immutable
comparison in fresh start without changing fresh closure/window/auth checks.
Resolution itself permits late closed/expired evidence and renews no spending.
Only canonical facts::write appends, preserving sequence, original timestamps,
idempotence and raw known usage/overrun without clamping:

- Original completion plus durable Dispatch becomes Completed with independent
  input/output counts; byte/time dimensions stay unknown.
- Durable Dispatch without completion becomes OutcomeUnknown, even if no grant
  may actually have been delivered. The conservative hold remains.
- No durable Dispatch plus original no-possible-grant proof becomes Unused.
- Missing proof/marker, changed binding/maxima or legacy untracked custody refuses.

A racing marker either commits first and resolution selects Unknown, or follows
Unused and canonical lifecycle rules refuse it. A copied dictionary or storage
record supplies no origin authority. No new schema/event/outgoing/local ledger
path, automatic retry/refund or hard provider input ceiling is introduced.
Whole-turn terminal/local settlement remains.4.3; actual known producer/issuer/
async-cancel/partial-write/input-bound/native3.3.4/38.3 precedes live use.

b5f71b exit=0/full: cargo test -p reasonbraid-node --lib --test worker_delivery
bound_host_fixture_resolution --locked -- --include-ignored --nocapture.
Compile1m10s, library3pass/0fail/0ignored/56filtered (0.05s), actual-worker
integration1pass/0fail/0ignored/19filtered (0.53s), zero warnings. No code changed
after launch. Native process/check/result retained under
target/host_fixture_resolution_2026-10-26/run-1.

Library SQLite controls use synthetic source evidence: no-proof/changed scope/
foreign hold/maxima/legacy refusal, unused and unknown/known late replay after
closure/expiry, original sequence/time, independent unknown/zero/raw overrun and
concurrent two-handle Dispatch/Unused ordering. Actual fixed-worker integration
checks no-grant versus granted-without-completion, direct cleanup alone leaves
facts unchanged, explicit late-after-close resolution is Unused/Unknown,
repeated resolve is exact and local root remains full with no terminal events.
Its key/body/invalid CA and plain HTTP target are owned/synthetic; no valid TLS/
model/provider completion is qualified. Actual known original completion and
interruption faults remain native. No PG/server/full CI/fresh Rustdoc run.

Book/live/tree/INDEX align; README objective/layout/commands, Rust8/Python7/
SDK1/server8/7/journal10/macros unchanged. No generic lesson or live route
promoted. Daily cleanup completed DOC0310 at2026-10-26T16:29:21Z.

Pagesbdde60/bookf831e3/cached API6cb029 exit=0, sequential; no fresh Rustdoc.
