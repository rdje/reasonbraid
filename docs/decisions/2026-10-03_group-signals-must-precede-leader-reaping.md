---
answers:
  - Why must owned process-group signals precede reaping the leader?
  - How does the harness observe completion without releasing a PID?
  - Why does native Darwin cleanup require a bounded zombie-group census?
---
# Group signals must precede leader reaping

- **Type:** `defect + repair`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.1.2.2.1`, REPAIR-0685.
- **Status:** identified diagnostic consumers repaired; monitored runner still due.

Implementation update, 2026-10-27 (R0895): a native cancellation discriminator
observes successful TERM followed by KILL/EPERM before WNOWAIT exposes the exit.
Final-signal confirmation now waits for that visibility inside the existing
one-second cleanup budget, then applies the same exact zombie-only census while
the original PID is still held. Direct wait receives only the remaining budget.
Unavailable/extra-member census and unresolved exit still refuse; no signal is
sent after reaping. Evidence and limits: `docs/tasks/PEER-COLLAB.md`, R0895.

## Before, impact and ownership

The shared public-query cleanup helper sent TERM, waited/reaped the direct child,
then sent KILL to its numeric process-group identifier. The normal query path
also waited before entering cleanup. The synthetic broker polled, and the guest
boot/metric diagnostics waited, before their final group signal. Reaping releases
the PID while it still names the target of a later signal: a reuse window could
signal a newly created group. No actual PID reuse or unrelated-process signal
was observed. The ordering defect is reproducible without attempting either.

`target/peer_harness_owned_cleanup_before.json` records the original helper's
exact TERM → wait/reap → KILL → wait/reap order through a synthetic child and
intercepted signal calls; zero OS signals or foreign PID access occur in that
witness. The priority is a prerequisite for native parent supervision, owned
before code changed. This is not a report left without a repair.

## Fix and public boundary

`scripts/harness_owned_child.py` requires a caller-owned session leader launched
with start_new_session=True and exclusive ownership of reaping. Admission
requires the public waitid/WNOWAIT API and default SIGCHLD disposition. Completion
uses WEXITED | WNOHANG | WNOWAIT: observe exit while the child remains waitable,
without poll/wait consuming it. [Python's public waitid contract](https://docs.python.org/3/library/os.html#os.waitid)
provides these flags. Missing/changed ownership and an already-reaped child
refuse without signalling. No untrusted input chooses a PID/group identifier.

TERM, bounded grace using unreaped observation, and KILL all precede the only
Popen.wait, with a one-second direct-child cleanup wait. Signals are never sent
after reaping. Errors retain unknown cleanup rather than reporting success;
pipes close even when cleanup raises. Initial OS process creation and native
calls do not have a hard realtime guarantee. Default SIGCHLD is an admission
check, not protection against another thread violating exclusive reaping.

The helper is shared by public runtime queries, the synthetic inference broker,
boot diagnostic and direct-child metric calibration. Normal public-query pipe
completion no longer reaps early. Broker/guest completion uses unreaped waitid,
with deadline/cancel/size refusal retained. The metric producer samples before
cleanup consumes the PID. No Rust/node dispatch path changes.

## Surprising native result: do not suppress permission failures

The first repaired positive query refused cleanup. A native exact-owned-child
probe independently observed WNOWAIT completion, Popen.returncode still null,
getpgid errno3, and both killpg TERM/KILL errno1 (EPERM) for an exited leader
with no living descendants. The same occurs outside the tool sandbox; it was
not classified from a sandbox-only result. Direct-child wait then returns0.
`target/peer_harness_owned_cleanup_native_errno.json`.

The installed public libproc header exposes proc_listpgrppids; the bounded ctypes
binding uses int group id, buffer pointer and int byte capacity. A fresh native
living/exited-unreaped pair returns count1 and exactly the owned PID in both
states, errno0. `target/peer_harness_owned_cleanup_native_groups.json`. This
establishes the public count/ABI behavior on this host without reading OS
implementation. The native observation explains why treating every EPERM as
successful cleanup would be unsafe, and why a completed leader alone is not
sufficient evidence about descendants.

For Darwin EPERM only, the helper accepts the irrelevant signal solely when a
public bounded two-PID census returns count1/errno0 and exactly the held exited
leader PID plus an unused zero slot. Extra/missing members, a different PID,
nonzero errno or unavailable ABI/census remain unconfirmed. The leader is still
unreaped throughout this check. ESRCH means the group is nonexistent while the
PID remains reserved. Other platforms do not inherit the Darwin EPERM exception.
This does not prove hostile descendants cannot escape their group, or total
process-tree resource usage. Trusted fixed helpers remain the scope.

## Controls, actual regressions and durability

Six new controls cover exact signal-before-reap order, missing/changed ownership,
already-reaped zero signalling, signal/wait uncertainty, strict native census
falsifications, and actual exited-child reservation through the final signal.
A native exited-leader/living-descendant pair returns count2 with both exact
owned PIDs in the two-slot census and refuses the zombie-only exception; the
final group KILL consumes cleanup. This falsifies dropping an extra member at
the small buffer boundary. The retained timeout/cancel and exited-leader/live-descendant controls pass.
Affected suites: 49 tests, zero fail/skip, native run with synthetic HTTP/TLS only.
`target/peer_harness_owned_cleanup_affected_controls_final.log`.

An initial control pass patched the global subprocess.Popen factory; the new
isinstance check consulted that patched callable as a type and raised. Capture
the published Popen type at module import for ownership checks, separately from
the observed factory; the metric binding receives the same fix. Correct the
uncertain-cleanup fixture to execute real cleanup before injecting uncertainty,
so it never bypasses consuming a real child. Failed controls/logs remain. The
first process census accidentally matched its invoking shell; the corrected
exact finite Python fixture census is empty and signals no process:
`target/peer_harness_owned_cleanup_failed_fixture_residue_verified.json`.
No failed fixture remains in flight; its finite body had ended before census.

Final actual five public queries qualify with no VM/provider workload:
`target/peer_harness_owned_cleanup_queries_native.json`. Actual metric calibration
still qualifies, child exit0/reaped true:
`target/peer_harness_owned_cleanup_metrics_native.json`. These regressions run
natively outside the tool sandbox. Installed OS/Python libraries/binaries are
necessary read-only inputs; all outputs remain private on the repository volume.
Book builds and doctrine checks pass; no overall category/security gate change.

Next: `.4.3.2.2.2.1.3.1.2.2.2` owns the monitored runner, unavailable hard/tree
bounds must refuse before launch. Streaming images and guest regression follow.
No new real-node option or production qualification follows from this repair.


## 2026-10-28 — Preserve simultaneous cleanup exceptions

R0914 retains every caught TERM/grace, reap-clock, final-KILL and wait exception
instead of keeping only the first interrupt or replacing it at wait. Multiple
actual exceptions propagate as BaseExceptionGroup after the same final-group-
attempt/only-wait sequence. Single exception, single wait-timeout refusal and
explicit false-group confirmation behavior remain unchanged. No deadline,
post-reap signal, retry or group/hostile-descendant guarantee is added. Focused
evidence and remaining original native owner: docs/tasks/PEER-COLLAB.md,
PEER-COLLAB.4.3.2.2.2.4.4.5.5.3.1/.2.
