---
answers:
  - Can guest control remain usable while a provider call borrows the original turn?
  - When does cancellation physically close the original guest endpoint?
  - Does a failed peer-address query after shutdown mean a descriptor was closed?
---
# Guest control under original turn loans

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.1; REASONBRAID-REPAIR-0855.

Context: clean070c29ae/R0854 completes the preparation/control API foundation.
Original input/hold integration must keep a PendingHostCall loan of the actual
ActiveHostTurn while handling guest control. Reconstructing a turn from labels
or discarding the call to obtain mutable access is forbidden. Roadmap14/17.4
accounting/recovery bar remains unchanged.

Reproduction: selected Node control added before implementation. Baseline6e01ec/
119dc3 native101/full, two E0502 diagnostics: worker.turn().reserve_call keeps
its original immutable loan across receive_ready and send_broker_notice, both
then required exclusive &mut worker. Raw/result:
 target/guest_control_loan_2026-10-27/baseline-1. No test body ran; this is the
unsupported composition's actual type conflict, not a claimed provider defect.

Decision: move the original controller endpoint from preparation into its worker
owner before launch; duplicate no descriptor or root. Readiness/call/notice
methods now use shared references, atomic attempt flags and immutable OnceLock
data. Source/program/work/time checks remain. Shared stream references issue
actual I/O on the same original socket. cancel_guest and refusals mark control
closed and request shutdown while retaining its descriptor/source/child/root.
Exclusive finish, available only after all original loans end, physically closes
endpoints and waits the original direct child before returning ActiveHostTurn.
Cancellation/metadata supplies no cleanup, usage, outcome or refund proof.

Focused Node command: cargo test -p reasonbraid-node --test worker_delivery
 guest_control_remains_usable_during_original_pending_call_loan --locked.
Actual1a012a/400e28 exit0/full,1test0.22s; exact isolated broker child refuses
missing protected profile. Original pending call loan remains through readiness/
notice refusal and cancel_guest; original scope/binding/deadline/root debit and
empty dispatch facts remain, original child reaped before turn return, no stub
or pending event. This final Node run reported one obsolete private read-helper
reexport warning.12ba8d identifies its now absent consumers; remove only that
private alias before the final affected-stream bank. No source behavior change
or manual repeat of the unchanged Node collection.

Affected stream command: cargo test -p reasonbraid-node --lib guest_broker_
 --locked. Final1d811b/8853a1 exit0/full,3tests0.09s, production library compiles
32.00s without warnings. Raw/results:
 target/guest_control_loan_2026-10-27/final-1 and streams-final-1. Original frame
read/write controls still pass exact bytes/extent/EOF/root cut/backpressure.
New shared-reference reader wakes after shutdown; scoped reader joins, original
FD dev/inode identities remain held. No detached thread, descriptor clone,
provider, VM or actual positive concurrent turn is established by this bank.

First streams1c52ac/177a04 native101/full,2pass/1fail: the reader woke/joined,
then original.peer_addr failed with EINVAL. Diagnostic01d431 pinpoints the failing
post-shutdown address assertion; independent socket-pair diagnostic3ddfcb shows
both fstat identities/socket types still held while original getpeername returns
errno22 and peer returns an anonymous address. Raw diagnostic:
 target/guest_control_loan_2026-10-27/shutdown-diagnostic-1/result.json. Address
association is not descriptor lifetime. Replace that assertion with fstat actual
identity before/after; retain wakeup bound, original sockets and frame checks.
No product cancellation failure or native-platform generality is inferred.
Formattingf1f010/1f4728,2c2a5c/88a769,2c712b/720f6d exit0.

Book/live/task/INDEX/pointer synchronize; README standard commands/product wire/
SDK/schema/macros unchanged. Scoped original-loan/endpoint/data facts promoted
here, no new general lesson. Exact opened-input custody2 and original fresh hold3
follow; producer4, VM/execution4/native4.4 remain. Full concurrency/process-tree/
positive VM qualification is not claimed; full CI/fresh complete API38.3 later.
