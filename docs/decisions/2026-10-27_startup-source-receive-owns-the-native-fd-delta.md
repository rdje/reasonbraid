---
answers:
  - How does source adoption close descriptors not reported by recvmsg?
  - Why is a startup source receive window different from a concurrent FD sweep?
  - How can source adoption inspect a descriptor table filled by incoming rights?
  - Can the startup source mechanism be reused for active control sockets?
---
# Startup source receipt owns the native FD delta

- Date: 2026-10-27
- Owner: PEER-COLLAB.4.3.2.2.2.4.4.4.2; REASONBRAID-REPAIR-0900.
- Status: accepted for the fixed quiescent source startup only.

## Context

The selected runtime can install descriptors that its ancillary result does not
report. Refusing truncation and closing only reported rights leaves hidden
imports alive. The owning task's native before/after record provides the actual
measurements and commands; this record defines the ownership boundary.

R0882 rejected a descriptor-table sweep in a broker with parent/VM threads.
That remains correct. Source adoption already runs before runtime queries,
watchers or exec, and R0899's fixed entry guard rejects ambient inherited
descriptors before the original stdio roles are duplicated. The original stdio,
reply duplicate and selector owners stay held throughout source adoption.

## Decision

Within that quiescent startup, surround each native receive with a private
descriptor window. Require the main Python thread with no other Python thread,
keep blockable signals masked, and perform no other FD-mutating work. The fixed
source prelude provides this supported context; thread-count checks alone do
not establish quiescence for arbitrary callers or unknown native background
actors. Received labels provide no origin or permission.

Open the kernel descriptor directory and a private spare before receiving.
Snapshot live descriptor numbers, perform the native receive, then release only
the original spare before inspecting the held directory again. This reserves
space for the listing's transient duplicate even when incoming rights fill the
table. The window claims every new actual descriptor before marking any of them
noninheritable, including when the native call raises.

Compare reported rights with the complete owned delta. Missing, repeated,
foreign, hidden or truncated rights refuse; reported integers never authorize
closing a descriptor absent from that delta. On success, the ancillary sequence
defines source-role order, independently of numeric descriptor order. On
failure, original capsule cleanup drains all claimed imports. Auxiliary closes
are claimed once; primary, marking and close errors remain available together.
Failure to inspect or confirm cleanup never produces readiness or a usable
capsule. The original fixed process owner still requires physical finish.

## Consequences

`/dev/fd` is a required read-only OS metadata dependency, not project storage.
The native control independently enumerates its bounded FD table with fstat,
preserves held originals and tests the full-table case. No larger ancillary
buffer or guessed kernel maximum is treated as a no-hidden-rights guarantee.

This mechanism must not be moved to active control-channel reads. Their
parent/VM threads violate the quiescence premise; R0882's anonymous reply-pipe
choice and its no-concurrent-sweep restriction remain in force. Native
source-family control now uses original pipes (R0905), with selected original
inheritance/source-clock qualification (R0906) and boundary reconciliation
(R0907). Local malformed-source controls and the native original valid exchange
retain their distinct scopes; remaining native faults/full verification stay owned. No adapter opt-in, root settlement or general
multithreaded safety follows from this decision.
