---
answers:
  - Can the ordinary SDK1 worker dispatch a physical operation already prepared for the host?
  - Why is a Worker precheck alone insufficient for mixed-consumer ownership?
  - What happens when host preparation and SDK dispatch race?
  - Which local hold releases on explicit SDK host-ownership refusal?
  - Does this change forbid generic low-level journal data transitions or enable a producer?
---
# Mixed SDK/host physical-operation ownership

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.1; REASONBRAID-REPAIR-0799.
Priority P1 before concurrent host-owner/ordinary-worker use and producer opt-in.

5ba413/16cc87 shows core prepared retry is unconditional, and Worker/Supervisor
paid SDK preparation uses generic data record_dispatch without a host-scope
ownership check. R0798 excludes prior paid history inside host preparation but
cannot exclude a later SDK consumer through that existing path. Reproduce the
mixed operation before implementing the actual trusted producer boundary.

Baseline cargo test -p reasonbraid-node --test worker_delivery
mixed_host_sdk_ownership --locked returns101/3dc2d8, full output consumed:
0pass/1fail/10filtered,40.06s compile/0.04s test. After legitimate Node host
preparation, ordinary Worker invokes FakeAdapter once (expected0) and emits a
work_result for that physical command. The failed journal and original process/
log/result remain under target/worker-delivery-tests and
target/mixed_host_sdk_2026-10-26/baseline-1. Production unchanged through receipt. No real provider
call or central charge is claimed; this is an actual isolated local defect.

Worker now quietly defers an operation with any durable host scope before
ordinary retry/recovery/payload processing. A scope still grants no permission:
this denies fallback rather than promoting data to authority. The shared
operation_has_scope query joins the scope's actual attempt/operation records,
not mutable caller JSON. Closed/old scope data does not renew SDK allowance.

The actual SDK paid gate also runs IMMEDIATE with the same ownership query,
canonical attempt preparation and canonical Dispatch transition in one write
transaction. It commits before invoke. Host admission uses that same operation
predicate and excludes earlier paid attempt history. If SDK commits first,
host preparation refuses; if host preparation commits first, SDK returns an
explicit HostOwnedOperation without inserting a new attempt/history/event.
This closes the check-then-dispatch race beyond the friendly Worker precheck.
A stale WorkItem with no operation id is protected by the paid gate too.

Only this SDK invocation's legitimately acquired, known never-dispatched local
reserve releases on explicit ownership refusal. Original host root/state/history
remain unchanged. A journal/commit error retains conservative charge as before;
failed I/O is not an unused-work verdict. Worker consumes the ownership refusal
as deferral, not a failed/zero report or reconcile loop. Direct callers receive
additive SupervisorError::HostOwnedOperation. No SDK1 wire/adapter change occurs.

Canonical attempt SQL is extracted to a private connection reader/writer for
composition. Public prepare_attempt still acquires a connection and runs its
original operation/duplicate/INSERT behavior without an added transaction;
generic record_dispatch stays a low-level data writer. These APIs do not grant
provider admission. No global restriction or schema migration breaks existing
host-accounting fixtures; the actual SDK entrypoint enforces its own boundary.

Final same selected command9341aa actual0/full:1pass/0fail/10filtered,
1m09s compile/0.04s test. Executable Rust unchanged after launch; only existing
comments were repositioned/aligned with the new boundary afterward. Native process/log/result
final-1 retained. The selected control verifies Worker zero invocation/no new
attempt/event, direct supervisor ownership refusal/SDK local refund only,
original host charge/history, SDK-first ordinary completion with one invocation,
and actual concurrent ownership selecting one path. It runs isolated SQLite,
FakeAdapter and loopback HTTP stub, no real server/PG/provider/CLI/VM. It does
not qualify all interleavings, commit-fault/cancellation or the full suite.
Actual native3.3.4/full CI38.3 remains before live host activation.

Book budget/journal clauses describe paid ownership and precise refund/error
semantics. Fresh bound host turn/call boundary is next.3.2, exact producer/lease/
request/runtime/private-channel association.3.3, cleanup/terminal settlement.4.
Nothing opts the ordinary worker into host execution. Rust8/Python7/SDK1/server
source8/7/journal10/macros and README commands stay; no fresh Rustdoc/strict
lint/full bank or generic lesson promoted. The source risk and reproduced
finding were surfaced and durably owned, then fixed before further integration.
