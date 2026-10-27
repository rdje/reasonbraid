---
answers:
  - How does the source call controller collect original completion without new spending permission?
  - What survives producer finish when an earlier IO error or child wait failure exists?
  - Does a Stopped source phase resolve usage or settle the original root?
---
# Retained original completion and finish

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.3.2; REASONBRAID-REPAIR-0875.
Parentcdc46aa5/R0874 retains Dispatch and correct original Node clock. This
completes retained call choreography within implementation/focused scope;
original stopped facts/outer late proof and actual source/native remain later.

GuestSourceCall.receive_completion() accepts only its actual Granted producer,
with no caller result, receipt, usage or deadline. The existing original collector
gets a finite5s read wait, checks held sources before/after, and retains the same
producer with CompletionReceived or actual io error in CompletionFailed.
Collection may outlive spending admission, but this method sends no new grant or
starts work. Source spending/cancellation/clock-origin containment still needs
the explicitly owned native4.4 qualification; no end-to-end claim is made here.
Already collected completion is a borrowed metadata view without another read.
HostFixtureWorker adds the same already-collected data view, not accounting proof.

finish() accepts only actual process-owning states: running/readiness/grant/
completion, or launch's actual Process error. Close original control and consume
that exact HostFixtureWorker.finish direct-child wait. Retain prior readiness/
grant/completion/launch io error beside the actual StoppedHostFixture. A wait
failure retains its HostFixtureProcessError, including original actual process
owner, and that earlier io error separately. No original cause is replaced by a
phase label. FinishFailed never reattempts wait; underlying lost-wait custody
also refuses unsafe rewait. Early/no-process states and repeated finished steps
stay unchanged; BeforeLaunch preparation is not mistaken for a child.

Stopped means original direct-child outcome retained, not measured usage,
descendant-cleanup proof, unused/known call fact, root settlement or retry.
CompletionReceived also supplies no such authority. The actual stopped owner
must go through original bound fact resolution and trusted outer proof after
cleanup. into_custody transfers those exact owners/errors, never reconstructs
from a snapshot. Readiness/completion remain readonly data in received/stopped
states; original source/worker/root loans persist through the retained owner.

Patch preflight rejected a stale one-line test expectation before any source
write.94f366 verified source/new-file state, then source and observed multiline
test context were applied separately; no check ran on a presumed edit.
cargo fmt --all d57683 exit=0. Focused command through project_env: cargo test
 -p reasonbraid-node --test worker_delivery
 guest_source_call_controller_retains_original_reservation_failure_without_retry
 -- --nocapture c49677/3f9ea7 exit=0/full:1pass40filtered0.30s/1m11s compile.
Raw/native target/source_attempt_2026-10-27/completion-1. Own scoped source diff
2b98ca reviewed. The two actual Node cases add wrong-order/repeated collection/
finish before reserve/after original refusal: phase/same error/hold preserved,
no completion/readiness/new producer or facts/events, both guest children reaped.
No key/runtime/provider/VM. Positive source completion/finish and wait-failure qualification
remain4.4; no private ready/call/producer is forged for a control. Full CI/fresh
API38.3 and remote38.4 remain later; no broad manual or unchanged suite.

Scoped original collection/error/finish contract promoted, no general lesson.
Canonical+INDEX/book/core live/task/pointer sync. Product wire/SDK/schema/macros
and README objectives/layout/standard commands remain unchanged.
