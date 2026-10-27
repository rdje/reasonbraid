---
answers:
  - Can grant validation falsely reject an exact original deadline because of clock sampling?
  - Which clock origin governs source-mode grants after sending remaining lifetime data?
  - What producer custody survives cancellation of a source controller grant future?
  - Does corrected Node grant time qualify cross-process source lifetime containment?
---
# Contained grant clock and retained Dispatch

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.3.1; REASONBRAID-REPAIR-0874.
Parente4d89b30/R0873 retains setup/readiness. This adds contained original grant
and retains actual producer across its marker await; completion/finish2 and
original late proof remain separate. No default adapter opt-in.

Two false-refusal causes were owned before correction. Existing guard computed
remaining at nowA and added launch elapsed at nowB; an exact configured cut
could fail by nowB-nowA. A private clock seam preserves that literal predicate
without manufacturing any Node/worker/readiness. Baseline a9b890/49745b exit=101/
full:1failed72filtered0.00s, simulated1ms sampling gap rejects a valid3s cut.
Raw/native target/source_attempt_2026-10-27/grant-clock-baseline-1.

Source mode also replaces config payload lifetime with remaining data after
spawn/send, while generic grant math anchored it to earlier launched_at. The
effective old constraints min(source cut,launch+remaining payload) shrink valid
source time. Extracted same constraints and added source-origin case;6bdc20/
dd8605 exit=101/full:2failed72filtered0.00s, original3s source cut becomes1s.
Raw/native grant-clock-baseline-2. First case retains its expectation/scenario;
adding optional source-origin input does not weaken it. These are private clock
controls, not actual Node positive marker/provider qualification.

Correction uses one sampled observation and an absolute cut. Legacy cut remains
original launch+configured lifetime; source cut is the actual retained binding's
original absolute deadline, never remaining payload rebased to launch. Require
future deadline within that cut and at most5s from the one observation. Expiry
and extension still refuse; a source config snapshot supplies no new lifetime.
Fresh source/control/program/namespace checks still bracket actual original
Node Dispatch and precede any private grant byte.

Private original_grant_deadline derives a finite contained cut for the retained
controller with no caller deadline. GuestSourceCall.grant() accepts only actual
Ready, moves its exact box to Dispatching before await, borrows that owned
producer in place and invokes existing original fresh Node grant. Success stores
Granted; failure keeps actual io error and exact producer. Canceling the future
leaves Dispatching with actual child/control/marker uncertainty held, not an
async local producer temporary. Repeats only report state and never grant again.
Readiness remains borrowed original data across those producer states. Phases
are not usage/cleanup, unused-work proof, root settlement or retry authority.

Patch preflight8eb3ea refused a mistyped test path before applying changes.
534318 verified baseline helper/new-file state; retry used repository-relative
paths. No write outside the project occurred. Corrected fmtac9f56 exit=0.
Corrected focused commands through project_env: cargo test -p reasonbraid-node
 --lib process::grant::tests::original_grant_ -- --nocapture; same package
 --test worker_delivery
 guest_source_call_controller_retains_original_reservation_failure_without_retry
 -- --nocapture. Sequentiald70f64/5db544 exit=0/full:3clock controls pass,
72filtered0.00s/35.79s compile; Node1pass40filtered0.36s/1m24s compile.
Raw/native target/source_attempt_2026-10-27/grant-clock-fixed-1 and
grant-controller-1. The same reproduced exact-cut/source-origin scenarios now
pass. Negative cases preserve expiry/source extension/five-second refusal and
one clock sample per check. Node cases add wrong-order/repeated grant, no new
facts/hold/producer and two exact guest children reaped. No key/runtime/provider/
VM is used. No broad manual or repeated unchanged collection.

Separate P1 qualification boundary from scoped source inspection a8f661: Rust
sends remaining milliseconds and Python adds its entry time. Correcting Node's
absolute predicate does not prove end-to-end consumer clock containment under
startup or delayed grant consumption. Actual Node enforces its own cut before
publication; no actual provider violation is established here. Native4.4 owns
controlled original-source startup/late-redemption/cancellation qualification and
any required repair before opt-in. Details:
docs/tasks/artifacts/signoff_review/source-clock-origin-qualification.md.

Positive original source grant, suspended actual marker/cancellation/transport
and complete provider/VM/process-tree/fault qualification remain4.4 while the
fixed broker is preparation-only. No private ready/call state is fabricated.
Completion/finish/late proof remain owned; full CI/fresh API38.3 and remote38.4
are later. No broad manual verification suite is part of this slice.

Commit-doc containment: preflight6994e7 exit=1 found CHANGELOG487B headroom
below derived872B p90. Published --applye3f5eb exit=0 performs92nd rotation:
9retired/116kept87,157B/head8,843B versus8,720B target, Git retrieval retained.
No threshold change or repeated code verification for this doc-only change.

Scoped grant clock/custody contract promoted, no general lesson. Canonical+
INDEX/book/core live/task/pointer synchronized; product wire/SDK/schema/macros
and README objectives/layout/standard commands remain unchanged.
