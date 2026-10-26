---
answers:
  - How does original protocol2 guest broker preparation announce readiness?
  - Does frame waiting renew the broker preparation lifetime?
  - Which parent reader remains alive through protected broker input cleanup?
---
# Original broker readiness and parent cancellation

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.1; REASONBRAID-REPAIR-0844.

Context: df8e3d8d/R0843 protected input custody closes from clean Git. Lifecycle3
splits before code: preparation-only readiness/parent cancellation1, original
staged-call preparation/publication2, serial parent/reply exchange3. Explicit
Node startup4, original body/hold3/producer4/unknown5 and guest execution/reply4/
native4.4 remain pending. Current roadmap14/17.4 and adapter contracts preserved.

Decision: harness_guest_broker_worker is an internal library, not a new CLI.
read_offer borrows exact anonymous connected Unix channel under original finite
cut0..5s, reads4-byte prefix+1..4096 payload and strictly parses protocol2. Return
payload/labels authenticate no origin. run_preparation owns the channel through
finally, starts its configured lifetime before first read and passes the original
cut/cancellation to GuestBrokerInputs. Source/work checks bracket bounded private
protocol2 guest_broker_ready/scope send under the original readiness cut.

The existing ParentWatch is the sole later reader and stays unarmed. EOF,
expiry or any further input cancels; no execution/provider grant is accepted.
Watcher remains alive while original Session/provider/CA/reader scopes close,
then joins and channel closes. No VM, provider, staged call, Node fact, outcome,
usage, refund or retry is inferred. Current protocol1 worker/CLI is unchanged;
explicit original Node launch/receive and actual native qualification remain
separate owners. No module-selection/default route is added.

Focused python3 -B -m unittest discover -s scripts/tests -p
 test_harness_guest_broker_worker.py actualfa7d71 exit=0/full,5tests1.153s.
Raw/result target/guest_broker_readiness_2026-10-26/run-1. Actual sockets,
protected small profile/CA/guest/FIFO inputs, synthetic artifact/runtime pins
and real joined caller/ParentWatch threads cover exact readiness then EOF/extra
input, original deadline, cooperative blocked-input parent loss, malformed/
partial/oversized before preparation, and controlled original pre-read clock
expiry before watcher/input creation. Session.execute never called; all captured
input FDs/channel close and watcher/caller threads consumed. No actual runtime
query/VM/provider/Node/TLS/central/process-tree/native or broad-bank claim.

Book/live/task/INDEX/pointer sync; SDK/public wire/schema/macros/README commands
stable. Native4.4/full CI/fresh API38.3 later. No general lesson; scoped lifetime/
readiness/cleanup fact promoted here.

Final pagesf034fa/bookda417a/historical API cache8829e1/diff0c642a exit=0.
No fresh API/full bank or source changes after focused readiness controls.
