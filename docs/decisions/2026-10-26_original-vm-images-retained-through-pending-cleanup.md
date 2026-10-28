---
answers:
  - How do original VM image descriptors survive pending child cleanup?
  - Can cleanup completion turn an uncertain VM execution into success or unused work?
  - Was the pending-cleanup defect reproduced with a live VM?
---
# Original VM images retained through pending cleanup

Owner: PEER-COLLAB.4.3.2.2.2.4.1; REASONBRAID-REPAIR-0823. Priority P1 before
affected VM scope reuse/launcher. Context: cleanb2fe0540/DOC0311, hooksac9ef2/
post8acfb6 precede ownership. Public project VM/program/composite/prepared
profile/source/cleanup contracts read31fcb6/de9aa0/b2336d/175dd4/e792da/7b5a26;
no external/submodule implementation inspected. Roadmap14/17.4/16.12/book reviewed.

Finding: existing Images.__exit__ unconditionally closes source/disk descriptors.
vm.run can propagate monitored CleanupPending with an original live child, or a
public runtime query's pending owner. Prepared-guest diagnostic callers leave
Images before outer recovery; descriptors can close before original cleanup is
consumed. This is a source/controlled ordering defect, not an observed native VM
failure or proof about escaped descendants. Owned and repaired before reuse.

Baseline472363 exit=1/full: selected test_harness_guest_cleanup.py has1pass/
3errors in0.017s. Actual small image opening/pinning/owned descriptors and4KiB
private disk use injected geometry/qualification and original synthetic child.
Original context propagates both pending forms without consumption; normal
closure passes. Native baseline receipt/log retained under
target/guest_image_cleanup_2026-10-26/baseline-1. No VM, OS child, provider,
large input/image bank or native guard relaxation needed for this reproduction.

Decision: Images exit handles monitored pending via the existing original-child
PublicCommandCleanupPending while original images/work remain held. A public
query pending owner is consumed directly, preserving that same owner's public
idempotency. Cleanup retry never retries execution. finish_before_unwind keeps
scopes alive through live-child failure/interruption; already-reaped uncertainty
refuses without signaling/waiting again. Only after consumption/refusal does
finally close images. Successful cleanup still raises Refused for the uncertain
execution/query. That refusal cannot establish that execution never started;
callers retain unknown accounting, never success/known-unused/usage/refund.
Normal exception/exit closure behavior remains unchanged.

Final3c6833 exit=0/full: python3 -B scripts/project_env.py python3 -B -m unittest
discover -s scripts/tests -p test_harness_guest_cleanup.py;4tests/0failure/0error
in0.016s, no source edits after final-2. Earlier c6a3da4pass0.015s is retained;
only test observations changed to avoid throwing inside the synthetic reaper,
so a regression fails assertions after reaping rather than stranding its retry
loop. Production unchanged after first final check. Native actual logs/receipts
under target/guest_image_cleanup_2026-10-26/{baseline-1,final-1,final-2}.

Controls observe real source/disk/work descriptors open during two cleanup
attempts across KeyboardInterrupt, then pipes/images closed. Original public
query owner remains idempotent after consumption, already-reaped pending refuses
without a reaper call, ordinary original error/closure persists. Small geometry,
qualification and child are synthetic; no native VM cleanup, full images,
process-tree/restart, real provider/issuer/PG, cap/permission matrix, actual
host-label qualification, full CI or live/default route is established.

Normal SCRIPT-CONTROLS remain active. Typed fixed launcher session/config and
host structured-result foundation4.2 follows; actual native3.3.4/38.3 gates remain.
Book/live/task/INDEX align; README/objective/layout/commands, wire/schema/SDK/
macros stable. Concrete finding promoted here; no general lesson or authority
inferred from console output or a cleanup receipt.

Final pages777486/book8dc08e/cached APIc2c538 exit=0 sequentially.
Paragraph spacing only after pages, no new headings/terms. No fresh Rustdoc
or broad bank.


## 2026-10-28 — Original coupled native pending cleanup

R0915 now qualifies one actual original Node/VM/Call/source held-POST cancellation
through labeled injected pre-signal refusal and recovery interruption. Original
image/Call/CA/profile/work descriptor pins remain held until the real original
reaper consumes QEMU; images release afterward, both exact causes remain retained
and original source/guest/TLS cleanup preserves unknown/full-root accounting.
Production environment, stdio, work cuts and source selection remain unchanged.
This extends scoped native evidence, not hostile-tree, actual OS-fault, Linux,
known outer-result or trusted-adapter authority. Evidence: docs/tasks/PEER-COLLAB.md,
PEER-COLLAB.4.3.2.2.2.4.4.5.5.3.2.
