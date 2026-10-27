---
answers:
  - Who retains Node broker-call labels after original channel consumption?
  - Does receiving a matched call offer authenticate its body or reserve a hold?
  - Which clock bounds original Node call waiting and partial-frame reads?
---
# Retained original Node broker-call reception

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.4.2.2; REASONBRAID-REPAIR-0853.

Context: cleanfab65032/R0852 retains original launched work time. Original
selected Node worker custody can now retain one first-call receive; terminal
notice3, body/hold3, actual protected producer4, uncertainty5 and VM/execution4
remain separate. Roadmap14/17.4 accounting and recovery bar is unchanged.

Decision: HostGuestWorker.receive_broker_call claims one attempt before any state
check or read. Only original selected broker mode, accepted readiness and retained
child can proceed. Source/program/private environment and original remaining
work/root wall checks surround receiving/parsing. Live inspection does not reuse
the full requested pre-launch duration or renew a lifetime. No caller-selected
FD, scope, sequence, policy or work cut is accepted by this method.

First byte waits under retained work cut; header remainder and bounded1..4096
payload share min(original work cut, first-byte observation+5s). The retained
launch policy parses exact original scope/sequence1 and configured maxima. Valid
GuestCallOffer stays with this original owner; received_broker_call exposes an
immutable data view even after expiry or channel failure. Clone remains data.
No offered work/body/CA opens here, no protected body-origin fact, Node hold,
Dispatch, provider permission, producer cleanup, usage or outcome is established.
Any receive refusal closes the original channel while preserving child/source/
turn custody for finish/drop. Repeated receive is terminal; no retry/slot reset.

Focused cargo test -p reasonbraid-node --lib
 guest_broker_call_frame_keeps_exact_bytes_bounds_and_original_cut --locked,
actual930d9e/b0a892 exit=0/full,1test0.09s, library compiles32.27s/no warnings.
Raw/result: target/guest_broker_receive_2026-10-27/run-1. Actual anonymous socket
pairs check exact payload and following bytes left unread, zero/oversized prefix,
partial prefix/payload with unchanged30ms root cut, EOF and original descriptors
retained on borrowed-helper refusal. No threads, Node child, VM or provider are
started by this bank. It qualifies bounded frame consumption/type integration,
not positive original Node/VM exchange or all five-second timing behavior.
Formatting1b686d/e4574b exit0. Initial atomic patch refused formatted context;
29bae7/08b98a confirmed no code change before corrected application.

Current fixed broker is preparation-only and never emits a call automatically.
Positive original Node/VM call integration stays execution4/native4.4, and actual
body/hold/producer binding is mandatory before spending. No old actual Node
receipt is relabeled as covering this new receive path. Full CI/fresh complete
API38.3 later. Book/live/task/INDEX/pointer sync; README commands/product wire/
SDK/schema/macros stable. No new general lesson; scoped receive/time/data
boundary promoted here.
