---
answers:
  - What remains between selected task delivery and operator task execution?
  - How does actual task answer data differ from trusted host completion?
  - Where must original work, source requests and terminal reporting be bound?
---
# Original task answer and host completion

Owner: PEER-COLLAB.4.3.3.5.1; REASONBRAID-REPAIR-1033.
Status: original source/answer transport and owning task driver implemented with
focused checks; task SDK bridge and joined host completion implemented. Task
shared conformance and selected native fault qualification pass. The original
pre-admission work owner and explicit Worker library mode are implemented with
selected native checks through R1052. R1053 selected Worker cancellation/tick
recovery/refusal checks pass. R1054 protected configuration-file loading and
R1055 explicit synthetic CLI/configured enrollment/owning teardown are implemented
with focused startup checks. R1056 actual CLI budget denials and pre-ack unknown
return pass selected controls; admission closes before unknown, without terminal
settlement. R1057 actual tick cancellation retains the original pending admission
and one unknown/full actual local charge after resume. Selected Worker/CLI6
closes with focused checks. R1058 actual CLI task/VM/source/TLS/terminal8/delivery
and owning joins pass, followed by real local refusal of separate work. Fixed38B
synthetic output in that control. R1059 separately qualifies two original CLI
tasks/distinct bounded answers and source/TLS/terminal/receipt/delivery correlation,
with a third local refusal and unchanged defaults. R1060 actual same-journal
unknown/known CLI restart preserves first evidence/history/closed admission and
original pending terminal8 delivery without new work. Operator4.3.3 closes with
focused synthetic checks; full/API/remote/native/live verification remains pending.
Delivery evidence/limits remain in
docs/decisions/2026-10-29_operator-tasks-must-carry-original-work.md and its owning leaves.

## Recovered interfaces

| Current interface | Actual behavior | Required task addition |
| --- | --- | --- |
| GuestTaskAttachment / GuestTaskStartExecution | Original once-only task start, actual thread/result custody | Compose full execution without another root or public callback |
| GuestTaskSerialExecution / GuestTaskSerialResult | Fixed original attachment/root/VM/source/answer and consumed joins; result can privately verify original host completion | Shared task qualification and operator integration |
| GuestTaskPreparationExecution | Actual active task, fixed task-source preparation/Ready/stop with original joined custody | Reuse private task preparation helper on full owning execution thread |
| GuestExecutionResult | Bounded original stdout/stderr/lifecycle and task_answer data projection; console untrusted | Owning task driver retains actual data and consumed joins |
| GuestBrokerExecution.publish_observation | Task answer records then lifecycle3, once after original cleanup/source retirement | Original task driver consumes under retained root/cut |
| GuestExecutionObservation / HostGuestWorker | Strict lifecycle data plus separate complete received_task_answer data on actual task worker | Owning driver/SDK and independent host proof |
| GuestFixtureAdapter / GuestTaskAdapter | Separate exact original bindings; fixture diagnostic versus buffered joined task answer; both pass shared SDK1 kit in recorded scope | Remaining task faults/operator qualification |
| ActiveHostTurn.prepare_finish / FinishingHostTurn | Trusted actual root, frozen outcome/time/id, atomic captured task association and durable-before-local settlement; joined task path selects its bounded answer | Remaining task fault/operation qualification |
| crates/reasonbraid-node/tests/worker_delivery/guest_native/outer.rs host_goal | Independent test-owned TLS POST predicate | Not a production HostFixtureProof type or automatic task proof |
| ACTION-BOUNDARY | Textual reviewed Adapter implementers/request/capability/invoke premises | Explicit review for the new task adapter; SDK1/shared conformance unchanged |

Actual source and driver code must be read before reuse. R1033 recovered that
the fixture collector lacked task Launching handling; R1040 explicitly handles
that retained unlaunched task preparation in shared private source recovery.
Unresolved native/metadata states stay on the owning stack. Body-finished hints
are not consumed thread joins.

A retained native console projects five CLI events, one completed agent message,
one completed turn and38 UTF-8 answer bytes. This is old retained fixture data,
not current Node ownership or host proof. The diagnostic also distinguishes
progress messages from final answer, allows an actual empty final text, and
refuses missing/duplicate markers, missing/failed/duplicate turn completion,
missing/non-string/surrogate or oversized answer. Evidence:
target/task_answer_contract_2026-10-29. Production must use strict JSON and
separate codec/ownership controls; the diagnostic is not a runtime parser.

## Meaning of completion

The trusted goal is successful execution of the original assigned work under its
actual retained host boundaries, returning bounded opaque answer content. It is
not a proof that the model's reasoning or answer is true. Domain contributions
remain untrusted. A model/guest console line, SDK Completed, receipt, phase,
matching scope or hash cannot create a root, source owner or settlement permit.

A task result must keep the actual original task/root, source associations,
first errors and consumed native/thread joins. A private completion path can
use those owners after all required conditions pass; failure retains original
uncertainty/full charge and does not silently rerun work. No caller-supplied
boolean or serialized proof object may stand for that path.

## Runtime source association before credential preparation

Native input tests show actual source requests contain the original task as the
CLI's final user text. Tests alone cannot implement this runtime condition for
automatic host completion. Match each task source request against the actual
worker's retained original task intent before source-child/key preparation.

R1034 / PEER-COLLAB.4.3.3.5.2.1.1 implements only the pure bounded
GuestTaskRun.matches_source_request data comparison: strict unique-key JSON,
2MiB ceiling, exact canonical task in the last user message's single input_text
part, earlier environment/later non-user history allowed. Alternate string or
multipart user content refuses. The pure API grants no runtime permission. R1035 /5.2.1.2 binds it only through
the actual original source preparation as described below.

R1035 uses the actual held source work directory and original received Call.
Task preparation opens the fixed request.json name descriptor-relative,
read-only/no-follow/nonblocking/close-on-exec. It requires a private owned
same-volume single-link regular file without extended ACL. Its extent must equal
the original Call and fit the held maximum and2MiB ceiling. Hash those actual
bytes independently against the original Call digest, then compare the final user
input text exactly with the original canonical task JSON bytes. Earlier CLI environment
messages and later non-user tool history are not replacement task input. Do not
trim, reinterpret shell text or compare only the objective field.

WorkerFiles now retains the original request descriptor, bytes and metadata in
the task preparation. Existing file checks re-read the held bytes and reopen the
fixed name under original work, checking before/after the launch SQL gate and
through readiness/grant. Changed bytes/metadata and identical-byte replacement
after preparation refuse. The actual checked task launcher retains that whole
preparation across SQL and cancellation before child/credential preparation;
its once claim cannot retry. Original source/time checks and protected Python
input-capsule comparison at actual producer use remain required. Generic source
behavior stays unchanged. Matching bytes/digest are data checks,
not independent authority: only the original task/worker/call/pending/endpoint
binding can use them. No SDK/work field can supply an expected goal or path.

## Bounded answer projection and private transport

R1036 / PEER-COLLAB.4.3.3.5.2.2.1 implements GuestExecutionResult.task_answer
and its pure project_answer helper. This is data only: actual successful complete
child/capture/input observations, one ordered thread/turn and framed CLI section,
last completed agent message, exact empty/Unicode/newline/NUL bytes. The observed
native metadata diagnostic before turn.started is permitted as data, never a
message or accounting fact. Duplicate/malformed/failed/incomplete/oversize and
nonfinite/surrogate data refuse. Explicit value depth32 and a pre-decode container
budget do not rely on interpreter recursion defaults; literal quoted braces do
not consume container depth. Six new/six original result controls and retained
native data projection pass. No publisher/codec/SDK or host proof is added.

Keep the existing task image and capture limit. Inspect only the original
GuestExecutionResult after its actual VM capture/local cleanup. Require one
ordered fixed CLI JSON section and one successful turn; refuse malformed,
failed, incomplete or ambiguous turn data. Use strict JSON/UTF-8 validation.
The final completed agent message supplies answer text; earlier progress text
is not the final answer. Missing message is failure; an actual empty final text
is allowed, consistently with opaque contribution content.

Design ceiling:32768 raw UTF-8 answer bytes, without trimming or truncation.
The existing combined65536-byte VM capture ceiling also applies; this does not
guarantee every escape-heavy maximum answer fits capture. Oversized/incomplete
capture or answer remains uncertain, never a shortened success. Preserve Unicode,
newlines and NUL as data. SDK/domain output sanitization remains separate.

The task-only private family uses protocol4 guest_task_answer records with exact
fields: protocol, kind, scope_id, source_sequence, chunk_sequence, offset,
total_bytes and data_hex. source_sequence is the actual final consumed source
number; chunk_sequence starts1. Keep1500 raw bytes/lower hex per record and the
existing4096-byte frame ceiling. Nonempty answers use at most22 records; empty
answer uses one record with total/offset0 and empty hex. Require exact consecutive
chunks/extent, integers rather than booleans, no unknown/duplicate fields, original
scope and actual retired source context. Validate UTF-8 only after full assembly.

R1037 / PEER-COLLAB.4.3.3.5.2.2.2 implements only the pure Rust/Python answer
codec. GuestTaskAnswer complete-data validation/frames/parse_chunk and Python
wire helpers enforce these exact bounds and fields, including empty record and
UTF-8 split across chunks. Four Rust controls include actual byte-identical
Python exchange; three Python controls pass. Chunk parsing returns raw bytes and
total, not a completed receive. Actual receiver must retain stable total and
require full extent before exposing answer. No data constructor or matching
scope/source label creates original ownership, once claim or execution proof.
Actual publisher/receiver/closure integration remains5.2.3.

Send once after original VM/broker/source retirement and local cleanup, before
the existing final protocol3 lifecycle observation, under the original work cut.
No concurrent publisher may interleave. The actual task receiver claims once
before reading; partial/invalid/canceled receive cannot retry or expose a partial
answer as complete. Retain data on the original worker and keep ordinary serial
families unchanged. Record data is not an execution/goal/usage permission.

R1038 / PEER-COLLAB.4.3.3.5.2.3 integrates actual task-only publication/receipt.
The existing original cleaned publisher/retired exchange checks and once claim
cover answer records followed by lifecycle3 under the original cut. Actual task
input selects this path; generic serial remains lifecycle-only. Node's existing
final-read claim/reader lock covers all chunks and lifecycle, using actual root
scope and guarded consumed-source count. Store complete answer only after full
extent/UTF-8, final lifecycle and original source/time checks. Invalid/partial/
expired reads retain original worker and spent claim, cancel control and cannot
retry. received_task_answer is retained data, never semantic/usage/host proof.
The actual owning driver and all source/guest/owning-thread joins remain5.3.

## Original driver, SDK and trusted finishing

R1039 / PEER-COLLAB.4.3.3.5.3.1.1 adds actual task-specific preparation on
shared private Execution machinery. GuestTaskPreparationExecution takes the
original ActiveGuestTask and out-of-band configuration; fixed task sources and
actual task control retain ownership through refusal/Ready/stop/queued stop and
consumed join. Its private prepare_task_guest_owned helper is reusable by the
full driver5.3.1.2. Stopped task/answer views borrow data without another root or
permit. Four selected native preparation cases retain original task/scope/cut,
full parent/one outer boundary and no execution/source/provider grant; generic
view preserves the task tag. This is not full execution or host completion.

Use the shared private owning execution mechanics with an actual task attachment
and trusted out-of-band configuration. Retain roots, first causes, original cuts,
all source loans and actual joins outside cancelable SDK futures. No caller body,
script selector, replacement deadline, second root or ordinary execute_attempt
fallback. Handle frozen metadata recovery and Launching/Dispatching uncertainty
without resetting work or inferring unused state.

R1040 / PEER-COLLAB.4.3.3.5.3.1.2 implements the fixed owning task driver on
shared private Execution/source-recovery machinery. Actual attachment.begin,
task preparation, source pump and answer/custody/error retention stay on its
owning stack through stop, observer loss and metadata recovery; body hints are
not joins. The collector handles retained task Launching preparation, with
unresolved native/metadata owners staying held. Original task/answer data and
actual stopped/uncertain root survive consumed join. Selected actual normal/
queued-stop/observer-loss/frozen-metadata controls pass; one request/first storage
cause/full charge persist through recovery. Remaining task fault cuts5.4.2,
SDK binding5.3.2 and independent host proof/terminal comparison5.3.3 remain.

SDK1 request/operation must exactly match the original task binding. Known-source
acknowledgement follows actual original source acceptance, not guest Ready. Keep
SDK1's pre-ack unknown observation pending when contact cannot be disproven;
the separate supervisor still owns stop/join/result. SDK chunks contain only
complete bounded answer data. Completed can follow actual consumed join, but
remains an observation separate from host outcome/settlement. Apply the shared
seven-invariant conformance kit and explicit static adapter-boundary review.

R1041 / PEER-COLLAB.4.3.3.5.3.2 implements the distinct GuestTaskAdapter and
prepare_guest_task_sdk factory on the original fixed driver. Exact original
request/operation/deadline and once claim precede start; source count1 proves
acknowledgement, not Ready. Unknown pre-ack observation remains pending with
separate supervisor custody. GuestTaskSdkExecution publishes complete bounded
answer data only after its actual join and successful original stopped/source/
answer/lifecycle checks. The stream emits one exact answer chunk then SDK
Completed without usage; neither establishes host proof or settlement. Static
boundary review includes the sixth Adapter, task parser/profile/capabilities/
invoke and ordinary-dispatch refusal. Shared task conformance is qualified by R1045/5.4.2.1 in its selected scope.

Trusted task completion requires original task/source association, known durable
source results, complete bounded answer, successful actual VM/capture/input
checks, all original source/guest cleanup and consumed owning-thread join, with
no unresolved first error or metadata/native uncertainty. Keep the actual original
root and task origin; no proof constructor from copied result fields or receipts.
The answer remains untrusted content even when execution completion is verified.

At original terminal reporting, compare the admission-captured task command in
the actual terminal transaction, not only before awaiting SQL. A changed task
cannot receive an earlier task's answer/report after a writer-lock delay. This
is original-work association, not a new spending/admission requirement for late
cleanup. Preserve frozen outcome/event/time and durable-before-local settlement;
any failure retains the same actual finishing owner and full unresolved charge.
A generic trusted-root finish API is not itself an automatic task proof.

R1042 / PEER-COLLAB.4.3.3.5.3.3.1 binds actual FinishingHostTurn task_command
to the terminal transaction. After BEGIN IMMEDIATE and original scope/replay
checks, a new terminal write compares the exact captured command. A changed task
refuses before state/history/outgoing/finalization writes or local settlement;
the original frozen finisher/charge remains. Existing durable exact replay keeps
its already-committed original association, even after later edits. No fresh
spending/deadline/revocation/schedulability gate is added to late cleanup. The
private verified actual joined-task completion path is implemented by5.3.3.2.

R1043 / PEER-COLLAB.4.3.3.5.3.3.2 adds GuestTaskSerialResult.prepare_finish.
It consumes actual original joined result custody with no caller outcome/proof
fields. Private verification requires no retained errors, known original sources,
complete answer, matching actual stopped task/answer/readiness/scope/final source
and all successful original VM/capture/input/reap/group/deadline/delivery checks.
Private result construction and public consumed owning join provide provenance;
no SDK event or copied label/result field can substitute. Success selects the
opaque retained answer into the original frozen finisher. Unverified returns the
whole original result; finisher refusal retains actual root plus task/answer.
Verification itself writes/releases nothing. The answer remains untrusted and
existing native monitored/resource/live qualification limits do not expand.
R1045/5.4.2.1 qualifies the shared task SDK kit in its selected synthetic scope;
R1046/5.4.2.2 closes selected current native task source/metadata/cancellation
qualification. Worker/CLI and broader gates remain.

## Delivery order and qualification

1. Pure bounded original-task/source-request matching, then protected original
   request read and actual checked-launch integration before key preparation.
2. Bounded answer projection, Rust/Python private codec, original once-only
   publisher/receiver and selected native answer delivery.
3. Original owning task driver/result, SDK1 bridge/static boundary review and
   independently verified host finishing with atomic terminal task association.
4. Shared SDK conformance and focused native success/uncertain/cancel/metadata
   controls; then Worker/CLI integration and its exact end-to-end scope.

Each code slice owns its task leaf and smallest meaningful check. No full audit
between implementation slices. Full/API/remote/central/restart/release gates stay
separately owned and must close at their required boundaries. No live provider
spend or operator enablement is authorized by this contract alone.
