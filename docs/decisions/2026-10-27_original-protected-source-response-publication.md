---
answers:
  - How does the fixed source producer return original admitted response bytes?
  - Does a response send failure discard the original Node completion cause?
  - Why must a half-closed Darwin bridge be stopped one direction at a time?
  - Can copied response bytes or a reused descriptor construct an original response owner?
---
# Original protected source response publication

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.2; REASONBRAID-REPAIR-0881.
Current scope: the fixed Node route subsequently uses the original dedicated
reply pipe and exact Call/FIFO receipt path, qualified by R0939. R0989 reconciles
response/VM integration against those original owners and later serial proof.
The socket-publisher/next-receiver statements below record R0881's landing
stage. The unselected library socket candidate does not qualify an active raw
broker reply reader; broader/full/operator gates remain separate.

Parent3ea279a2. This wires actual fixed source publication, not the broker
receipt/guest inference writer or VM coordinator. Fixed broker remains preparation
only. Actual positive Node/provider/VM/native qualification remains4.4.

The original GuestInputReceiver captures its actual bridge fstat identity before
adoption. prepare_response(session,result) claims once before checks and accepts
only the exact original response-capable received capsule bound to an actual
live FixtureWorkerSession, original Event, consumed actual PreparedFixtureCall
and CompletedResponse associated with that exact ValidatedRequest. Session.check
rechecks the full original protected input/capsule association. Exact admitted
immutable body comes from response_body_for, no caller raw body, replacement FD,
command or reconstructed response dictionary. Identity/live inputs are checked
again before returning the complete response owner. Failure stops original
bridge conservatively; the claim never resets.

GuestSourceResponse has no public constructor, copy, serialization or subclass.
The factory retains only its original receiver, original Event/absolute session
cut, bounded immutable frame and local once/stop state, no Session/key lease or
stream owner. This is a trusted-host association, not a sandbox against hostile
Python in the same process. Its receiver association originated before any
thread/runtime query and remains the actual received capsule, never copied data.
The caller retains actual lifecycle authority; send alone proves no cleanup.

The fixed source entrypoint now explicitly uses receive_for_response before
watchers, then passes that exact receiver into the existing protected producer
loop. The loop rejects an unbound/foreign receiver before preparation. After
actual dispatch and completion admission it prepares the response while Session
and capsule are live. Only after Session and capsule cleanup does it call the
no-argument response.send. Original parent watching stays alive through cleanup
and both response/completion publications. Legacy fixture path passes no source
receiver and keeps its existing count-only behavior.

Wire: a four-byte metadata length (1..4096), strict protocol2 object with exactly
kind=guest_source_response, original scope_id/sequence and response_bytes, then
that many original admitted SSE bytes (1..MAX_RESPONSE_BYTES), then write EOF.
The object contains no usage, key, command, new deadline or outer outcome. This
is private response data; actual fixed creator/channel/Call receipt must bind it
later, not shape or matching labels alone. Next leaf owns that exact receiver.

Send claims before I/O, verifies original bridge identity/noninheritability/
nonblocking state and original Event/time throughout, with a five-second send
cut contained by original session time. EOF and full-send state are diagnostics,
not peer receipt, usage, provider permission or a completed goal. Partial/error/
canceled send cannot retry. Stopping never physically closes the borrowed socket
or shuts down an unrelated socket substituted at a reused descriptor.

If response send fails, the loop still attempts original sanitized Node completion
on the separate control channel. One original cause returns unchanged; two
publication failures keep both original objects in order in an exception group.
No response text is added to the Node count frame. Preparation/cleanup failure
still refuses before publication; no success or accounting is inferred from it.

First publisher bank d1c840/cdf234 exit=1/full:6tests18.612s with8 EOF timeouts.
Native diagnostic ba3fd0 exit=0 establishes Darwin SHUT_RD→SHUT_RDWR gives
ENOTCONN57 and leaves the peer unreadable; SHUT_RD→SHUT_WR succeeds and peer
reads EOF, actual fstat identity unchanged. Raw/native stop-diagnostic-1. Fix:
receiver stop attempts write and read shutdown separately, drains interruptions
from both, and preserves single/multiple original causes. Fixed-source finally
uses the same stop after adoption. This repairs the new half-close lifecycle
without weakening raw-rights custody/drain from R0859. Current task owns/resolves
the observed defect; no platform-independent behavior is guessed.

Focused commands through project_env, python3 -B -m unittest discover -s
scripts/tests -p PATTERN -v (full native logs under
 target/guest_response_2026-10-27/):
- test_harness_guest_source_response.py,db1960/31efe5 exit=0:6tests2.667s,
  publisher-2. Actual source/key/socket custody with simulated runtimes/engine;
  exact post-cleanup bytes/metadata/EOF, original factory identity, no key/Session
  retained, once/cancel/expiry/partial-error and descriptor-reuse safety pass.
- test_harness_guest_input_capsule.py,db1960/31efe5 exit=0:8tests0.127s,
  adoption-stop-1. Both modes, actual8rights, all32 refusal subcases, final stop
  interruption/error drains, before-thread/signal/close-reuse guards pass.
- test_harness_source_fixture_worker.py first source-worker-1 exit=1:
  8tests2.274s,1error/1failure from new mock callback lacking method binding,
  original TypeError retained. Corrected autospec only, no production rerun
  change. Affected source-worker-2,666fbe/130c06 exit=0:8tests2.344s. Exact
  response after Session/capsule cleanup and before separate Node counts; response
  failure still publishes counts, double failure preserves both objects. Six
  actual isolated CLI startup/refusal children reaped; issuer/runtime/engine
  evidence in library success controls simulated, actual local synthetic key.
No actual positive Node grant/provider/VM/process-tree qualification follows.
The first publisher failure and diagnostic are retained; unchanged passed banks
were not manually rerun after the test-only autospec correction.

Original publisher, platform stop and error-custody facts promoted here; no extra
general policy. Canonical+INDEX/book/core live docs/tree/frontier/index/pointer
synchronized. README objective/layout/commands and public product wire/SDK/schema/
macros unchanged. Next exact broker receipt then exchange/inference/VM join;
native4.4 P1 clock/profile gates remain before affected probes/opt-in. Full
CI/fresh API38.3 and remote38.4 stay later.
