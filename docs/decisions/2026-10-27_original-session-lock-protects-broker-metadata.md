---
answers:
  - Which lock protects guest input descriptors during broker metadata inspection?
  - Can the outer broker lock prevent an independent GuestSession close?
  - Why are broker and session locks acquired separately during metadata checks?
---
# Original session lock protects broker metadata

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.2.1; REASONBRAID-REPAIR-0845.

Context: clean0ea98953/R0844 closes readiness before staged-call work. Inspection
of the planned caller concurrency revealed a possible gap: GuestBrokerInputs
held its own lock during guest metadata checking, whereas Session execution can
close independently using its own state lock. Own P1 before staging; reproduce
with actual source/FIFO/image FDs and gated threads before changing production.

Root cause measured: baseline848a2f exit1/full,1test/0.034s, retained=[False]
instead of[True]. A controlled pause occurs in original runtime profile checking
after Session's open-state admission. A separate thread closes that exact guest;
its original source/work/FIFO/image descriptors are gone before metadata resumes.
The outer broker lock does not serialize independent Session.close. Source was
unchanged for this corrected baseline. Firsta6a8fc exit1 was a test-setup mistake:
QualifiedProfile has no fd field. Capture its actual small.dat asset FD instead;
that result is not evidence of the production defect. Both raw attempts retained
under target/guest_broker_lifetime_2026-10-27/baseline-1 and baseline-2.

Fix: inspect provider/CA under original broker lock, release it, inspect original
guest metadata while holding the guest's own state lock, then recheck outer
closed state under broker lock. No nested broker/session acquisition: a caller
cancellation callback can reenter broker closure. Session close cannot claim or
release its inputs during protected inspection. These checks are point-in-time
metadata, never an execution lease or new admission/spending authority.

Focused python3 -B -m unittest discover -s scripts/tests -p
 test_harness_guest_broker_lifetime.py actual71afe9 exit=0/full,1test0.033s.
Raw/result target/guest_broker_lifetime_2026-10-27/final-1. Same actual protected
small files/FIFOs, synthetic runtime/artifact pins and gated real caller threads
now keep all original FDs held through inspection, finish metadata successfully,
then close/release everything and join both threads. The unchanged control was
seen RED before this source fix. No actual VM/provider/Node/native/full-bank
qualification; existing original framing, producer, deadline/cancel and pending
cleanup remain unchanged. Normal SCRIPT-CONTROLS covers affected modules.

Ancillary DBIQNP capture without pivot: director asks again about semantic
introspection/API/MCP. The existing SIGNOFF-REPAIR.6.4 proposal is reaffirmed,
not activated or implemented. Existing proposal and MCP book now distinguish
candidate typed read-only fact/operation/authority/decision/dependency queries
from shipped tools; source/version/unknown/hypothesis boundaries and separately
authorized repair retained. Official MCP2025-11-25 tools structured-result/schema
support rechecked at https://modelcontextprotocol.io/specification/2025-11-25/server/tools.
Original broker work continues; no accepted scope or transport-profile change.

Book/live/task/INDEX/pointer sync; public wire/SDK/schema/macros/README commands
stable. Native4.4/full CI/fresh API38.3 retain later gates. General lifetime lesson
promoted here: an outer sibling owner's lock does not retain an independently
closing resource; use that resource's original state guard and avoid lock cycles.

Final pages3c5369/bookae47a4/historical API cachefccc41/difff1bd21 exit=0.
No fresh API/full bank or source changes after final focused control.
