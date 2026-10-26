---
answers:
  - How does prepared host custody become an active outer turn?
  - Can new approval metadata or a replaced parent renew an already bound scope?
  - What happens to local ownership when a host start refuses or its commit is uncertain?
  - Does committing a host outer start begin a producer or grant a model-call permit?
  - What exactly did the bound-start control qualify, including recovery?
---
# Bound host turn start

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.2.1; REASONBRAID-REPAIR-0800.

e453ff/e2c5de recovers prepared owner, original scope row/binding builder,
closure/cache/clock/epoch and canonical transition contracts after R0799 atomic
SDK exclusion. Startup must retain original local custody and recheck admission
at its own boundary, rather than reuse an as-of preparation as permanent
permission. The actual producer remains separately gated.

PreparedHostTurn::begin consumes the owner. Holding originating Node readiness
read guard, its Journal IMMEDIATE transaction samples local time, reloads the
original scope and compares id/attempt/binding/limits/deadline to the immutable
owner snapshot. Closure, local deadline and non-prepared outer state refuse.
The current physical command/tenant/thread/authz/policy/decision/epoch/typed
parent must match the frozen binding exactly. A refreshed decision or replaced
reservation cannot renew an old scope. Fresh own-tenant cache/checked epoch/
server-clock evaluation and parent applicability run before the canonical outer
Dispatch transition commits with no event. No scope/parent renewal or second
local reservation/refund occurs.

Private canonical command-row/binding helpers preserve scope::write validation
order and metadata serialization. A shared borrowed-connection fresh_server_time
helper preserves R0798's policy and enables subsequent per-call composition
without pool reentry. 5c2641/cff411 source review catches and corrects an extracted
connection-name typo and aligns the RecoveryReport test field before the native
launch; no failed product/native compile is claimed for those authoring edits.

Success returns private non-clone/non-serializable ActiveHostTurn with the same
Node/scope/parent/exact Arc local ledger and monotonic start captured before the
marker operation. elapsed is data only; startup/cleanup can be included once
actually wired. No model-call hold, runtime, guest, adapter or provider starts.
Per-call fresh gates remain next.3.2.2; exact producer/request/lease/runtime/
private channel remains.3.3, cleanup/final settlement.4, native3.3.4/38.3 before
live activation. No ordinary worker or production launcher opt-in exists here.

Typed HostTurnStartError retains the prepared owner in a box plus its original
HostBudgetError, offering into_parts for custody handling. Known refusal keeps
state/history/event and full local root unchanged. Commit uncertainty can leave
an outer marker; returned custody is no automatic retry permit, and a later
begin must read actual state again. Dropping either owner/error infers no unused
work or refund. The post-marker crash path remains outcome_unknown with holds,
not an inferred zero or new provider dispatch. Actual commit fault/cancellation
and expired-window edge qualification are not asserted by this selected run.

Focused cargo test -p reasonbraid-node --test worker_delivery bound_host_start
--locked:5247c6 actual0/full,1pass/0fail/11filtered,1m06s compile/0.13s test.
No Rust source changed after launch. Process/log/result retained under
target/bound_host_start_2026-10-26/run-1. The selected control uses actual Node
readiness via loopback stub and isolated SQLite: committed original marker/
binding/parent with no second debit/event, elapsed data, honest recovery after
marker, and refused custody retained after offline, stale-clock, changed/missing/
negative own epoch, changed decision/parent/snapshot, closure and pre-existing
dispatch. It checks original attempt/history unchanged on refusal and charge
retained on custody drop. No provider/PG/VM/real server or all-interleavings/
full suite/strict lint/fresh Rustdoc execution is claimed.

The book explains success/error ownership, fresh versus original binding and
exact qualification limits. README commands, Rust8/Python7/SDK1/server source8/7/
journal10 and macro statuses unchanged. The existing duration-only precision
exception remains at scope.rs; no policy/scanner changes or generic lesson.
Actual inner-call/producer/cleanup integration continues after clean commit;
historical P1 and the later full native/checkpoint owners remain intact.
