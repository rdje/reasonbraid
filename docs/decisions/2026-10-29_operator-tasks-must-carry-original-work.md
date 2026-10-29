---
answers:
  - Why cannot rb-node select the existing guest fixture for ordinary work?
  - What must the operator task profile carry and bind before starting a guest?
  - Which owners and qualification gates remain required for operator opt-in?
---
# Operator tasks must carry the original work

Owner: PEER-COLLAB.4.3.3.1; REASONBRAID-REPAIR-1014.
Status: R1015 bounded data, R1016 original preparation/inspection and R1017
once-only retained original start are implemented. R1018 adds the fixed owning
start thread using shared private start/body/join mechanics. Task runtime execution remains pending; no runnable operator task
profile or new provider execution qualification.

## Existing contract

The public core WorkItem asks for contribute or revise work and carries a role,
subject and objective. The Worker passes that work to ordinary supervision.
GuestFixtureRun instead accepts exactly the explicit three-field guest_fixture
intent, and the fixed guest program asks for a synthetic startup marker. Its
SDK completion cannot stand for an answer to an unrelated contribution goal.
The original integration decision already forbids that substitution.

The supported synthetic action qualification is complete in its recorded scope
under PEER-COLLAB.4.3.2.3. It does not supply a general task-input transport,
answer contract or operator selection. Keep its artifacts, fixed pins and tests
separate. Do not widen the fixture parser or reinterpret its labels as tasks.

## Bounded task intent

Use the existing SDK1 RunRequest data envelope; no SDK type or public server
WorkKind is added by this plan. The new internal version1 task profile is named
`darwin_arm64_serial_task`, distinct from the fixture profile. Its data envelope
contains exactly kind=guest_task, profile, version and work. Work contains exactly
kind=contribute, agent_role, subject and objective from the original WorkItem.
The first profile rejects revise before children; challenged-contribution context
remains owned by PEER-COLLAB.4.5. Never silently discard a revision target.

Preserve text as opaque Unicode, with no trimming, shell evaluation or implied
authority. Initial per-field UTF-8 limits are role1024 bytes, subject4096 bytes and
objective16384 bytes; the complete canonical JSON envelope is bounded at32768
bytes. These are design ceilings, not measurements. Validate the final encoded
extent as well as each field, including escaped characters. Paths, commands,
credentials, provider/model selectors and policy/usage claims cannot be added to
this envelope. An explicit deadline remains required and budget hints unsupported.

Parsing produces data only. Before original start, the attachment must compare
that intent with the exact original journaled command's typed WorkItem under
retained original ownership. A caller's scope copy, matching operation string,
observer hash or edited request cannot establish the match. Original admission
metadata and both parent/local budget checks remain independently mandatory.

## Original task preparation

R1016 captures bounded original command bytes inside the same transaction that
creates the original admitted scope. The capture is private to PreparedHostTurn;
a later scope or journal read cannot reconstruct it. Commands over 65536 bytes
remain valid for existing generic host preparation, but cannot enter this task
profile. The new task owner validates against that captured WorkItem and retains
the actual root outside its borrowed asynchronous inspection.

Inspection compares current exact bytes to the captured bytes before fresh
scope/admission checks in one transaction. It writes no marker or hold and grants
no later permission. A canceled or refused inspection leaves actual original
custody with the caller. R1017 task start repeats this original-work comparison in
its actual fresh Dispatch transaction, retaining the first clock/error and whole
original prepared/active owner across cancellation. Active task custody keeps
original input evidence. No cached inspection success authorizes later work;
R1018 retains the original start on its fixed owning thread with actual join
custody and contained cut handling. Future producer checks and actual runtime
delivery remain required.

## Delivery and execution

A distinct fixed guest program must receive a bounded per-attempt task data
object. Do not interpolate work into shell/source, change an image per prompt,
accept a script selector, or read ambient configuration. Choose the concrete
one-way transport only after a diagnostic through published runtime/CLI
interfaces establishes its framing, bounds, cancellation and actual task input.
The fixed image then needs its own protected pin and native qualification; the
fixture source map and image pin cannot qualify it by association.

Retain original attachment/root/start, worker/source loans, causal clock, first
error and all actual joins outside cancelable SDK futures. Reuse lifecycle
mechanics only where their types still retain those original owners. Do not send
a host-owned operation through ordinary execute_attempt or reserve a second root.
A new task adapter/scope requires explicit static-boundary review and the shared
SDK conformance checks before operator selection; a declaration is not a permit.

Completion must have a separately specified trusted host proof over the original
task, actual source results and consumed joins. Guest console, model text, SDK
Completed, a copied receipt or a caller-supplied usage claim cannot mint that
proof or settlement. Doubt retains original uncertainty and the full hold. A
returned answer remains untrusted contribution content; successful execution
does not prove its semantic correctness. Original durable reporting/recovery
must preserve that distinction and avoid silently repeating ambiguous work.

## Operator delivery order

1. PEER-COLLAB.4.3.3.2: bounded task data and exact original command binding.
2. PEER-COLLAB.4.3.3.3: original task attachment/start and retained custody.
3. PEER-COLLAB.4.3.3.4: actual bounded task delivery and fixed program/pin.
4. PEER-COLLAB.4.3.3.5: original task driver, SDK data and host completion proof.
5. PEER-COLLAB.4.3.3.6: explicit Worker/CLI opt-in and truthful incarnation facts.
6. PEER-COLLAB.4.3.3.7: focused operator end-to-end qualification and book closure.

CLI selection must preserve the existing fake path and make incompatible flags
explicit. Runtime/provider configuration stays trusted local operator data,
separate from work text. Both central reservation and local denial must start
zero children. A fixed synthetic provider is described as synthetic; no model
identity or live-provider success is fabricated. Arbitrary/live providers stay
under PEER-COLLAB.4.3.4 with separately authorized bounded inputs and actual spend.

Each implementation slice uses focused checks and a normal commit. Existing
full/API/remote/central/restart/release owners remain active; complete the full
clean checkpoint before any push or qualification that requires it. This plan
neither enables a CLI nor changes a wire schema or current runtime behavior.
