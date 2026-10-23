---
answers:
  - Can the handoff census establish a clean workspace when process inspection is denied?
  - What does handoff exit status 3 mean?
---
# Handoff census requires process visibility

- **Type:** qualified workflow repair, REASONBRAID-REPAIR-0754
- **Date:** original observation2026-10-22; qualification2026-10-23
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.28
- **Original:** source at ea1011f8 equals the source observed at 2dd25f45
- **Custody:** target/handoff_visibility_r0754/

## Original observation and root cause

During R0753, the original checker under restricted execution returned0 and
printed handoff OK while required PostgreSQL/compiler/library/collector jobs
were running. The same source with native access returned1 and identified13
project processes. An independent own-PID ps invocation refused inspection in
the restricted context and succeeded natively. The paired original evidence is
retained in target/peer_plain_replay_r0753/repair/handoff_sandbox_while_running.log
and handoff_native_while_running.log beside it. These are known-present controls,
not absence inferred from silence.

The original script suppressed process-command stderr and ignored the failed
SNAP/LSOF assignment statuses. set -uo pipefail does not abort failed assignments;
empty observations therefore reached the success branch. Separately, --help
printed only header lines2–40, omitting Usage and Exit information. Captured
original_help.log demonstrates that omission. Neither finding concerns the
plain replay implementation.

## Qualified behavior

The checker requires both observation commands to succeed. It also requires its
own well-formed process row and a known read-only repository descriptor in the
handle census, distinguishing valid empty classification from unavailable or
unusable observations. Descriptor9 is opened after self-test probes start, so
the idle probe cannot inherit this new repository handle; it closes on every
observation outcome. Only the checker itself gains the probe marker. Existing
classification helpers and the complete classifier remain byte-exact.

| Exit | Meaning |
| --- | --- |
| 0 | Inspection qualified and the census found no blocking project work. |
| 1 | Project work is still running. |
| 2 | Invalid command usage. |
| 3 | UNVERIFIED: inspection failed or its known-present visibility checks failed. Job state is unknown. |

The program changes no host permission or policy. A denied context must use an
available authorized inspection context before claiming handoff. The help now
prints its complete leading comment block, including usage and this exit
contract. On failed self-test inspection, all owned probes are still stopped,
waited for and removed before returning3.

## Controls and native qualification

scripts/tests/test_handoff_visibility.py has12 passing methods/zero skips,
covering the healthy clear/blocking cases, failed/empty/malformed/missing-self
process data, failed/empty/cwd-only/wrong-descriptor handle data, metadata and
failed-self-test cleanup. Fixtures use repository-local roots with quotes and
spaces; every command's owned process session must be gone after consumption.
The same final corpus on the exact original source exits1:10 intended failures
and two healthy positives. Its first draft had nine failures; adding complete-
help assertions found the additional original omission. The providers are
synthetic inputs, separate from native evidence.

The tracked producer docs/tasks/artifacts/peer-collab/handoff_visibility_native.py
consumes0 on the final source. Native own-process visibility0, clear census0,
existing five-shape real-process self-test0, actual holder process/file visibility0,
known-holder census1 and after-reap census0 all qualify. The holder's command
names no checkout; its actual read-only repository descriptor makes it blocking.
The separate restricted invocation returns3 while the same holder PID/start
identity is independently present before and after; the holder then exits0.
Final report: target/handoff_visibility_r0754/native-b9ri7icl/result.json.
The actual restricted tool result and native brackets are in complete_pair.json;
source pins and qualification summary are in verified_final.json.

One earlier controller compared complete ps text rather than PID/start. The
reported Python command path changed while the lifetime key matched. The
controller failed, its45s release window expired, driver exited1 and the holder
was normally reaped0. That failed evidence remains in native-nestqkez/ under
custody. The corrected controller preserves command text but compares the
lifetime key, and the fresh complete pair above qualifies. No host defect or
exhaustive process-history claim follows. Earlier successful producer snapshots
are retained separately; they do not replace the final source qualification.

The census retains its documented scope: own-user file handles, every visible
command line, ancestry/by-name exclusions and advisory inherited cwd. Consume
known jobs and their outcomes first; a census is a current observation, not a
complete history or a guarantee about jobs started afterward.
