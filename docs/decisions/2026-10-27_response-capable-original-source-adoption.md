---
answers:
  - How can original input adoption retain a bridge for a later protected response?
  - Does response-capable source adoption change the fixed producer CLI?
  - Are descriptors drained if the final response half-shutdown fails?
---
# Response-capable original source adoption

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.1; REASONBRAID-REPAIR-0880.
Parent796ff3b2/R0879 retains exact admitted completed response bytes. Source
reply is split before code into response-capable adoption, original publisher,
exact Call receipt, then retained exchange/race composition. No default VM route.

GuestInputReceiver.receive() keeps its existing one-frame behavior and shuts
down both directions after successful adoption. The fixed producer CLI still
calls it. The new explicit receive_for_response() shares the very same receive
attempt, startup-before-threads guard, original bounded cut, signal masking,
rights harvest/noninheritability, role/identity/source validation and failure
cleanup. It accepts no new channel, deadline or caller-supplied capsule.

Only after complete source validation does explicit success shut down SHUT_RD,
retain the exact actual capsule in the receiver's private _response_capsule,
and return it. The original borrowed write direction remains available for the
later original response publisher. This creates no response bytes, sender,
provider permission, Node creator proof, usage or outer result. No new receiver
can be reconstructed from labels. Both methods consume the same once flag;
calling either again refuses without reset or replacing original capsule custody.
The caller still explicitly closes the capsule and physically owns the bridge.

Keep raw rights ownership until all final bridge work and return complete, as
required by the R0859 interrupted-final-shutdown repair. An interrupted or failed
read-half shutdown is failed adoption: clear any retained capsule association,
remove raw descriptors from any partial capsule, drain every actual received
right and attempt the existing full shutdown. One original error propagates;
cleanup errors retain their original objects in the existing exception group.
No ambiguous descriptor close is retried. Legacy full-shutdown semantics stay
unchanged, including its existing OSError handling.

Focused command through project_env: python3 -B -m unittest discover -s
scripts/tests -p test_harness_guest_input_capsule.py -v,8fa427 exit=0/full:
8tests0.158s. Raw/native: target/guest_response_2026-10-27/adoption-1. Two new
controls plus six existing native source controls pass on Darwin. All sixteen
existing malformed/rights refusal cases now run in both modes (32 subcases).
Actual eight rights match original source objects and are made noninheritable;
explicit success retains exact capsule and can send controlled test bytes back
while its read direction is closed. Repeated mixed-method calls refuse. Capsule
cleanup drains adopted rights, original files and borrowed endpoint stay held.
Injected KeyboardInterrupt in either mode and OSError in the explicit half-close
preserve the exact original error, fully drain eight rights and clear response
association. Existing expiry, signal-mask/classifier, reused-close/error-drain
and before-threads guards still pass. No key/runtime/provider/Node/VM run.
These test bytes are transport controls, not admitted provider response delivery.

Scoped source adoption contract promoted; no general lesson. Original publisher/
protected response and exact broker receipt remain next, fixed CLI unchanged.
Canonical+INDEX/book/core live docs/tree/frontier/index/pointer synchronized.
README objective/layout/commands, public product wire/SDK/schema/macros unchanged.
Native4.4 P1 clock/profile gates remain before affected probes/trusted opt-in.
Full CI/fresh API38.3 and remote38.4 stay later.
