---
answers:
  - How does original guest launch retain stdio through setup or spawn failure?
  - When can the original guest builder release its held descriptors?
  - Does retained launch Command allow a new launch, deadline or pipe-role switch?
---
# Retained original guest launch builder

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.2.2.1; REASONBRAID-REPAIR-0884.
Parent243a1053/R0883 holds the original pipe but does not change fixed roles.
Transfer work is split before code: original builder custody first; fixed-role
transfer coordinated with actual Python pipe binding next. No stdio switch here.

HostGuestWorker now stores its actual launch_command before moving original
control or source stdio into it. Fixed installed program, held source family,
argument-free isolated flags, private environment/work and original clock/fresh
Node startup admission stay the existing path. Source input socket still moves
to stdout1; stderr remains null, and reply pipe ends remain with original bridge.
No caller Command, FD, labels or new deadline enters the public owner.

Guest launch reuses the fixture's existing private spawn_command helper through
an internal host-admission-only export. It checks actual builder/child state,
spawns from the retained original Command, stores the actual Child first and
only then drops the parent builder/stdio copies. Helper behavior is unchanged;
there is no public command launcher, record-to-child constructor or new retry.
Successful guest ownership marks started only after that actual handoff.

A setup/spawn error leaves the actual Command and any moved stdio with the
original HostGuestWorker returned in its existing error owner. The original
root, remaining source bridge/pipe and actual child, if present, remain there.
Exclusive stop closes original control, waits only the exact owned direct child,
then drops the failed builder before original bridge teardown. Interrupted waits
retry as before; lost wait is retained and never retried. Error, snapshot or
absence of Child grants no refund, known usage, fresh turn or permission to
restart. Drop/exclusive finish retain existing no-detached-cleanup behavior.

This prepares custody for fixed reply-role transfer without changing either
Python entrypoint. Broker stays preparation-only, original pipe unused, R0881
socket publisher a controlled-peer candidate only. R0882 forbids a socket reply
reader in the running broker. Python pipe binding/roles and exact Call receipt
are still pending, then exchange/inference/VM join. Native4.4 unexpected-rights/
inheritance, clock-origin and current-profile gates remain before opt-in.

Focused cargo fmt --allf6ac75/22e352 exit=0. First compile120c85/4cbffd exit=101
E0277 in new test: Stdio has no direct UnixStream conversion. No runtime/Node
command ran; first raw/native builder-1 retained. Corrected test to the existing
OwnedFd conversion already used by production code, no production change for
that error. Commands through project_env:
- cargo test -p reasonbraid-node --lib
  original_guest_builder_failure_keeps_actual_control_and_reply_reader_until_cleanup
  -- --nocapture,df924b/a86a2f exit=0/full:1pass77filtered0.02s/49.73s compile.
  Actual missing-program Command retains original control socket and pipe reader
  on spawn error; no retained child, peer read remains pending and pipe write
  succeeds. Explicit builder drop yields socket EOF and writer BrokenPipe. No
  manufactured original Node/readiness/process receipt or usage capability.
- cargo test -p reasonbraid-node --test worker_delivery
  guest_source_call_controller_retains_original_reservation_failure_without_retry
  -- --nocapture,df924b/1c4aac exit=0/full:1pass40filtered0.32s/1m22s compile.
  Actual two-case Node source/wrong-family path preserves original root/local/
  hold/error/order state, no new call facts/events, both direct children reaped.
Raw/native target/guest_reply_pipe_2026-10-27/builder-2 and node-builder-1.
No provider/key/runtime/VM, positive original pipe consumption or actual
concurrent-spawn inheritance qualification; no broad manual unchanged suite.

Scoped original builder/child/descriptor custody promoted, no extra general
policy. Canonical+INDEX/book/core live docs/tree/frontier/index/pointer sync.
README objectives/layout/standard commands, public product wire/SDK/schema/macros
unchanged. Full CI/fresh API38.3 and remote38.4 remain later.

Required DEV_NOTES rotation: preflightaf4cbe exit=1 measured663B headroom below
872B p90. Public rotate_changelog.py --ledger dev-notes --apply02ba8e/a4ee65
exit=0:44th rotation retires10/keeps89,67185B with8815B headroom against8720B
rotation target. Git retrieval and thresholds preserved. No code inputs changed
or focused runtime tests repeated for the doc rotation.
