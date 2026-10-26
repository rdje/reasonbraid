---
answers:
  - How does an original broker FIFO request become held provider call input?
  - Which parent cancellation Event and canonical caps bind staged call preparation?
  - Does a staged broker call prove original Node producer or spending authority?
---
# Original guest broker call input custody

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.2.2; REASONBRAID-REPAIR-0846.

Context: clean9a186d90/R0845 protects Session metadata FD lifetime before this
owned call slice. Publicly documented original reader/staging/provider/CA/typed
request contracts reviewed. Private publication3, serial replies3, explicit Node
startup4 and body/hold3/producer4/unknown5/execution4/native4.4 remain pending.
Current roadmap14/17.4 gates preserved; current v1 and v2 readiness accept no VM
grant. No new default route or driver selection follows from this library.

Decision: GuestBrokerCall takes exact GuestBrokerInputs and positive i64-range
sequence data. It requires an exact bound threading.Event.is_set callback whose
self is the exact original Event; retain that Event, not a copied flag/new clock.
Existing arbitrary callable preparation remains valid for inputs but cannot
stage calls. Read only original reader outside broker lock. Validate canonical
schema/operator model and host canonical request bytes/output cap before fresh
call work; existing GuestRequestInput owns canonical body under original profile,
cut and Event. Write exclusive private certificate.pem from original held CA and
hold it with existing HeldBytes. Original broker/session/source and work guards
bracket preparation and offer encoding. No raw endpoint/model/key/work selector.

Local provider/CA/staging uses broker lock without Session check; Session metadata
checks occur outside it through R0845. Metadata/owned-close use call state guard.
Caller retains parent through later producer completion/cleanup. Close releases
only call body/work/copied-CA descriptors, never closes parent or deletes files.
Owner is readonly/noncopy/nonpickle/nonreinit/nonextended/private repr. No child,
key/public query, provider transport, channel send, serial/once consumption,
Node hold/marker/usage/outcome/refund/retry authority is created. Offer scope comes
from original input labels, sequence remains data. The actual Node producer must
still bind its opened body/CA to the original call at its later protected boundary;
matching extents or copied hash labels alone do not prove that association.

Focused python3 -B -m unittest discover -s scripts/tests -p
 test_harness_guest_broker_call.py actual84425f exit=0/full,5tests0.620s.
Raw/result target/guest_broker_call_2026-10-27/run-1. Actual original FIFO frames,
protected small files/profiles, missing key+open spy and inherited no-process
guard with synthetic runtime/artifact pins cover exact canonical body/CA copy/
offer hash/extent/output/scope, original parent Event/cut, owned close leaving
parent usable, noncopy/immutable repr, invalid callback/sequence before read,
canonical bytes/output/schema refusal before attempt, same-byte CA name
replacement preserved and original cancellation during CA copy draining owned
FDs before return. No actual VM/provider/Node/TLS/native/full-bank qualification.
Normal SCRIPT-CONTROLS retains affected-module checks; no source changes after
this focused pass. Native4.4/full CI/fresh API38.3 later.

Book/live/task/INDEX/pointer sync; public wire/SDK/schema/macros/README commands
stable. No general lesson; scoped association/ownership decision promoted here.

Final pages264772/bookce007c/historical API cache469005/diff5fb0df exit=0.
No fresh API/full bank or source changes after focused call-input controls.
