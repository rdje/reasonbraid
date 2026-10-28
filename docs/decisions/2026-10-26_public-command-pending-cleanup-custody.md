---
answers:
  - What happens when bounded public-command cleanup fails before direct reaping?
  - How does the caller retain and explicitly finish the original child and pipes?
  - Why must cleanup never signal again after direct reaping?
  - Which existing diagnostic callers still need pending-cleanup adoption?
---
# Public command pending cleanup custody

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.2.1; REASONBRAID-REPAIR-0805.
Remaining caller adoption: sibling.4, before native public diagnostics and new
worker runtime/launcher reuse. Priority P1 for owned-child lifecycle integrity.

Source bdb19c/e14f0d locates bounded_command's unconditional pipe close and
ordinary cleanup error. A failure before direct reaping supplied no explicit
child/work ownership handoff. Baseline15d7df actual1/full,0pass/1fail,0.003s
reproduces the missing child attribute against the desired ownership contract.
The synthetic Popen child owns real anonymous pipe readers but no real PID;
fault injection starts/leaves no actual child. This establishes the API custody
gap, not an observed production orphan or lost provider request.

PublicCommandCleanupPending now retains original child/work and open pipes
only when cleanup fails or is interrupted while child.returncode remains None.
It supplies no output/success/usage/refund receipt. Its fixed error message
contains no command/output. Caller catches it inside the work scope, retaining
that scope and exclusive reaping ownership until cleanup is consumed.

finish_cleanup retries only original owned cleanup, never the command. An
unreaped refusal/interruption returns the same pending owner with pipes open.
Confirmed success closes pipes and makes later finish calls idempotent. If a
child was externally reaped, or group confirmation fails after reaping, pipes
close and the operation refuses; no later call signals a potentially reused
PID. Already-reaped cleanup errors from bounded_command keep ordinary refusal
and pipe closure, preserving existing behavior without false cleanup success.

Final90d9ac actual0/full: python3 -B scripts/project_env.py python3 -B -m unittest
 discover -s scripts/tests -p test_harness_command_cleanup.py;4tests/0fail,0.006s.
Controls verify original child/work/open pipe handoff, repeated unreaped failure,
explicit later consumption/idempotence, already-reaped refusal, interruption
custody and no signals after external/late-uncertain reaping. All children are
synthetic, pipes real. No actual uncertain child was bypassed/released by tests.
Normal SCRIPT-CONTROLS also exercises affected existing modules during commit.

This closes the helper handoff slice only. Existing diagnostic entrypoints must
adopt the pending owner inside their live work scopes before their next native
qualification; sibling.4 owns that immediate follow-up. Generic exception
unwinding or retaining a Python traceback is not a cleanup workflow. Do not
claim whole-call-chain resolution, live worker safety or a real native fault
qualification from these controls. New interpreter/runtime and fixed launcher
remain.2/.3 after adoption; fresh grants/producer/cancel/native activation gates
retain their owners. No actual provider/VM/server/PG/full CI/fresh Rustdoc run.

Book/live/tree/INDEX track the P1 and remaining work. README objective/layout/
commands, SDK/channel/schema/macros unchanged. No generic lesson promoted.

Commit maintenance: first hook0c553c actual1 required literal test output and
DEV_NOTES runway. Added actual Ran4/OK in checklist; public rotation2df925
actual0,38th/14retired/62kept/57397B/headroom18603>=target17230. No threshold,
source or focused-check change. History stays linked through the ledger notice.

Second hookd8a535 actual1 only evidence signature. Matcher5021e1 recognizes
native exit=N, not unittest Ran/OK. Recorded actual90d9ac exit=0; targeted
task-acceptance d8ba37 actual0. No gate, registry, source or focused test change.

Caller-adoption implementation is now completed by R0806; see
docs/decisions/2026-10-26_public-diagnostics-retain-cleanup-custody.md. The above
pending status records the R0805 boundary. Actual native fault qualification
remains3.3.4/38.3; no production orphan or full-chain live qualification claimed.


## 2026-10-28 — Retain causes through eventual consumption

R0913 preserves initial query plus cleanup exceptions at original handoff and
retains retry, wait/sleep interruption and pipe-close causes in the original
pending owner's private errors tuple. Explicit finish_cleanup remains idempotent
after confirmed consumption; synchronous finish_before_unwind propagates retained
causes only after consuming that child or refusing already-reaped uncertainty.
Both pipe closes are attempted. No command retry, post-reap signal/wait, receipt
JSON or new accounting authority is introduced. Focused evidence and remaining
original coupled native qualification: docs/tasks/PEER-COLLAB.md,5.5.2/.3 under
PEER-COLLAB.4.3.2.2.2.4.4.
