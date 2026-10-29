---
answers:
  - How will the compiled guest adapter use SDK1 without reserving the host root twice?
  - What can the first fixture-only SDK profile claim?
  - Which original owners must survive SDK cancellation and failure?
---
# Original host-owned SDK integration

Owner: PEER-COLLAB.4.3.2.2.2.5.1; REASONBRAID-REPAIR-0990.

Status: R0991 implements strict fixture request/capability/unknown-usage data
under5.2. R0992 implements original supervisor attachment/retained start5.3;
R0995 composes the normal-build fixed root-start thread under5.4.2.2; R0996
implements and qualifies the selected original serial source pump3.1. R0997
adds fixed preparation/Ready/joined stop3.2.1, without an execution grant.
R1000 composes the full fixed owning root/guest/source execution under3.2.2.2.2.
Launcher4 is implemented in its recorded selected local scope. R1001 implements
SDK1 bridge4 with separate original supervisor execution/result. R1002 qualifies selected native5 refusal/abandonment/cut/pending paths; focused
R1003 closes scoped conformance5.5 through original-operation shared kit and
strict focused lint/compatibility. No operator/default route is selected.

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


## R0993 owning driver lifetime (planned)

`GuestSourceCall<'turn>` and `HostFixtureWorker<'turn>` borrow the original
`HostGuestWorker`. The existing native serial loop retains these actual stopped
sources through final reception before ending the loans and finishing the guest.
`AttemptHandle` instead holds a boxed Send stream without that caller lifetime.
Do not convert source custody to copied error/receipt data to satisfy it, or
introduce self-referential ownership or unsafe lifetime extension.

Use one owning blocking thread with an explicit supervisor-held join handle.
It retains the original attachment, guest worker and all source controllers on
its execution stack. SDK invoke/event futures communicate through private bounded
data channels; they own no replacement root, process or admission authority.
A valid request claims this execution once; refusals/duplicates start no work.
Closing a receiver or canceling an await cannot detach the thread or drop an
unresolved source owner. The execution scope must keep its handle until actual
join, including shutdown/Drop. Unresolved native cleanup stays in the scope with
its first cause and full root; no lost-wait retry, guessed PID action or automatic
resolution is introduced. The thread-scope leaf must implement and test this
custody before actual guest/source work is connected.

Ack data follows first actual known stopped source completion/fact, before its
source-consumed publication and remaining guest completion. Provider ID stays
None. An absent ack after possible contact cannot become FailedBeforeDispatch.
Unsupported lookup is not retry advice. Select cancellation strength from actual
implemented behavior; current metadata declares None, not confirmed stop.

A completed SDK stream may describe finished fixed fixture execution only after
original sources and guest have actually finished. That event cannot settle the
host root. The supervisor must consume actual join and the returned original
owner, then await separate trusted fixture-goal proof. The existing native
`outer::host_goal` shows the current proof boundary: exact POST acceptance at its
owned TLS sink after the sink's threads finish. Without that proof, use original
uncertainty/full hold even if SDK completion and clean VM observations exist.
General goal execution remains outside this fixed fixture profile.

Delivery:5.4.2 thread/channel execution scope;5.4.3 original serial source loop;
5.4.4 SDK1 bridge and original supervisor result;5.4.5 selected actual fixture
positive/refusal/deadline/stop/receiver-loss/first-failure controls. Focused strict
conformance5.5 follows completed integration; broader qualification is unchanged.


R0994 implements the private test-built lifetime capsule under5.4.2.1: bounded
one-shot start, independent original-input handoff across spawn refusal, retained
native handle/result, and joined Drop without a detached fallback. Its controls
use actual threads and an observed nonclone object; refusal is labeled injected
ioError with consumed/dropped closure. It does not qualify original Node/FD/VM
custody or actual OS spawn failure. Normal-build promotion and actual original
attachment/fixed-entry composition remain5.4.2.2 before source/SDK integration.


R0995 completes thread-scope2 with a fixed original-host start component in the
normal build. It accepts only the actual attachment, keeps one start/stop control,
creates its own runtime under the original absolute cut, and returns the original
attachment through actual native join. No guest/source/SDK invocation is connected.
Original reconciled Node/root and interrupted-observer controls pass. This promotes
the used R0994 capsule; its earlier test-only scope describes that landing stage.

The new native fact `2026-10-29_native-thread-body-finished-is-not-joined.md`
records the confirmed in-flight observer defect and repair: std is_finished can
be true during blocked TLS cleanup. body_finished is only a hint; joined_result
observes an already consumed join. No automatic joining in a polling observer or
cleanup claim from this flag. Source3/SDK4/actual native5/conformance5.5 remain.


R0996 adds the actual original source pump under5.4.3.1. One inert claim binds
an untouched serial worker; steps retain every original controller and use the
existing per-call workflow. SourceReady follows private actual KnownSource
validation and pauses before a separate consumed-publication step. Canceled
in-progress work cannot restart. Cleanup and parts keep first errors/actual
controllers; unresolved metadata or native waits require retained original
execution/recovery, not a data-only return. Two selected actual fixture cases
qualify natural final and later typed-refusal/EOF through direct waits/TLS cleanup,
with full unresolved outer hold/no terminal. Fixed guest/thread composition3.2,
SDK4, selected broader native5 and conformance5.5 remain; no node option is enabled.


R0997 composes fixed original guest preparation on the owning thread under
5.4.3.2.1, with immutable out-of-band guest/policy/relative CA data and a data-only
Ready receiver. It consumes actual ActiveHostTurn, reuses original protected
preparation/serial launch and returns actual stopped/error custody through native
join. No VM execution or source grant is sent. Standalone Ready IO error remains
beside a later cleanup error owner. Current supported-host Ready-stop, dropped
receiver and queued-stop controls preserve original roots, absent credentials,
no contact/Call/final/terminal, with existing preparation control also passing.
The internal prepare helper returns actual worker within its owning runtime,
before source loans, for consuming VM/source/pending-owner entry3.2.2. That entry,
SDK4, selected native faults5 and conformance5.5 remain; no node option is enabled.


R0998 adds explicit same-stopped-owner fact retry under5.4.3.2.2.1. The
synchronous must-use preparator moves actual FactRecordFailed custody into
RecordingFact and transfers the original storage error to caller custody before
await. Existing record_fact retains the same frozen owner/time across a canceled
write wait, with no source/native-wait/spending reset. Actual one-request fixture
storage-failure/canceled-wait/retry and original early-final controls pass; full
outer charge/no terminal remains. This enables consuming entry2.2.2 to retain
first causes and actual pending owners without reconstructing a source.


R0999 completes the stopped guest's original uncertainty handoff under
5.4.3.2.2.2.1. Unlike returning active turn alone, the no-selector transfer carries
actual private intent/root and its recorded flag into owned UncertainHostTurn.
Selected actual failed unknown write/guest cleanup/retry preserves first reason/
time and one unknown edge, with full charge/no terminal; no-intent refusal keeps
the same stopped owner. See `2026-10-29_original-stopped-guest-uncertainty-transfer.md`.
This closes frozen evidence continuity for full consuming entry2, not SDK/goal
or cleanup authority from data. Remaining SDK/native/conformance gates are unchanged.


R1000's fixed `GuestFixtureSerialExecution` consumes the original attachment and
out-of-band preparation configuration. A private queue of four data events
reports Ready, actual validated SourceReady before consumed publication, final
observation or CleanupPending. It carries no spending/cleanup/goal authority.
One original thread/runtime retains all borrowing source controllers through
final and safe cleanup. Stop/receiver loss/deadline end further work; actual
native/frozen metadata pending owners remain on the stack. Explicit bounded
metadata-retry signals transfer the first original error before awaited retry;
no producer/reservation/grant/publication/native-lost-wait restarts. Unconfirmed
native waits keep join/Drop pending. Actual joined result transfers original
attachment/preparation/process/stopped/uncertain custody and original causes,
never a copied root or SDK-selected settlement. Independent trusted host fixture
goal proof remains required. SDK4 bridges these data events in the next leaf;
selected fault qualification and strict conformance retain5/5.5.

The first pending-recovery native run exposed a real runtime-starvation defect:
synchronous retry receive paused the owning Tokio runtime. Project-local SQLx
PoolConnection Drop schedules return_to_pool there, so an observer acquired no
connection and failed PoolTimedOut. The fixed loop drives that runtime every10ms
while awaiting explicit retry. The same actual native arm now reads the journal
while pending, repairs metadata and consumes original join; normal and directly
affected original-route controls also pass. The owning leaf retains the initial
failed receipt and final passing logs. This is selected local synthetic evidence;
queue-pressure and other driver faults keep their later qualification owner.


R1001 implements `prepare_guest_fixture_sdk` and the paired one-shot
`GuestFixtureAdapter`/`GuestFixtureSdkExecution`. The adapter holds only bound
run/operation and private data/control channels; original execution/result stays
with the supervisor outside SDK futures. Exact request first claims one start;
ack follows actual SourceReady1/None provider ID. Accepted stream completion is
published only after actual consumed join and clean original result, with
unknown usage. Unknown/error joined result yields EOF without terminal.
SDK cancellation remains None/Ignored, lookup Unsupported and no idempotency.
Dropped invoke/stream requests stop intent; unused adapter drop stops queued
execution. Source cleanup-pending data remains independently observable on the
supervisor owner and cannot authorize work or establish cleanup.

SDK1 invoke has no unknown-before-ack variant. After possible contact without
known-source proof, leave invoke pending for supervisor cancellation while its
independent actual joined owner/result remains retained. Never manufacture safe
pre-dispatch refusal. A selected native SDK fixture proves separate boundaries:
actual ack, SDK completion after join, full original charge/unknown while host
proof is absent, exact independent owned TLS sink validation, then existing
original resolution/terminal/settlement. No SDK event chooses that outcome.
Broader stop/refusal/deadline/pending/receiver cases and strict conformance remain
5/5.5; no general goal, operator route or real-provider claim follows.


R1002 closes the selected native5 scope: original binding/profile/deadline/
operation refusals and unused/queued stop before any guest/source child, fresh
revocation and expired original cut, canceled invoke and accepted stream,
pre-ack frozen fact failure/recovery with retained original uncertainty, actual
typed serial refusal after two known sources, and the original independent host
proof/settlement path. Exact native logs/limits live in the owning leaf. Expired
cut may interrupt before a consumed host refusal; preserve Prepared/Starting and
original IO rather than fabricating StartFailed. Queue saturation, eight
completed calls, kernel-origin lost waits, hard/tree guarantees and broader
host/provider/central/restart/full/operator scope remain unqualified. Strict
focused SDK/fake/original host compatibility follows5.5.


R1003 closes internal SDK integration5 with actual original-operation shared
seven-invariant conformance, negative mapping controls, fake/original host guard
compatibility and strict node/adapter all-target lint. Existing certification
APIs retain generated IDs; the additive mapped API validates exact scenario
coverage before invocation and accepts only data, never root authority. SDK1/
report shapes stay unchanged. Actual native suite keeps original supervisor
joins outside certification futures; roots stay fully held/unknown without
trusted host-goal proof, no terminal/refund. Cancellation verifies declared
None/Ignored during bounded accepted work, not an injected infinite hang. Other
boxes remain untested by this run except selected synthetic mechanics. Details:
`2026-10-29_bound-operation-sdk-conformance.md` and the owning leaf. Operator/
action-boundary/live/full/central/restart/remote/release gates remain separate.
