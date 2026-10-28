---
answers:
  - How does the host stop new calls before reading terminal usage?
  - Can an older journal writer bypass scope closure on expanded schema?
  - Does closing a host scope release outstanding charges or prove process cleanup?
  - Can late usage facts refine accounting after scope closure?
  - Can an accounting overflow or expired deadline prevent a scope from closing?
---
# Durable host scope closure

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.3.2; REASONBRAID-REPAIR-0788.

R0787's measured view is an as-of snapshot, not proof no new calls can appear.
Source recovery ba4f09/6feea5/cceed6/cd45b3 shows reserve and dispatch share
BEGIN IMMEDIATE/open_scope but lack a durable stop gate. Journal::open already
tolerates additive newer schemas for the rollback window. Checking only new
Rust paths would therefore leave older SQL writers able to admit work after
closure. No old binary was executed to derive this source-level compatibility
requirement; selected SQL-shape controls and later actual rollback are separate.

Additive migration0008 introduces host_budget_closures and two SQLite INSERT
triggers blocking new holds and new dispatch facts for closed scopes. The new
close_host_budget_scope API uses BEGIN IMMEDIATE, serialized against both
admission writers, and persists the original closure timestamp idempotently.
host_budget_closure inspects it; open_scope refuses a recorded closure. There
is no reopen API or original hold/fact mutation. The schema becomes8; node7,
SDK1 and server source8/7 are unchanged.

Closure checks scope existence without parsing usage, original binding/deadline
or outer status. Expiry or uncountable charges/measurements cannot prevent this
stop gate from committing. Subsequent accounting errors remain errors, with raw
facts and closure retained. Closing never turns an unknown amount into zero.
The record is data, not dispatch/reporting authority or process cleanup proof.

Reservations which win before closure remain charged, but cannot gain a new
dispatch marker afterward. Dispatch already admitted before closure may still
cross its real boundary: callers must separately stop and collect producers.
Late unknown/terminal/proven-unused facts retain existing lifecycle rules and
may refine accounting after closure. The measured getter is still an as-of
view, not a frozen final payload. Atomic final outgoing report binding remains
sibling .1.3.3; actual issuer/custody remains3.3.3.2 and native3.3.4.

Related owned defect: source cd45b3 finds the durability-profile unit test still
expecting schema5 on a current7 journal. This was a stale test assertion, not an
observed native failure in this slice. Repro is selected unit
open_applies_and_records_the_durability_profile. Its expectation now follows8
with the existing CLI assertion/book example. The selected closure control
checks actual health8; that unit/CLI's runtime execution remains in the later
native batch. No broader suite was started to repair the assertion.

Validation: cargo test -p reasonbraid-node --test host_budget
host_budget_scope_closure --locked: 494a02 actual rc=0/full output consumed,
1pass/0fail/3filtered, compile1m47s/test0.03s. Native process/complete log/result
retained at target/host_scope_closure_2026-10-26/run-1. It checks health8, missing
scope, original timestamp replay, retained charges/unknown measurements, blocked
new holds/dispatch, exact trigger refusal for old SQL INSERTs, late facts,
reserve/close ordering, uncountable measurements/expiry and reopen. No Rust
source changed after launch. No actual
child, provider, HTTP/PG, old binary, whole suite/lint or fresh Rustdoc is part of
this feature. Full CI38.3 remains later before push. Macro statuses unchanged.

Commit maintenance: first normal hooks dda8ed rc=1 only on changelog runway.
The qualified public rotate_changelog.py --apply operation e7a1e2 rc=0 continues
the existing Git retrieval chain (86th rotation), retaining the current feature
entry. No tool/policy/Rust changes or feature-check repetition. Normal hooks are
retried after staging the rotated ledger and its owning task record.


## 2026-10-28 — Original native execution boundary after readiness

R0916 now qualifies one original native execution-grant boundary after actual
source-broker readiness: local durable closure and advanced tenant epoch refuse
the fresh original grant, leave it unpublished and permit no fixed QEMU workload
entry after exact broker cleanup. A permitted actual VM calibrates the test-only
public-CLI marker. Original inner holds/full parent reservation remain unchanged;
closure itself still proves neither process cleanup nor known usage. This is
local journal authority, not actual central/PG issuer/revocation delivery. The
source-ready/provider-grant boundary remains a separate owner. Evidence:
docs/tasks/PEER-COLLAB.md, PEER-COLLAB.4.3.2.2.2.4.4.5.6.1.1/.2.
