---
answers:
  - Can a prepared guest session execute only once under its original deadline?
  - What bounded host observations can the fixed guest producer return?
  - Can guest console text, a successful child exit or a result object settle usage?
---
# Consuming original guest execution and host data

Owner: PEER-COLLAB.4.3.2.2.2.4.2.3; REASONBRAID-REPAIR-0826.
Context: clean29f8cc08/R0825, hooks7c1301/post39ecf6 precede ownership.
Original Session/Images/fixed VM run/query/monitor contracts31fcb6/329ff9/82cd0b
reviewed with roadmap14/17.4/16.12 and current book. QEMU version is derived from
the pinned public runtime constant, never guessed. No external implementation
inspection. New primitive remains fixed candidate execution, not a live route.

Decision: GuestSession.execute(host_control_port) consumes its original owner
before checks/I/O. It accepts no command, image, process or receipt override.
Preparation's original finite deadline/callback remain: a private signal adapts
the original callable to existing is_set consumers. Add optional deadline to
canonical vm.run; supplied cut bounds public version query and VM work, with
fresh admission before the latter. Legacy default query+5/work+45 timing remains.
Existing wall_guard_seconds is maximum policy45; explicit original_deadline_applied
records an additional original cut. Cleanup/source readback may outlive work
without renewing admission. No broker or provider route is created by execution.

This same owner closes resources after consumed success/refusal. Exception paths
forward active original pending cleanup through Images even when execute was
called outside a with block. Cleanup occurs before runtime/FIFO/work/profile
close; no execution retry, known-unused or refund is inferred. Reuse/closed owner
refuses. Caller still needs original Node admission and actual native qualification
before any production/compiled adapter option; the primitive grants neither.

GuestExecutionResult has no public constructor. Only the same producer tuple is
admitted with original artifact hash, explicit original cut, exact bounded stdout/
stderr bytes and consumed/reaped child facts. Fields are immutable; data() returns
a copy. Result includes original relative attempt, child outcome/exit, reaping/
group confirmation, explicit output completeness and input readback facts; raw console remains untrusted.
provider_usage and outer_outcome are always None, launch_qualified false. A
successful child exit is not agent/task completion; missing group/readback facts
stay uncertain data. A copied/edited data dictionary cannot settle any ledger.

Final18d459 exit=0/full: python3 -B scripts/project_env.py python3 -B -m unittest
discover -s scripts/tests -p test_harness_guest_execution.py;6tests/0failure/0error
in0.198s. No source edits after run-2. Earlier4627316pass0.160s retained;
explicit output_complete preservation and its assertion justify the changed
source recheck. Actual logs/receipts under
target/guest_execution_2026-10-26/run-1 and run-2. Actual small protected Session/image/FIFO/
owned output/source readback scopes use synthetic geometry/runtime/query/producer,
no OS process or VM. Controls cover exact original binding/once/close, immutable
bounded console/child data ignoring fake usage/outer claims, expired-before-
producer/no retry, oversized/foreign/unreaped/bool-exit/renewed-clock refusal,
reaped group/input uncertainty, and original pending cleanup outside context.
Canonical vm.run with controlled clock100 preserves default query105/work145
versus supplied original103/query103/work103. This is propagation evidence, not
actual installed runtime/VM timing or native calibration.

No actual query/VM/large image/provider/issuer/PG/process-tree/restart/cap/permission
matrix/full CI/live qualification. Normal affected SCRIPT-CONTROLS remain active.
Next4.3 owns original Node guest control/broker/channel attachment and fresh per-
call allowance before inference wiring; later4.4/native3.3.4/38.3 precede actual
launcher/compiled SDK5 opt-in. Book/live/task/INDEX align; README/objective/layout/
commands, wire/schema/SDK/macros stable. No general lesson or extra authority.

Final pagesd0e1d5/bookc05d42/cached API57088e exit=0 sequentially, no
fresh Rustdoc or broader bank.
