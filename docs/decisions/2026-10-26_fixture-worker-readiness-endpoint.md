---
answers:
  - How does the Python fixture worker send the private readiness protocol?
  - Which protected preparation, deadline and descriptor flags are rechecked?
  - What happens to the provider call and resources on readiness failure or EOF?
  - Does the Python readiness endpoint authenticate a Node or grant spending authority?
---
# Fixture worker readiness endpoint

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.1; REASONBRAID-REPAIR-0804.

Clean c4cf8ad6/0bb056 precedes selection. Source296281 recovers the protected
prepared call and caller-owned storage/stdin model. R0803 fixes the Rust
protocol: readiness carries only protocol1/kind ready, original scope/call data
labels and declared request/output/response bounds. Actual origin and authority
must come from the fixed owned launcher and fresh Node boundary, not JSON.

FixtureWorkerControl owns a caller-transferred connected anonymous Unix stream
and retains an exact PreparedFixtureCall. Scope/call data labels are bounded
ASCII identifiers; finite absolute monotonic deadline is positive and <=5s.
The socket is made nonblocking and noninheritable; those actual descriptor flags,
current deadline, unused preparation and its protected inputs/lease cancellation
are rechecked before writes and while waiting. This assumes trusted host code;
socket possession/shape and labels alone do not establish Node/worker origin.

A lock claims one announce attempt before checks/I/O. The bounded four-byte
big-endian length plus <=4096B strict JSON carries only fixed fields and exact
prepared request size/output bound/response extent. No request body, key,
response, command or process dictionary is serialized. Repr is redacted; ordinary
copy/pickle/reinitialization refuses. Selector writes resample one absolute
deadline and check cancellation at most every50ms of backpressure. No child or
provider dispatch API exists in this module.

Failure/expiry/peer EOF or a duplicate announcement closes the control without
retry. Success leaves it available for later fixed protocol work. Closing only
closes the owned endpoint; the original prepared call and resources stay with
the caller. Announcing does not consume that provider invocation or infer a
call/completion/charge/refund. Partial or even fully written readiness remains
untrusted declaration data, never an accounting fact or dispatch grant.

Focused module: python3 -B scripts/project_env.py python3 -B -m unittest discover
-s scripts/tests -p test_harness_worker_control.py. First f54bf2 actual0/full,
6tests/0fail,0.286s. Then current descriptor flag checks and corresponding mutation
controls were added; final5c82de actual0/full,6tests/0fail,0.318s. Actual Unix
pairs verify exact wire/private-field exclusions/no child, one announcement,
wrong preparation/socket/identifiers/deadlines, changed protected inputs,
cancellation/descriptor flags, peer EOF/expiry, nonblocking backpressure deadline,
no retry/copy/reset and unused caller-owned prepared resources. Runtime/engine
qualification is synthetic; no actual Rust/Python process interoperability,
worker spawn, provider, VM, central server/PG or live authority was exercised.

Fixed trusted launcher/runtime/owned-child/actual descriptor inheritance remains
.3.3.2.2.2; actual fresh Node marker/grant/producer coupling.3.3.3, cleanup/terminal
settlement.2.4 and native provenance/central/old-binary3.3.4/full CI38.3 precede
activation. Rust8/Python7/SDK1/server source8/7/journal10/macros and README commands
are unchanged. Book/live/tree/INDEX synchronized; no generic lesson promoted.
