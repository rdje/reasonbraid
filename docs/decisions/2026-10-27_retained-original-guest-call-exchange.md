---
answers:
  - Who retains original guest call resources when publication or notice waiting fails?
  - How does the original exchange handle a notice racing the final send guard?
---
# Retained original guest call exchange

Amendment: `docs/decisions/2026-10-27_local-broker-copies-and-source-owned-leases.md`
narrows the later-close precondition for broker-local descriptor copies only.
Actual source-owned leases and original Node/process loans remain through their
actual cleanup; local close releases none of them and deletes no staged files.

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.3.1; REASONBRAID-REPAIR-0850.

Context: clean7ce81394/R0849 owns the parent and one terminal notice slot.
The caller needs a complete original Call owner before any publication, so an
exchange error cannot erase its source custody. Roadmap14/17.4 and the protected
provider/VM qualification limits remain unchanged.

Decision: GuestCallExchange requires exact original GuestBrokerInputs and
GuestNoticeParent before consuming the FIFO. The original cancellation callback
must be that parent's Event.is_set, with the same channel object/root cut and an
unarmed active parent. It stages one original Call before returning its owner;
construction publishes nothing. The owner is readonly/noncopy/nonpickle/nonreinit
and has no context manager that could release inputs on exchange failure.

run claims one attempt before arming or sending, then uses the original parent
and call under the unchanged root cut. It takes one exact refused/unknown notice.
If publication's final source guard sees cancellation after the original parent
has accepted a matching notice, run returns that buffered notice while retaining
the original publication error as diagnostic data. Any other error is retained,
cancels original work and closes the borrowed control channel. No error or notice
closes the Call or parent inputs. Explicit close releases only Call-local FDs;
the caller must keep parent inputs through actual producer cleanup, then join the
original reader before channel closure. This library owns no producer or Node
allowance and provides no cleanup, unused/known/unknown usage or settlement fact.

Focused command: python3 -B -m unittest discover -s scripts/tests -p
 test_harness_guest_exchange.py. Actual native result0, five tests0.991s,
receipt elapsed1.185s. Raw/result: target/guest_exchange_2026-10-27/run-1.
Actual anonymous sockets/FIFOs/private small files plus joined synthetic-peer
threads cover both notices, original live descriptors after notice/error,
readonly/noncopy/one attempt, peer loss after published metadata, same-byte copied
CA replacement before publication, foreign parent refusal before FIFO consumption
and deterministic post-send notice/cancellation ordering. All helpers joined.

No actual Node/provider/VM/native/process-tree or full-bank qualification.
Current protocol2 preparation never starts this exchange automatically. Successful
response/serial advance stays dependent on original admitted response/execution4;
explicit Node startup is the next independently actionable prerequisite.
Book/live/task/index/pointer synchronize; README commands/public wire/SDK/schema/
macros unchanged. Scoped lifecycle fact promoted here; no new general lesson.
Full CI/fresh complete API remains the later38.3 batch.
