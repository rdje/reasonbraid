---
answers:
  - When does an original guest call exchange publish its opened source handles?
  - Does a source terminal notice close the original call or outer broker inputs?
  - What happens if source binding fails before an exchange owner returns?
---
# Original exchange source publication

Amendment: `docs/decisions/2026-10-27_local-broker-copies-and-source-owned-leases.md`
distinguishes broker-local copies from actual transferred source leases. Local
I/O/VM cleanup gates local close; actual source cleanup and Node loans retain
their own original owners. No notice/EOF becomes a cleanup capability.

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.5; REASONBRAID-REPAIR-0870.
Parent65ee20b7/R0869 implements fixed source launch. This completes the producer
library children1..5; actual broker VM execution/reply/native qualification stays
later. The fixed broker remains preparation-only; no default execution opt-in.

GuestCallExchange(inputs,parent,source_bridge=original_bridge) creates the exact
GuestBrokerCall and GuestInputSender before returning the complete owner. The
bridge is borrowed, accepts no callback/command/FD-number selector, and is checked
against original parent control by the existing Sender. Shape is no Node-creator
proof: actual fixed startup must supply its original Node-created bridge.
Optional omission retains the existing metadata/notice-only path.

run() arms original parent, publishes original metadata, publishes that exact
Call's source capsule, then waits/takes its terminal notice. One original export
and original root-contained send cut remain Sender-owned. Original Call/Inputs/
Event/Parent/root cut stay retained; no duplicate call, new spending allowance,
producer callback or inferred peer receipt/cleanup is introduced. A terminal
notice racing a final metadata/source guard is still returned once, with the
original publication error retained. Terminal notice shuts down the source
bridge to wake an unstarted receiver; physical close stays with its caller.
Other errors stop that bridge, cancel parent and close original control while
preserving all stop errors and original Call/Inputs. Actual producer/VM cleanup
remains caller-owned, before explicit local close and outer input cleanup.

Constructor failure after local staging closes the unpublished local Call;
outer Inputs/Parent/physical bridge remain borrowed. No producer could start
through this route before metadata publication. That consumed FIFO frame does
not become retryable. Explicit close shuts down sender then drains Call-local
cleanup even if one fails; one error is preserved, multiple original errors are
grouped. No automatic context cleanup closes actual input scopes prematurely.

Focused command through project_env: python3 -B -m unittest discover -s
 scripts/tests -p test_harness_guest_exchange.py. First7b6950/0b75cb exit=1/full:
10tests2.048s, one control setup error. Closing source peer before constructor
reached Darwin getpeername EINVAL during binding instead of intended publication
loss. Retain native trace; move peer close after successful binding, production
contract unchanged. Corrected38a2f5/84fbcb exit=0/full:10tests2.129s. Raw/native
results target/source_fixture_2026-10-27/exchange-source-1 and exchange-source-2.
No broad manual/unchanged suite or diagnostic rerun without changed input.

New controls use actual original FIFO/Call/file/socket owners. Three actual
isolated receiver probes adopt before threads, verify all eight actual kernel
identities/noninheritability and close received leases before terminal notice.
Probe children are reaped; all helper/parent threads joined. Both terminal
Refused/Unknown, post-export guard race, post-bind bridge loss, constructor alias
refusal/local source closure and grouped cleanup errors preserve outer inputs.
Existing five metadata/notice controls remain in the same selected bank. Runtime
qualification inside guest fixtures is simulated; probes are no fixed Node source
producer/provider/VM or actual admission/Dispatch/usage qualification. They read
no provider key and execute no provider. Actual positive call/native/fault remains
4.4; original uncertainty3.5, execution/reply4.3.4.4, full CI/fresh API38.3 and
remote38.4 retain owners.

Scoped publication/lifetime/cleanup contract promoted, no general lesson.
Canonical+INDEX/book/core live/task/pointer sync. Product wire/SDK/schema/macros
and README objectives/layout/standard commands remain unchanged.
