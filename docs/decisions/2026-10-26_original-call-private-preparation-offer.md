---
answers:
  - How does the Node send a private preparation offer for its original pending call?
  - Can host configuration replace scope, call, command, model or credential identity?
  - What happens after duplicate, invalid, expired or failed preparation writes?
  - Does a preparation offer prove worker origin, dispatch or spending authority?
---
# Original-call private preparation offer

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.2.3.3.2.2.2.3.3.1; REASONBRAID-REPAIR-0810.

Clean90a8e4d7/989464 precedes activation. Source3be551 recovers original pending
custody, owned pair, finite maxima and absolute deadlines; R0809 establishes the
private preparation protocol. Node needs its own exact writer before launch.

HostFixtureConfig is immutable private-field data: canonical bounded relative
profile/work paths, nonzero u16 port, lifetime_ms1..30000. Components, depth16,
path bytes1024 and component bytes255 match the protected Python path contract.
Empty, absolute, dot/parent/.git, repeated/trailing separator, non-ASCII or other
invalid components refuse. Equal profile/work refuses. No scope/call/program/
command/credential/model/endpoint/response argument or deserializer is supplied.
Cloning config copies data, not an owner, grant or permission. Debug is redacted.

HostCallControl::send_prepare claims its one attempt before validation/I/O.
The worker endpoint must already have transferred, readiness must not have been
received, no prior offer is permitted, deadline must be positive and <=5s away,
and config lifetime cannot exceed original call's held wall maximum. Scope/call
come only from original pending custody. It serializes exactly protocol1/prepare,
original labels and host config in <=4096B JSON with a four-byte big-endian size.
The control-frame cap is distinct from the later provider-body byte declaration.

Blocking writes resample the same absolute deadline for prefix/body/partial
writes/interrupts. Async callers must use a blocking task. Any failure closes/
poisons the channel, with no retry, alternate config, Dispatch/fact/event/root
debit/refund or usage/cleanup claim. A fully or partially written offer followed
by timeout remains consumed. Existing raw readiness still accepts data only;
it is no authenticated worker. Actual fixed launcher/runtime/source/original
endpoint/child custody remains sibling.2, fresh spending gate.3.3.3 later.

6d6961 exit=0/full: cargo test -p reasonbraid-node --test worker_delivery
bound_host_prepare_offer --locked;1pass/0fail/14filtered,1m18s compile/0.22s test.
No Rust changed after launch. Native process/log/result retained at
target/host_prepare_offer_2026-10-26/run-1. The selected Node/SQLite/socketpair
control verifies exact original eight-field frame, config getters/redaction,
one offer and poison/EOF on duplicate, invalid path/port/time data, before-
transfer/after-readiness/expired/far/over-hold/closed-peer refusal, original
custody/facts/events unchanged and no local root refund on failure/drop.
Peer is synthetic. No Python parser/process interoperability, actual worker/
provider/VM/central server/PG/full suite/strict lint/fresh Rustdoc was run.
Actual backpressure/source/origin/cancellation faults remain native3.3.4/38.3
before activation, with terminal/local integration.2.4 separately owned.

Book/live/tree/INDEX aligned. README objective/layout/standard commands,
Rust8/Python7/SDK1/server8/7/journal10/macros unchanged. No generic lesson promoted.
