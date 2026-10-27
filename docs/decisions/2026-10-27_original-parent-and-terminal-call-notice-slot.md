---
answers:
  - Which parent reader retains original guest cancellation and call identity?
  - Does taking a non-success notice release inputs or allow automatic retry?
  - How is a cancelled guest notice reader joined before root expiry?
---
# Original parent and terminal call notice slot

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.2.1; REASONBRAID-REPAIR-0849.

Context: clean1dcd7169/R0848 data notices precede original reader ownership.
Parent2 splits before code: original parent/one terminal notice slot1; successful
advance2 depends on actual admitted response/execution4. Composed lifetime3,
explicit Node startup4 and actual body/hold3/producer4/unknown5/native4.4 remain
separate. Roadmap14/17.4 and current qualification unchanged.

Decision: GuestNoticeParent owns one reader thread/slot and original cancellation
Event over a borrowed private anonymous channel and finite root cut<=30s. Channel/
cut/Event properties are readonly; noncopy/nonpickle/nonreinit. Starts unarmed,
matching existing preparation EOF/expiry/unexpected-input cancellation. Current
protocol2 worker uses this class but never arms or executes a call automatically;
fixture/v1 ParentWatch unchanged. Original input cleanup precedes reader join and
caller-owned channel closure.

arm_notice requires an exact GuestBrokerCall before publication, original Event/
channel/root cut/first sequence1 and no previous/terminal slot. Source work check
is outside reader state lock. Sole reader accepts one1..4096 payload under original
root time and a contained5s cut from first incoming bytes. Exact notice parser/
original labels only; accepted non-success cancels work and may be taken once
by that original Call identity. No resource/hold/cleanup/Node facts from data,
no auto-retry/reset or successful advance. Malformed/foreign/input/state/EOF/
expiry cancels. No descriptor reconstruction, new clock, grant, VM or provider.

Focused python3 -B -m unittest discover -s scripts/tests -p
 test_harness_guest_notice_parent.py final357239 exit=0/full,7tests2.966s.
Raw/result target/guest_notice_parent_2026-10-27/final-1. Actual original socket
pairs/FIFO/private body/CA/guest inputs with synthetic runtime/artifact pins and
joined reader threads cover both non-success notices, original identity/one take,
FD/input retention, unarmed/late/duplicate/wrong sequence, hostile/foreign notice,
partial EOF/extent, original root expiry and no lifetime renewal.

Initial704432 exit=0/full,6tests4.673s. Added terminal invalid-arm control
ce28bb exit1/full,6pass/1fail4.191s: cancel flag set but read loop watched only
_stop, so the original reader remained alive until root expiry. Fix adds original
cancel condition to loop. Same seven-test final control now passes prompt join;
all failed/successful runs consume their threads. No timeout widening or test
suppression. This is a corrected authoring gap in the new feature, not claimed
as existing VM/Node behavior or performance improvement.

No actual VM/provider/Node/issuer/process-tree/native/full-bank qualification.
Normal SCRIPT-CONTROLS now retains first failure and covers changed worker.
Book/live/task/INDEX/pointer sync; README commands/public wire/SDK/schema/macros
stable. Success advance stays dependent on4; next composed non-success lifetime3
can proceed without that success path. Native4.4/full CI/fresh API38.3 later.
No general lesson; original Event/slot/terminal boundary promoted here.

Final pagesc25977/book0e0285/historical API cacheeb8bbf/diffcfa906 exit=0.
No fresh API/full CI or source changes after final focused parent controls.
