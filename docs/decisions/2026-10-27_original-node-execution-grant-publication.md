---
answers:
  - How does the original Node publish an execution grant after child startup?
  - What happens when the original execution admission future is canceled?
  - Does a published execution grant prove peer consumption, usage or VM completion?
---
# Original Node execution-grant publication

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.2; REASONBRAID-REPAIR-0878.
Parent1826a6bd/R0877 adds the original parent's one-time execution slot. This
adds the corresponding original Node publisher. The fixed Python broker still
uses preparation only: it never arms execution, invokes the VM or publishes a
Call. Protected reply and fixed coordinator are next; no working end-to-end VM
turn or trusted adapter opt-in is claimed.

HostGuestWorker.grant_execution().await accepts no inputs. It claims an atomic
once flag before checking/awaiting, requires actual SourceBroker mode, original
received readiness, retained child/no lost wait, no earlier call or producer
attempt, original live control, held sources/program/work and original work cut.
Fresh original Node Schedulable and check_admitted_host_startup canonical
scope/binding/closure/deadline/epoch/parent-window checks are queried here,
independently of earlier launch admission. No call hold/Dispatch is created.
The original root was admitted already and remains held throughout.

A private guard borrows the actual worker across admission await. Canceling that
future or returning an error shuts down original control and leaves the actual
root/child owner retained, with the attempt still claimed. Unpolled futures do
nothing; repeated attempts close control and do not retry. Caller retains errors
and performs actual original lifecycle cleanup/uncertainty accounting.

After fresh admission, live original sources/time are checked again. Unlike
pre-launch preparation's full-duration predicate, this uses the original remaining
work cut; it grants no renewed lifetime. A private encoder derives only
protocol=2, kind=execute_guest and the actual root scope. Publication uses the
original anonymous channel and existing bounded nonblocking send, contained by
original work time and five seconds. Sources/time are checked again afterward.
No caller command, scope, port, replacement FD or deadline enters.

execution_grant_attempted/published are local diagnostic flags. Full send is not
peer consumption, successful VM execution, cleanup, provider permission, known
usage or settlement. Failure/absence proves no lack of partial/full peer receipt.
The original call receiver and producer binding now also require this same
owner's full-send diagnostic; copied labels cannot satisfy it. Fresh per-call
reservation and provider Dispatch remain unchanged and separate.

Focused cargo fmt --all510db9/aaa898 exit=0. Commands through project_env:
- cargo test -p reasonbraid-node --lib
  original_execution_frame_matches_actual_python_scope_only_parser -- --nocapture,
  b95172/caf1f8 exit=0/full:1pass75filtered0.08s/25.83s compile. Actual Rust
  scope-only bytes/prefix match strict isolated Python decoder; oversized frame
  refuses, exact fields checked. Pure data, no forged Node/readiness owner.
- cargo test -p reasonbraid-node --test worker_delivery
  guest_source_call_controller_retains_original_reservation_failure_without_retry
  -- --nocapture,b95172/438583 exit=0/full:1pass40filtered0.31s/1m02s compile.
  Two actual Node cases add unpolled and repeated premature/wrong-family grant;
  attempted/published state, actual hold and pending events remain conservative,
  both original children reaped. Existing custody/order assertions still pass.
Raw output/native results: target/guest_execution_grant_2026-10-27/frame-1 and
node-1. No key/runtime/provider/VM run or manufactured positive original ready.
Fresh positive/canceled admission, partial grant consumption and actual lifecycle
qualification remain native4.4 after fixed coordination. P1 cross-process
clock-origin/profile labels remain owned before affected VM probes and opt-in.

Scope contract promoted; no general lesson. Canonical+INDEX/book/core live docs,
tree/frontier/index/pointer synchronized. README objective/layout/commands,
public product wire/SDK/schema/macros unchanged. Full CI/fresh API38.3 and
remote38.4 remain later, no manual broad unchanged suite.
