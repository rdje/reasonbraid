---
answers:
  - Who owns recovering diagnostic evidence for intermittent failures?
  - Do the four November historical incidents block source publication?
  - What still blocks production qualification of the experimental runtime?
  - How are unreproduced incidents followed without inventing their causes?
---
# Unreproduced incidents retain scoped qualification gates

- **Type:** decision
- **Date:** 2026-11-06
- **Status:** active
- **Owner / source:** repo-local engineering under the director's explicit
  delegation, "Decisions are yours to take", with signoff and production quality
  required. Work owner: `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.2`.

## Decision

Engineering owns diagnosis, evidence capture and risk disposition. The director
is not expected to supply discarded process stacks, exception objects or native
signal observations.

The four historical incidents remain **open, root cause unknown**. They are not
fixed by passing repetitions or by a different repaired failure. Their P1 owners
continue to block production qualification of the affected experimental runtime
paths. Source publication can proceed after the complete clean local checkpoint
and ordinary pre-push gates, with these limitations stated, followed by actual
remote CI consumption and repair. Publication conveys no runtime activation,
release signoff, reliability guarantee or zero-defect claim.

This supersedes the task-local blanket source-publication holds recorded before
this decision. It does not waive a failing check, change an isolation or cleanup
contract, enable an experimental route, or replace any release/security gate.

## Evidence and current risk

The canonical incident records retain exact failed revisions, reproduction
commands, actual results and later observations. The table below assigns current
consequences; it does not reclassify those historical outcomes.

| Incident and causal owner in PEER-COLLAB | Established observation and missing evidence | Current protection and remaining qualification obligation |
| --- | --- | --- |
| `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.7.2.2` — task Worker | Unverified completion with an empty outer error list; original nested cause was discarded. Exact later native controls pass without attributing that failure. | Worker retains the original result, refuses a terminal report without a locally settled receipt, consumes owning joins and retains conservative journal/budget custody. R1241 exposes retained nested preparation causes. Task liveness/reliability remains unqualified for production; a recurring actual error activates this causal owner. |
| `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.12.3` — partial-output cleanup | Intentional output-write error grouped with unconfirmed cleanup; original signal/census states were lost. | Cleanup uncertainty propagates, with no successful completion receipt. R1257 retains actual signal/census evidence; R1262 repairs a separately attributed exit-visibility transition. Unknown or extra group members still refuse. Production cleanup qualification remains held; this does not establish whole-tree containment. |
| `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.1.2.3.2` — malformed-flags timeout | Original child exceeded the existing communication deadline; no stalled-child native stack remains. | Missing isolation flags still return refusal before startup admission. The original deadline/assertions remain. The committed native startup sampler is available for a new distinguishing recurrence; startup latency remains an unresolved qualification issue, not an attributed OS defect. |
| `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.1.2.3.3.2.2` — runtime cancellation ERROR | Interrupted bank printed ERROR before its deferred traceback; the actual exception remains unknown. | R1264 persists ordinary-run unexpected tracebacks before later interruption. R1265 separately fixes a demonstrated fixture readiness defect while preserving exact SIGKILL/reaping assertions. That defect reproduces FAIL, whereas the original was ERROR, so it is not assigned as the historical cause. Original cancellation/cleanup production qualification remains held. |

These are scoped safeguards and limits, not proof that every possible failure is
safe. The recorded incidents do not establish an unauthorized terminal report or
a cross-tenant effect. The existing experimental activation, B3, host, live
provider, Internet and release qualification gates remain independently binding.

The complete checkpoint on `88a80d70` is historical local evidence for that exact
revision. R1264 and R1265 have focused checks and normal hooks passing; they do
not inherit an unrun full checkpoint. The next publication boundary is owned by
`PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.3`.

## Execution and closure

1. Keep each causal leaf open with P1 priority before production qualification
   of its affected path. Current work may proceed through the separately owned
   verification/publication boundary and then the existing engine frontier.
2. A recurring failure or changed, distinguishing context immediately activates
   its causal owner ahead of feature work. Retain the actual command, source
   identity, full log and original process/exception observations. Use the
   existing native sampler for stalled startup and signal diagnostics for
   cleanup; do not ask the director to reconstruct them.
3. New failures must be diagnosed and fixed, or the affected claim/path narrowed
   explicitly before qualification. Preserve custody, authorization, accounting,
   deadlines and refusal assertions. Never make an arbitrary timeout increase
   or generic transport/cleanup error count as success.
4. Close a causal leaf only on attributable mechanism evidence and a verified
   repair. If a replacement deliberately removes the affected behavior, document
   that replacement and its independent acceptance evidence; keep the original
   root cause unknown in history. A successful rerun alone closes neither.
5. Keep incident details in their task records and current consequences in the
   book. No repeated unchanged diagnostic bank is scheduled merely to obtain a
   pass or reconstruct information that was never recorded.

The useful engineering obligation is a bounded, observable path to safe
qualification. An impossible demand for lost history is not that path, and
erasing an unresolved incident is not a substitute for it.
