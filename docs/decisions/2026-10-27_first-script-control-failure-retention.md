---
answers:
  - Where is the first failing script-control output and native status retained?
  - Can the commit hook rerun a failing script check and hide its original diagnostic?
  - Was the original R0847 hidden script-control failure identified?
---
# First script-control failure retention

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.2.3; REASONBRAID-REPAIR-0847.
Related P1 owner: PEER-COLLAB.4.3.2.2.2.3.3.4.3.

Observed recurrence: R0847 first hook7ef8a2 exits1 in PROJECT-SPECIFIC but prints
SCRIPT-CONTROLS OK4: guest_broker_call, guest_broker_inputs, guest_broker_publish,
guest_broker_worker. Source503f7f/d64d17/192310 proves the project slot discarded
first checker output, reran it for diagnostics, then unconditionally exited1.
The first checker result was nonzero; its diagnostic/status/location cannot be
recovered. It may be a module failure or checker failure before discovery. No
particular flaky test, production defect, timing cause or native status invented.
This is the already tracked P1's immediate-recurrence trigger, repaired inside
the blocking publication slice rather than pivoting dirty work.

Root cause of diagnostic loss: project slot replaces first execution's evidence
with a second execution; checker additionally displays only25 lines and collapses
module statuses to a Boolean. A passing second execution cannot explain the first.

Fix: project slot invokes check_script_controls.py --gate exactly once. That
mode runs the fixed checker once and retains full combined native output/status
on any checker failure, including crashes before module discovery. The checker
also retains each failing module's full original bytes/native status and elapsed
time. Records are fresh private directories under repository-derived
 target/script-controls-failures/failure-*/output.log and result.json.
Same-volume/root checks prevent external capture paths. A timeout keeps partial
bytes and timed_out=true/returncode=null when the API supplies no native code;
no invented -9 or zero. Console links the retained first failure; stderr is
visible without a diagnostic rerun. Success creates no failure archive; after
WORKFLOW.2 the captured scheduling summary is printed in --gate mode. Capture
storage failure preserves the original diagnostic
and remains failed. Tests, module selection, 600-second limit and gate strength
are unchanged. No dependency installation/network/foreign-repository write.

Focused polarity controls actual80e02a exit=0/full,initial5tests0.061s cover
full-byte/status custody, success, timeout unknown code, capture storage refusal
and the actual shell slot with a controlled CLI whose first7 failure would turn
zero on a forbidden second run. Later controls add checker-before-discovery
failure/success and nonrecursive --gate; actual staged checker--gate3a36ad
exit=0/full exercises the final indexed modules including those controls.
Direct staged checkaeb0cf exit=0/full names5 modules, including the new retention
controls. Raw/results target/script_control_retention_2026-10-27/controls-1,
staged-1 and gate-1. Actual broker publication final52c5dd remains unchanged.
No broad/full CI or timeout widening; normal commit hooks still required.

The original hidden cause remains unknown. Existing P1 retains immediate
investigation/fix of any next captured failure and pre-checkpoint review; passing
current staged controls is not evidence that the lost failure was understood.
Routing evidence: recurrence asks4 broker modules, historical R0813 asked14 other
modules; the same project-slot loss mechanism reproduces independent of module
family, as the actual shell polarity control proves. No unrelated failure class
is inferred or routed here.

Book/live/task/INDEX/resume synchronized; README commands/public product wire/
SDK/schema/macros unchanged. General diagnostic lesson promoted here: retain
first observation and native status before trying again; rerun is separate
 evidence, never a replacement. Scope supersedes only SCRIPT-CONTROLS's old
project-slot diagnostic retry, not every other project-specific check.

Final repaired pages99cd70/book153123/historical API cachedb2c65/diffedc289
exit=0; no source changes after final staged gate, no fresh API/full CI.

Pre-checkpoint review on2026-10-30 belongs to
PEER-COLLAB.4.3.2.2.2.3.3.4.3.1 (REASONBRAID-REPAIR-1061). It reviews the landed
repair and later changes rather than implementing capture again. The original
lost attribution remains separately owned by sibling .2; later retained failures
and their repairs do not recover the discarded original diagnostic.
