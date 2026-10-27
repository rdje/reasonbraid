---
answers:
  - How does a source call retain original state when its reservation future is interrupted?
  - Does repeating a retained source reservation step create another hold or retry?
  - Can source phase data reconstruct an original input or controller?
---
# Retained original source reservation controller

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.1; REASONBRAID-REPAIR-0872.
Parenta21c31b7/R0871 can record original root uncertainty while actual loans
remain. This begins call-attempt choreography; fixed setup/running/late proof
stages and actual positive source/native qualification remain separate.

HostGuestWorker.prepare_source_call() returns inert GuestSourceCall before
async work. It reads no profile/call, reserves no hold and starts no child.
The original worker reference and actual custody stay private; no clone/serde
or constructor accepts a phase, copied snapshot, descriptor or command.

reserve() moves from NotStarted to Reserving before awaiting the existing
original no-selector reserve_producer_input factory. If the future completes,
store the actual GuestProducerInput or actual GuestProducerReserveError with
its retained worker and any actual pending/endpoint owner. If its future is
abandoned while suspended, the controller still owns Reserving and original
worker borrowing. That state is uncertain, not proof no hold committed; original
factory cancellation keeps its spent attempt and requests guest cancellation.
An unpolled future has performed no step. Repeated reserve calls on any other
phase simply return that existing phase; no second query, hold or retry occurs.

GuestSourceCallPhase is read-only data. InputReady is no Dispatch/provider or
cleanup permission. custody() borrows the actual variant; reservation_error()
exposes the same original failure. into_custody() transfers exact original input,
error or worker loan for explicit recovery; it creates nothing from a label.
Public custody values cannot construct a controller. The original worker-wide
once claim remains in the factory, so another inert wrapper cannot reset it.

A journal error or interrupted Reserving boundary cannot reconstruct pending
from stored data. Retain this controller and original worker, record bound
uncertainty through that worker when needed, and keep all actual process/call
owners through cleanup. Drop releases no conservative local/root charge and
supplies no known result, refund, automatic retry or redelivery. Later setup and
marker waits will use the same retained owner rather than async temporaries.

Focused command through project_env: cargo test -p reasonbraid-node --test
 worker_delivery guest_source_call_controller_retains_original_reservation_failure_without_retry
 -- --nocapture.9b62af/be3736 exit=0/full:1passed40filtered0.29s/1m10s compile.
cargo fmt --all27ec8c exit=0. Raw/native result retained under
target/source_attempt_2026-10-27/reservation-1.

The selected control uses two actual Node/SQLite/local cases: premature source
and wrong source family. An unpolled reserve leaves NotStarted; actual failure
retains original worker/error, repeated step preserves that exact error object
and existing held maximum. into_custody transfers that same actual failure.
Both actual guest children are reaped, original turn returns, no added root debit,
call facts, events, key/runtime/provider/VM. Positive ready/call/reservation and
cancellation after a suspended actual journal boundary remain4.4; no private
Node state is fabricated to bypass the preparation-only broker. Type/control
coverage does not qualify those branches. Setup/running stages remain next,
full CI/fresh API38.3 and remote38.4 remain owned. No broad manual/repeated suite.

Commit-doc containment: changed-ledger preflight3bb11b exit=1 found DEV_NOTES
736B headroom below derived872B p90. Published dev-notes --apply4e0c88 exit=0
performs43rd rotation:11 retired/87 kept,67,274B/head8,726B versus8,720B target.
Git retrieval retained; no cap change or repeated code test for doc-only changes.

Scoped reservation-state/custody contract promoted, no general lesson.
Canonical+INDEX/book/core live/task/pointer sync. Product wire/SDK/schema/macros
and README objectives/layout/standard commands remain unchanged.
