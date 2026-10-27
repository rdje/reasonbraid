---
answers:
  - How can Node reserve the original received broker call without caller maxima or labels?
  - How does one actual source attempt cross fresh Node journal admission?
  - Which reservation errors retain known pending custody and which remain uncertain?
---
# Fresh original producer reservation and once attempt

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.3; REASONBRAID-REPAIR-0864.
Context: cleana543f8fa/R0863 supplies actual pending/worker/producer endpoint
custody. This completes original fresh-hold/input library factory scope; actual
fixed producer4, guest execution and positive/fault/native4.4 remain pending.

HostGuestWorker.reserve_producer_input accepts no arguments. It uses only the
original selected source worker, its retained ready/call, host policy maximum,
original scope and cut. Claim one private ProducerAttempt before validation or
await, shared with existing prepare_producer_input so the two paths cannot reset
the producer attempt or claim twice across the journal boundary. The ticket
borrows the actual worker and is not reconstructed from its diagnostic boolean.
Its armed Drop cancels original control when an incomplete reservation is
abandoned; it never releases root charge or retries a transaction. This is a
cancellation guard, not a spending/cleanup authority. Successful attach disarms
it only after retaining and rechecking actual input custody.

Validate original source mode/readiness/call and source/work/time before fresh
reservation. The exact original ActiveHostTurn.reserve_call reuses existing Node
schedulability and canonical journal scope/binding/window/epoch/closure/maxima
checks. Maximum is the retained host policy's entire bounded maximum, not a
caller selector or a guest claim of measured usage. The stored call already
passed original policy/scope/sequence/bounds decoding. Actual input attach then
rechecks original pending-turn pointer, current original call/maximum/source/cut
and actual endpoint, using the same ticket without a second claim. It retains
actual original offer/endpoint/pending and returns no Dispatch/provider permit.
Actual canonical file/source comparison remains mandatory before transport.

GuestProducerReserveError distinguishes BeforeReserve (original worker borrow),
Reservation (actual HostBudgetError and worker borrow) and AfterReserve (existing
GuestProducerInputError containing actual known pending/endpoint owner). A
failed journal call is not proof no hold committed; root debit remains
conservative and the once attempt stays spent. AfterReserve callers recover
known custody through its existing into_parts/into_pending path. All types use
static Debug and no provided descriptor/command/new clock or scope/call labels.
No worker/model starts from this API; exact fixed consumer and fresh Node marker
remain separate. The older explicit-pending path remains available with the same
origin/maximum/error semantics, using the shared private attempt.

First atomic patch failed on formatted export context;8d20f5 confirms only owned
tree changes existed, no code changed; corrected exact exports33738c. cargo fmt
 --all ad4feb/701d74 exit0. Focused command through project_env, loopback allowed
for existing local Node fixture: cargo test -p reasonbraid-node --test
 worker_delivery guest_producer_input_ -- --nocapture.
Firstf4b27b/a61b52 exit101/full: compile lifetime failure in Error.source's
AfterReserve arm, not a runtime test failure. Borrowed input-error wrapper cannot
satisfy dyn Error+'static; return its actual inner I/O cause, retaining wrapper
custody unchanged. Corrected97c2dc/f469af exit0/full:2passed/0failed/37filtered,
0.33s tests,compile1m05s,no warnings. Raw/result
 target/guest_source_bridge_2026-10-27/reserve-node-1 and reserve-node-2.

New control covers ordinary/source modes, an existing actual pending loan and
public host_budget_held before/after two premature/wrong-family/repeated calls:
held maximum remains exactly the original one, both before and after original
turn return. It checks error's actual worker pointer, no facts/events/additional
root debit and two fixed missing-profile children reaped. Affected R0863 control
covers actual original/foreign turns, retained pending/input refusal and shared
control under the loan; another two fixed children reaped. These are four actual
Node cases, not positive original ready/call. Unique absent profiles prevent key/
runtime/VM/provider. No broad manual suite or repeated unchanged check.

Successful combined journal/input binding, async cancellation during an actual
reservation, uncertain transaction and after-reserve failure are implementation
paths, not upgraded to native qualification here. Current fixed broker emits no
call. Positive original call/producer/VM/inheritance/process-tree/fault evidence
is owned by4/4.4. Native refusal/held-count controls cannot substitute for it.
Canonical/INDEX/book/live/task/pointer sync; README objective/layout/commands,
product wire/SDK/schema/macros stable. Scoped original fresh-hold/attempt/error
facts promoted, no general lesson. Full CI/fresh complete API38.3 and remote38.4
remain later; historical API cache is not fresh reference qualification.
