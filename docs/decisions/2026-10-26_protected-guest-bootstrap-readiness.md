---
answers:
  - What does the fixed guest bootstrap do before execution is wired?
  - Does guest readiness accept an execution grant or reset worker lifetime?
  - How does parent loss close original guest preparation resources?
---
# Protected guest bootstrap readiness

Owner: PEER-COLLAB.4.3.2.2.2.4.3.3.2; REASONBRAID-REPAIR-0832.
Context: clean0069a21e/R0831 hooks7ca6ea/post80a373 before activation57a705.
Original ParentWatch/sourcef530f1 and session/small-resource helpersd01b04,
roadmap11/17.4/book reviewed before code. Parser/source/Node preparation exist.

Decision: run_preparation owns one channel and original protected GuestSession
through readiness and cleanup. One private worker lifetime begins before prepare
frame reading, includes that wait and preparation, and is not reset after parsing.
This is the worker's own cut, not standalone proof of original Node admission;
Node clock and fresh launch/spending gates remain separate. Original session
receives exact parsed profile/artifact inputs, deadline and original watcher
cancellation callback. Fixed guest_ready/protocol1/original scope label only is
length-framed under the original readiness cut (at most5s from entry), with
original session/time/cancel checks around bounded writes. No receipt, usage,
outer result, grant or authority is inferred from readiness data.

The shared ParentWatch stays unarmed for this preparation-only phase: any
following input cancels, including grant-like bytes. Parent EOF/deadline cancels
original preparation, also during cooperative profile/asset work. Session context
closes original protected resources before watcher join and channel close. Every
failure/interrupt path retains that ordering; no VM/broker/provider method is
called here. Isolated/no-site/ignore-environment/no-bytecode/argument-free main
uses stdin anonymous socket and only the fixed derived source directory; coarse
CLI status describes preparation lifecycle, never task completion/refund/usage.
Entrypoint metadata guard remains explicitly not import-graph authentication.

Verification: python3 -B -m unittest discover -s scripts/tests -p
test_harness_guest_bootstrap.py, actual23b2e4 exit=0/full, six tests1.374s.
Raw/result target/guest_bootstrap_readiness_2026-10-26/run-1. Actual small
protected profile/images/FIFOs with synthetic pins/qualifier/runtime, real
anonymous channels and threads cover readiness then EOF/extra input, original
FD/runtime close, deadline, blocked construction cancellation/join, invalid offer
no session, and controlled frame-clock nonrenewal. Two actual Python CLI refusal
children consumed. No query/VM/provider or actual positive Node guest-process
qualification. Existing strict parser implementation unchanged; original f1fe7e
six controls carry, normal SCRIPT-CONTROLS runs affected modules. Shared session/
watcher implementations unchanged. No broad bank, fresh Rustdoc or full CI.

Consequences: actual original Node fixed-process custody3.3 follows; guest
execution and per-call broker grants/host observations/accounting remain separate
pending work, actual native qualification4.4 still required before live/default
selection. Book/live/task/INDEX/pointer aligned; no normal README command/wire/
SDK/schema/macro qualification change. No general lesson promoted.

Final pages7d51c3/booke35b90/cached API9ad074 exit=0 sequentially. Earlier
book stage pointers now name implemented source/preparation/readiness below;
actual Node process/broker/native limits remain. No source changes after focused
check; no fresh Rustdoc or full bank.
