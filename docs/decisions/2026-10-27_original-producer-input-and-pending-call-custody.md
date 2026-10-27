---
answers:
  - How does producer input retain the actual pending call and original worker loan?
  - Can equal scope labels replace original-turn identity for source handoff?
  - How are failed or repeated producer-end transfers kept conservative?
---
# Original producer input and pending-call custody

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.2.3; REASONBRAID-REPAIR-0863.
Context: clean601cd600/R0862 owns actual private pair and fixed source-family
launch. This completes bridge/input library scope, not actual positive call/
producer execution: fixed broker still prepares only. Fresh Node hold binding3,
fixed producer4/VM execution and actual qualification4.4 remain pending.

HostGuestWorker.prepare_producer_input consumes actual PendingHostCall, not a
hold snapshot or caller labels/FD/command. Returned GuestProducerInput retains
that pending owner and borrows the exact original worker. Its private endpoint
and original stored offer are available only to future fixed consumer code; no
public descriptor extractor or reconstructed-label constructor is introduced.
All new types have static Debug, no Clone/serde/public field constructor. Shared
worker operations remain possible while the original turn/call loan is live;
exclusive worker finish cannot consume that original worker through the loan.

Claim the original worker's single handoff attempt before checks. Require exact
std::ptr::eq of pending.turn and worker.turn, explicit source mode, original
ready/stored call, retained original child state, original source/work/time
checks and exact configured policy maximum/scope. Copying matching scope labels
or a hold record cannot satisfy original object identity. A small mutex protects
the producer Option, allowing the actual endpoint move via shared worker access
without mutable-worker E0502 or a duplicated stream. Take once only; no retry/
recreated lifetime or source authority from absence. Bridge check validates
available descriptors only; a consumed empty slot is not origin/cleanup/usage
proof. The moved owner's check validates its actual endpoint CLOEXEC flag,
original stored-offer pointer, pending/worker/policy association and original cut.
No fresh spending admission, producer startup, Dispatch, usage or cleanup follows.

Construct the custody owner before attach, so every refusal returns
GuestProducerInputError containing it, including actual pending and any endpoint
already moved. Failure cancels original control but preserves conservative
hold/worker custody; another wrapper cannot reset the attempt. into_parts returns
that owner; into_pending abandons this unlaunched input, closes any moved endpoint
and returns the exact pending call. This grants no retry/refund or cleanup fact.
Original source/producer caller must retain its owners through actual cleanup;
no raw FD or diagnostic can substitute. Original Node fresh hold and per-boundary
Dispatch/producer authentication remain separate requirements.

Focused controls through project_env:022e0d/8b7514 exit=0/full for both commands:
- cargo test -p reasonbraid-node --lib
  guest_source_bridge_moves_original_producer_once_and_keeps_endpoint_checks_local
  -- --nocapture:1passed/0failed/67filtered,0.00s,compile45.15s.
- cargo test -p reasonbraid-node --test worker_delivery
  guest_producer_input_refusal_retains_exact_pending_under_original_worker_loan
  -- --nocapture:1passed/0failed/37filtered,0.36s,compile1m10s.
Raw native log/results target/guest_source_bridge_2026-10-27/input-pair-1 and
input-node-1. No warnings. cargo fmt --all014fef/d08bd7 exit0. Interface reads
confirm policy maximum is Copy data and HostCallHold lacks PartialEq; controls
compare its actual fields rather than requiring new equality semantics.

Standalone actual anonymous endpoint control moves publisher and producer once,
refuses repeats, retains CLOEXEC and actual byte/EOF behavior after slots empty.
This is not a positive Node-bound handoff proof. Selected Node control uses actual
original and another actual turn, original pending holds, two fixed source
children with unique absent profiles, premature/no-ready/call and foreign-turn
refusals, repeated attempts and original pending recovery. Shared cancellation
remains legal while returned input owns the loan. Children reaped, original
scope/attempt/binding/deadline return and both roots retain parent consumption;
no call facts/pending events/stub events. No key/query/VM/provider. Reservations
create durable holds and dropping them retains conservative charge. The prior
book's ambiguous no call changes wording is clarified to no call facts/events/
added root debit; actual reservation remains visible. This is a scoped claim fix,
not evidence that the call table stayed unchanged.

Actual positive original ready/call is not fabricated: current fixed source
broker emits no call, so successful Node-bound transfer/actual fixed consumer/
concurrency/inheritance/process-tree qualification remains4/4.4. No source-only
probe, bool or empty slot is upgraded to those claims. No broad manual suite or
repeated unchanged check. Canonical/INDEX/book/live/task/pointer sync; README
objective/layout/commands/product wire/SDK/schema/macros stable. Scoped original
loan/once/custody facts promoted, no general lesson. Full clean CI/fresh API38.3/
remote38.4 remain later; historical cached API is not fresh qualification.
