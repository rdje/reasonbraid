---
answers:
  - How will the compiled guest adapter use SDK1 without reserving the host root twice?
  - What can the first fixture-only SDK profile claim?
  - Which original owners must survive SDK cancellation and failure?
---
# Original host-owned SDK integration

Owner: PEER-COLLAB.4.3.2.2.2.5.1; REASONBRAID-REPAIR-0990.

Status: R0991 implements strict fixture request/capability/unknown-usage data
under5.2. R0992 implements original supervisor attachment/retained start5.3.
Launcher4 is implemented in its recorded selected local scope. The runnable
compiled SDK fixture driver and focused conformance remain5.4–5.5. No operator/default route is selected by this decision.

## Actual contracts

`crates/reasonbraid-adapter/src/contract.rs` defines SDK1: `RunRequest`,
capabilities, `invoke`, acknowledgement/event stream, cancellation, status and
usage normalization. It has no `PreparedRun`, reservation issuer, incarnation
constructor or host-turn owner. The richer shape in `ROADMAP.md` §11.2 is the
target architecture, not an already implemented SDK interface. Changing SDK
types or semantics requires a version decision and renewed qualification.

`crates/reasonbraid-node/src/supervisor.rs` ordinarily reserves a local root,
creates an attempt and records Dispatch before invoking an adapter. Its atomic
`journal/adapter_dispatch.rs` gate refuses an operation with a host scope.
`tests/worker_delivery/host_ownership.rs` also exercises the direct supervisor
gate, independently of the Worker's friendly early refusal. Preserve this gate.

The host route already owns the reservation through `PreparedHostTurn` and
`ActiveHostTurn`. The latter moves into `GuestTurnControl`, `PreparedHostGuest`
and `HostGuestWorker`. Actual source calls borrow this original worker. A
stopped guest returns the same active turn; an unconfirmed wait retains its
actual worker. `FinishingHostTurn` persists bound closure and terminal report
before settling the original local root once. `UncertainHostTurn` retains the
same root and original clock; SDK or guest data cannot construct these owners.

R0992's `prepare_guest_fixture` consumes the original preparation and binds the
strict fixture request to its exact operation/deadline. The attachment retains
that preparation and first clock outside its borrowed begin future. Start is
claimed once; success uses the original fresh transaction and private field
transfer into Active. Refusal retains the first error; cancellation leaves
Starting without retry. The controlled cancellation proof holds an actual SQLite
write lock before the transaction, not an ambiguous-commit claim. No child or SDK
invocation starts. The generic host-owned SDK refusal remains unchanged.

## Selected integration

Add the compiled guest implementation on the node side of the SDK boundary,
where original host types are available. The adapter crate continues to define
the vendor-neutral contract; it must not acquire a dependency on the node.
Use an additive supervisor path that consumes the original host preparation.
Do not send that operation through ordinary `execute_attempt`, remove its guard,
copy a scope into a permit, or reserve and dispatch a second root.

The one-shot adapter binding must retain actual custody outside cancelable
event futures. Its owning blocking thread runs the fixed original serial
worker and sources; all worker/source waits and first failures remain owned
until consumed. A lost or interrupted consumer does not detach cleanup, resend
a request, retry a lost wait, or release the parent. Design the concrete handoff
in5.3 against these existing owners before invocation is implemented in5.4.

The first run-spec explicitly requests the fixed synthetic fixture exercise.
It accepts no arbitrary goal prompt, credential, command, script, runtime path,
provider identity or usage selector. Runtime configuration remains trusted
out-of-band input and still requires original protected preparation. Do not
silently ignore an ordinary Worker prompt while running a fixed guest program.
General model-task execution and actual operator selection retain their later
owners; a fixture success is not evidence that either is implemented.

Declare only measured capabilities. Provider idempotency and status lookup are
unsupported. No provider ID may be synthesized from a local scope, thread or
attempt. Unproved token/cost usage stays unknown. The SDK carries no incarnation
authority; operator lineage must later reflect actual selected profile/harness
facts rather than a fabricated model identity. The fixed fixture has no general
tool or policy-injection support to advertise.

Readiness, execution-grant publication and VM exit are not provider acceptance.
The new adapter's acknowledgement must await the first actual source's known
completion, recorded from its original stopped producer after the real response
and direct cleanup. Source Dispatch/grant alone is insufficient. Emit this ack
before original consumed publication/remaining guest completion, keeping the
fixture result separate. This is the selected5.3 boundary; runnable SDK emission
remains5.4 and no provider ID is invented. Missing proof after possible
contact stays unknown. Cancellation declaration must match the implemented
request and cleanup behavior; a request alone cannot report confirmed stop.

SDK output and terminal labels remain data. Only the original host supervisor
can finish the root after trusted proof of the explicit fixture intent and
completed source/guest cleanup. Where either is unresolved, record original
uncertainty and retain the full hold. Do not reuse the generic SDK refund path
for a root already dispatched by host admission. No guest console, final-frame
label, copied receipt or caller-supplied usage can authorize settlement.

## Delivery and qualification

Implement in order:5.2 strict request/capability data,5.3 original attachment,
5.4 actual fixture driver/SDK lifecycle,5.5 focused compatibility and closure.
Each slice has its own task/commit and smallest meaningful check. The final
integration leaf owns strict focused Rust lint/conformance, not a full matrix.
ACTION-BOUNDARY remains `.4.3.2.3`, operator opt-in `.4.3.3`, bounded real-harness
qualification `.4.3.4`; existing full/API/remote/central/restart gates remain.
