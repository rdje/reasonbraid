---
answers:
  - How does the original guest request reader retain its FIFO and lifetime?
  - What happens to a partial guest request when its channel or session closes?
  - Does FIFO request data or a frame count authorize provider spending?
---
# Original guest FIFO reader ownership

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.2.2; REASONBRAID-REPAIR-0838.
Context: cleand98ea901/R0837 hooks84dfe0/post30847f before activation86cc43.
Own published diagnostic b55fc9 establishes host read inference.out/write
inference.in. Original framing882f3e and session/images cleanup d01b04/8a4118,
roadmap11/17.4/book reviewed before code; no submodule internals inspected.

Decision: original GuestSession.prepare_inference_channel(max_request_bytes)
claims one exact session channel before execution under its original state RLock.
GuestInferenceChannel owns a CLOEXEC/nonblocking duplicate of original read FIFO,
keeps exact original profile/work/deadline/cancel association and named/live input
checks, and accepts no caller-selected descriptor or clock. Finite exact integer
buffer bound1..store.MAX_BYTES, no new spending allowance. Canonical read_frame
parses RBINF1 under inherited absolute cut/cancellation, no policy/parser fork.
Successive reads serialize, same-thread nested reads refuse, malformed/partial/
expiry/cancel/source failure poisons and closes without resynchronization. Frame
bytes/counts are untrusted data, never provider calls/usage, guest-origin proof,
Node permission, execution grant, task result or refund authority.

Close first cancels then waits for its read I/O scope. Same-reader close defers
physical FD close until unwinding; ambiguous close stores failure and never
retries a possibly reused number. No thread is spawned: trusted caller owns and
joins broker threads. Original state lock coordinates channel factory, initial
execution claim and closed flag; source metadata checks retain that lock before
touching session descriptors. Mark session closed before the existing exception-
aware stack, then close reader afterward. A new callback above Images could mask
original pending VM cleanup; none is registered. Original pending child cleanup
therefore keeps source/work/FIFO/image scopes held before outer close, and close
returns after reader I/O is relinquished. Profile/initial/post-run/live predicates
and default broker parser remain unchanged. Host Python remains trusted.

Verification: python3 -B -m unittest discover -s scripts/tests -p
test_harness_guest_channel.py, final656bd8 exit=0/full, eight tests0.407s.
Raw/result target/guest_fifo_owner_2026-10-26/final-1. Initial seven pass ee68ee;
added recursive cancel-callback control actual28e84c exit1, seven pass/one failure
frames2vs0 proves nested RLock read consumed extra frames/overwrote active reader.
Explicit prior active-reader refusal fixes it before commit. Original baseline
and run-1 retained, no prior committed behavior or Node/provider affected.

Actual small protected files/FIFOs/caller threads cover serial frames/one factory,
private duplicate flags/no-copy/reinit, malformed/oversize poisoning, actual
partial bytes plus controlled deadline, channel/session close cancellation/FD
release, named FIFO replacement without deletion, same-reader close deferral,
original concurrent execution claim/live mutable input inspection and injected
original pending child cleanup with input/channel FDs held. Every caller thread
joined; injected VM producer/reaper and synthetic runtime pins, no actual VM or
provider/Node transport/grant/usage/full CI qualification. Normal affected Python
SCRIPT-CONTROLS applies; existing broker framing unchanged.

Consequences: scoped request-channel foundation completes, actual original Node
per-call maxima/hold/grant/producer/completion/unknown3 and guest execution/reply/
outer join4 remain pending, native4.4 required before live/default selection.
Book/live/task/INDEX/pointer aligned; no normal README command/public wire/
schema/SDK/macro qualification change. No general lesson promoted.

Final pagesf58c06/book3c9d45/cached API36d5c4/diff4bbddf exit=0; historical
API cache only, fresh reference/full bank later. Source unchanged after final
focused check; generated pages staged with source before next clean selection.

Commit integration: first hookf78d0b exit1 requires normal ledger runway.
Current leaf owns public lossless changelog89 rotation322410 exit=0 (7 retired/
100 kept,86760B/head9240B >=8390 target) and live47 rotationfe3297 exit=0
(12 retired/52 kept,45918B/head9082B >=8360 target). Permanent status snapshot/
Git retrieval preserved; no threshold/source/test changes or runtime repetition.
