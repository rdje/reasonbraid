---
answers:
  - Can the handoff census establish a clean workspace when process inspection is denied?
---
# Handoff census requires process visibility

- **Type:** reproduced diagnostic defect; repair pending
- **Date:** 2026-10-22
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.28, P1 after the running R0753 component commit
- **Observed at:** 2dd25f45, with the scoped R0753 repair under verification

The ordinary `bash scripts/check_no_background_jobs.sh` invocation under this
session's restricted execution returns 0 and prints `handoff: OK` while the
required PostgreSQL runner, compiler, library test command and log collector
are running. The same script with native process access returns 1 and reports
13 live project processes. An independent own-PID `ps` invocation receives
EPERM under restricted execution and succeeds natively. These are paired
observations over known-present work, not an absence inferred from silence.

The script suppresses process-command stderr and does not check the failed
`SNAP` and `LSOF` assignments before classifying their empty outputs. Its
`set -uo pipefail` does not stop on a failed assignment. Empty observations
therefore reach the success message. This affects the diagnostic guarantee;
it does not establish a defect in R0753's replay implementation.

The repair must distinguish a successful empty census from an unavailable or
unusable census, refuse the latter explicitly, and preserve both native
blocking positives and legitimate empty results. Existing process-shape and
lifecycle controls remain required. It must not weaken the checker, change
host policy, or grant itself access. Until that repair qualifies, handoff
claims require native inspection with a positively verified visibility check.

The active plain-replay leaf retains ownership of its current verification;
finish and commit that component before changing this checker. The pending
P1 leaf is scheduled before the longer adjacent confirmation.

Full paired output is retained under target/peer_plain_replay_r0753/repair/:
`handoff_sandbox_while_running.log`, `handoff_native_while_running.log`.
The native process sample in the same custody independently identifies the
owned runner and compiler. The count is a snapshot, not a lasting population
or exhaustive process-history claim. A durable intentional-denial control is
part of the owning repair leaf's acceptance.
