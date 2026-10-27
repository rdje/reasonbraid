---
answers:
  - How does the original source call controller retain setup and launch failures?
  - Does repeating or misordering a source setup step restart preparation or a producer?
  - Is source readiness a provider grant or cleanup fact?
---
# Retained original source setup and readiness

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.2; REASONBRAID-REPAIR-0873.
Parentafd3eabf/R0872 retains actual reservation state outside its future. This
extends that controller through fixed setup/readiness; running marker/transport/
cleanup3 and original late proof remain separate. No default adapter opt-in.

GuestSourceCall.prepare() consumes only its actual retained input into the
existing no-selector prepare_fixture. Keep PreparedGuestSourceFixture or the
actual GuestProducerInputError, including actual pending/endpoint/worker loan.
launch() consumes only that retained fixed preparation. Success holds actual
HostFixtureWorker; GuestSourceLaunchError retains whole pre-launch preparation
or actual process owner/stdio/child on failure. No caller paths/command/FD/labels/
new deadline or copied custody/phase constructor is accepted.

receive_ready() runs only from Running and uses the same original fixed launch
cut. It holds actual producer through the synchronous read, then stores Ready
or ReadinessFailed with original io error and actual producer owner. Readiness
is available as a borrowed original data view, without another channel read.
HostFixtureWorker now also exposes its already-received readiness as data;
metadata grants neither Dispatch/provider work nor cleanup/accounting facts.

Every setup step checks its actual owning variant. Wrong-order/repeated calls
return the existing phase without moving/replacing custody or redoing setup.
A synchronous owner move uses Transitioning with original worker loan; if an
exceptional interruption leaves it visible, treat it as uncertain, never retry.
Normal failures preserve exact owners in typed custody variants for recovery.
The controller remains nonclone/nonserialized; public phase/custody observations
cannot construct it. Original once source claims and absolute cuts remain in the
existing input/preparation/process path. No refund, redelivery or known outer
result is manufactured. Actual producer cleanup remains explicit and must finish
before original guest/root consumption.

Verification setup edit a330fc exit=1 asserted a one-line test assert shape;
actual rustfmt layout022a69 is multiline. No test write occurred. Changed source
fmt32cbc4 exit=0 and prior selected refusal case fcb907/cc3339 exit=0/full:
1pass40filtered0.33s/1m17s compile. Retain that scoped type/regression result under
target/source_attempt_2026-10-27/setup-1. Correct test insertion then fmt d3f05f
exit=0. Updated command through project_env: cargo test -p reasonbraid-node
 --test worker_delivery
 guest_source_call_controller_retains_original_reservation_failure_without_retry
 -- --nocapture. d463bc/d950cb exit=0/full:1pass40filtered0.34s/40.59s compile;
raw/native target/source_attempt_2026-10-27/setup-2. This is a setup defect, not a
changed production failure; the first run does not claim new assertions.

The updated two-case actual Node control exercises wrong-order and repeated
prepare/launch/readiness both before reserve and after original refusal. It keeps
phase, same actual error and original pending hold, no readiness or added
producer/hold, and reaps both actual guest children. No key/runtime/provider/VM
or report/refund is produced. Changed setup branches type-check; successful
original source paths remain unqualified as stated below.

Positive original input→preparation→launch/readiness is not qualified while the
fixed broker is preparation-only. No private Node ready/call state is fabricated.
Actual positive source/cancel/fault/process-tree stays4.4, running/late proof are
next, full CI/fresh API38.3 and remote38.4 remain owned. No broad manual suite.

Scoped setup/readiness/custody contract promoted, no general lesson. Canonical+
INDEX/book/core live/task/pointer sync. Product wire/SDK/schema/macros and README
objectives/layout/standard commands remain unchanged.
