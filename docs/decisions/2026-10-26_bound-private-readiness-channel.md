---
answers:
  - How does a pending Node host call retain custody while creating a private control channel?
  - What is the bounded readiness frame and how are wrong, partial or stale frames handled?
  - Does readiness authenticate a worker or permit provider dispatch?
  - How does endpoint transfer interact with close-on-exec, EOF and conservative holds?
---
# Bound private readiness channel

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.1; REASONBRAID-REPAIR-0803.

After clean R0802/7286ca, source1315d3/1650d0/d54299 recovers pending call
custody, six finite limits, original Node/root and roadmap14/17.4. Channel work
is split into bounded transport first and trusted worker launch/origin second;
no serialized declaration alone establishes trust or spend permission.

On Unix PendingHostCall::prepare_control consumes original pending custody into
HostCallControl and its own anonymous UnixStream pair. No arbitrary imported
controller, clone/serde constructor, filesystem socket, listener, process or new
dependency is added. Pair creation failure returns original pending ownership
in HostControlCreateError. The worker OwnedFd transfers once; both endpoints
start close-on-exec. A future fixed launcher must explicitly pass that original
endpoint, own its child and keep the endpoint away from guest/provider children.
Transfer alone does not launch or authenticate that worker.

One blocking receive_ready accepts a four-byte big-endian length and1..4096B
strict JSON. Required fields are protocol1, kind ready, original scope_id/call_id,
positive request_bytes/output_tokens/response_bytes within corresponding original
hold caps. Serde rejects unknown/duplicate fields and wrong types/kinds. Declarations
are data, not measured usage, actual protected request/credential evidence,
worker provenance or a grant. Calls/input tokens/time retain their existing
journal limits; this frame cannot infer tokenization from request byte size.

An absolute Instant deadline must be positive and at most5s away. Each read
resamples remaining time; partial reads/interrupts cannot renew the deadline.
Async callers must use a blocking task. EOF, malformed/oversize/partial data,
wrong binding/version/caps, deadline failure and repeated receive close/poison
the controller without transport retry. Drop closes owned descriptors. No
Dispatch/fact/event/root debit/refund is written, even on valid readiness.
Transferred endpoint/child custody remains the future launcher's responsibility.

First selected check53cdea actual101/full: two test compile errors, rustix
fcntl exports incorrectly imported from fs and HostCallHold compared without
PartialEq. Public local dependency exports51c348 establish rustix::io; use
original id/scope/maxima comparisons without changing public hold semantics.
Both corrections affect only the test; original failed run is retained.
Second check9785b9 actual101/full: selected runtime reaches peer-close assertion,
then macOS rejects setting a new receive timeout after the peer closes (EINVAL).
Independent public Python socketpair/setsockopt probe5c9a01 reproduces errno22
and immediate EOF read. Configure the test peer timeout before closure instead;
production already treats every timeout/read error as closed/poisoned refusal.
This is a test portability fix, no change to the producer or channel contract.
Final4082a4 actual0/full: cargo test -p reasonbraid-node --test worker_delivery
bound_host_control --locked;1pass/0fail/13filtered,31.58s compile/0.78s test.
No Rust changed after launch. The selected Node/SQLite/socketpair control checks
original custody, close-on-exec worker endpoint and one transfer, bounded valid
readiness, wrong scope/call/version/kind/fields, duplicate field, byte/output
caps/zero, oversize/empty/partial/EOF, expired/far/timeout deadline, read before
transfer/repeated read, controller closure and no marker/event/root refund.
It uses a synthetic peer and isolated HTTP stub, not an actual worker, provider,
VM or central server/PG. Pair-creation failure custody is source-implemented;
no OS fault injection or real worker inheritance/origin proof is claimed. Native process/log/result retained under
target/bound_host_control_2026-10-26/run-1, run-2 and run-3.

Actual trusted worker launch/Python endpoint/origin remain.3.3.2.2; fresh Node
marker coupled to exact producer/current admission/cancellation is.3.3.3.
Cleanup/terminal settlement.2.4 and actual native provenance/central/old-binary
qualification3.3.4/full CI38.3 precede activation. No provider/VM/PG/full-suite/
strict-lint/fresh Rustdoc run or live activation is claimed. Rust8/Python7/SDK1/
server source8/7/journal10 and macro statuses stay unchanged. README objective/
layout/commands unchanged. Book/live/tree/INDEX retain limits; no generic lesson.
