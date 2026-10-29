# LIVE_STATUS.md — authoritative live progress tracker

## Current status

This table records current qualification and its remaining limits. Historical
phase exits and the corrective review's closure are dated milestones; current
qualification remains bounded by the scope and restrictions stated here and in
the book. Moving work is derived rather than copied into this table.
**Open work**: `python3 -B scripts/census_open_leaves.py` — the corrective tree's
open leaves by bug-bar class, then every other tree's open leaves.
**Where the build differs from the frozen plan**, and the limit each deferral
leaves: the book's [qualification review](docs/book/src/qualification-review.md).
**What each repair changed**: the book's [recent changes](docs/book/src/recent-changes.md)
and their owning task leaves; earlier entries remain below. The corrective review
closed at its bug bar on 2026-09-29; subsequent engine work and findings retain
their task-tree owners. Phase-tree completion and current qualification have
separate evidence; each row states its qualification and remaining limits.

| Area | Status | Current evidence and remaining work |
| --- | --- | --- |
| Roadmap and task-tree conversion | Done | `PROGRAM` maps all phases, gates, backlog items, ADRs and demonstrations; `docs/tasks/RB-SEED.md` holds the original census. |
| Claim-verification policy | Done | Local policy matches the director-authorized pgen donor at the startup comparison; subsequent claims still need all three verification legs. |
| Discipline and continuity | In Progress | The corrective review owns local storage, disposable verification, doctrine defects and document containment. `scripts/check_doctrines.sh --fast` enforces current invariants and staged safety per commit; the default full gate runs instrument/history/prose checks at checkpoints and in CI, and the ledgers rotate losslessly through Git history. |
| Phase 0 — contracts and experiments | Mostly Done | Historical G0 package and owner signoff retained in `PHASE-0`; the corrective review re-examined its authority, budget and adapter claims. |
| Phase 1 — LAN vertical slice | Mostly Done | Historical demonstration retained in `PHASE-1`, and the web console carries a real-browser control; the corrective review re-examined its authority and demonstration claims. |
| Phase 2 — identity, delivery and recovery | Mostly Done | Historical machinery retained in `PHASE-2`; the corrective review re-examined revocation, fencing, budget and recovery. No trace sink exists (telemetry stays in the process until a non-loopback deployment), and a restore returns the last backup: there is no point-in-time recovery. The qualification review states both limits. |
| Phase 3 — directory and recruitment | Mostly Done | Historical machinery retained in `PHASE-3`; the corrective review re-examined tenant visibility, recruitment and automatic initiation. Churn, partition and at-scale storm tests and a relevance evaluation are not built; the qualification review states the limit and what reopens it. |
| Phase 4 — resources and evidence | Mostly Done | Historical G4 record retained in `PHASE-4`; the corrective review re-examined acquisition isolation, evidence integrity and retention. |
| Phase 5 — deliberation and evaluation | Mostly Done | Historical G5 subtraction gate withdrew the quality-lift claim; the corrective review re-examined workflow and evaluation. |
| Phase 6 — governance | Mostly Done | Historical G3 machinery exit retained; binding use remains gated; the corrective review re-examined policy, publication and deployment. |
| Phase 7 — Internet qualification | Mostly Done | Hardening machinery exists; G6/G7 Internet exposure remains NOT MET. The director greenlit Internet exposure over HTTPS with OAuth on 2026-09-25, security first; owner-only first (the director and their own agents), gated by our own evidence; opening to anyone else still needs an independent threat-model review and penetration test (`docs/runbooks/external-security-review.md`). External threat-model, injection and penetration-test evidence remain required. |
| Phase 8 — federation and interoperability | Mostly Done | Work is handed to a node only over an open route from the site's home region to the region its host is placed in. A tenant can be exported as a signed bundle, verified offline, and imported by another site that trusts the exporter, every refusal audited. Leaving a site follows a runbook whose round trip is tested. The protocol and the node channel serve one version back, a release can be rolled back, the check that qualifies an adapter reports only what it ran, and an agent node written in Python from the published description alone answers a thread against a live server. G8 was met on 2026-10-02 on the local guard of record, every line within a stated limit; the remote run follows at the next push and the director has not yet signed it. Selected supported-profile source/legacy/raw safety and original host-fixture known/late/unknown outer proof pass (R0936–R0938). Internal serial implementation and selected native fault/compatibility lane6.3 pass through R0987: actual two-call success and early final at capacities2/8; fresh root/later reservation/Dispatch; Unknown/Unused consumption refusal; pending cleanup, real EPIPE and labeled wait-fault custody; policy/input/work guards and original guest/source/parent cuts; full capacity1/2 retirement followed by fixed denial with no extra work. Current original authority, nine raw-main and six public raw Node cases pass again. R0996 adds the retained source pump with selected actual two-source natural/refusal controls. R0997 preparation/Ready/joined-stop controls pass without execution/source grant. R0998 frozen-fact retry preserves one request/first error/time through failed and canceled writes. R0999 stopped guest uncertainty transfer preserves first evidence after failed storage and cleanup. R1000 full owning root/VM/source execution passes selected normal and retained metadata-recovery controls; idle recovery drives storage tasks, one request/full outer/no terminal. R1001 paired SDK1 bridge/original supervisor custody passes actual source ack, completion after join and independent host-proof-before-original-settlement control. R1002 selected SDK binding/unused/stop/revocation/expired-cut, canceled invoke/stream, pre-ack frozen metadata recovery and typed-refusal controls pass; original success/independent host proof rerun0. R1003 actual fixed guest passes the same shared seven-invariant SDK kit with original operations and retained joins/full roots; strict node/adapter all-target lint and focused compatibility pass. The certificate leaves other qualification boxes untested except selected synthetic mechanics; operator/default selection and broader gates remain. R1004 repairs the static ACTION-BOUNDARY census to include node declarations and guest scope; malicious-action qualification stays explicitly due before opt-in. R1005 selected actual model-directed filesystem/process actions pass with matched tool output and independent host canaries after a checked guest temporary-storage repair; network/redirect/config/MCP and premise closure remain due. R1006 selected network attempts pass with a live host-owned listener and positive before/after controls. R1007 deliberately refused reservation retains original source stage/storage cause through joined cleanup with SDK observation pending and full root unknown; the first untraced R1006 refusal still has no retrospective cause. R1008 actual protected POST/server302 write and live forbidden destination controls pass with no destination connection; source/root remain unknown and SDK observation pending. Server write is not parsed-client302 attestation. R1009 actual active-provider/MCP-config-file tamper attempts pass with matching positive tool output and independently unchanged host bytes; enabled MCP remains unqualified. R1010 unoffered MCP-shaped response failure path passes with first known response/no second protected request or SDK completion/live target0/full root unknown; Receive EOF is not a specific client-cause attestation. Canary readiness assumption repaired with actual late-peer/empty-queue controls. R1011 mandatory runtime/corpus source-premise drift controls pass with explicit static/no-authority limits. R1012 adds fixed action SDK/entrypoint selection and actual protected image-pin enforcement, with qualified action success and older image refusals. R1013 remaining five selected native action cases pass through the fixed path; supported synthetic action/premise task2.3 complete. R1029 selected original task prompt delivery passes actual Node/VM/source/TLS for239/299/32768-byte inputs on one fixed image, including opaque text and the full ceiling, with independent provider-body comparison and consumed cleanup. R1030 reproduces and fixes original task freshness before source-child/credential preparation; selected synchronous bypass, changed-work and canceled-SQL custody controls plus repeated task-input positives pass. R1031 selected original task reservation/Dispatch refusal and canceled live-source grant controls pass with original custody/cleanup and conservative charge. R1032 actual original task startup with qualified action bytes refuses before Ready/VM disk/provider, with exact original image readback/child cleanup. Selected task delivery/native scope is complete. R1034–R1038 add original source-request association and bounded answer projection/codec/once transport; three original native input cases each retain38-byte answer/retry refusal and actual cleanup. R1040 original owning task driver passes selected success/queued-stop/observer-loss/frozen-metadata controls with one request and actual joins/full charge. R1041 exact task SDK1 bridge passes selected normal/pre-ack-refusal/unused native cases: exact answer only after actual join, original factory/refusal custody and six-Adapter static review. Independent host proof/CLI and task conformance stay pending, with no task terminal or settlement qualification. Operator/live/full and other unqualified scopes remain. Readiness failure diagnostics retain first cause through actual guest/TLS cleanup; the first untraced timeout's exact internal timeline remains unknown. Results are local monitored/synthetic evidence, with one/two extra denial frames and capacity8 allocation/one source; they do not qualify sixteen-frame native saturation, eight completed calls, kernel-origin wait errors, billing, hard/tree guarantees, other hosts or central/restart behavior. R0988 completes the scheduled formatter recheck with project check0; the retained upstream counterexample stays owned under deferred6.5. Full local/API/remote gates remain before trusted adapter opt-in. Detailed evidence/limits: `docs/tasks/PEER-COLLAB.md` and `docs/book/src/adapter-boundary.md`. The engine comes before clients and chat (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`). |
| Phase 9 — stable release | Not Started | G9 requires sustained operational evidence and the outstanding release decisions. |
| Corrective review | Done | Ended 2026-09-29 at its bug bar (`REASONBRAID-DOC-0162`): every leaf in a blocking class (cross-tenant; integrity of state, money, evidence or publication; a false claim; a gate that lies) closed with reproducible evidence, every deferred leaf with a readable trigger and a limit the qualification review states, the qualification review reconciled with measured behaviour, and the full CI checkpoint green on a pushed commit. Deferred items keep their owners and triggers. |

## 2026-10-27 — Original fixed reply-pipe roles connected (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.2.2.2`)

R0886 transfers original paired socket/pipe endpoints through pending/worker/
Command custody into matching fixed0/1/2 roles. Typed mains bind before threads;
source publishes admitted body after cleanup, Node counts separate, no socket
body reader. Native paired/Node and affected Python/actual pipe-source controls
pass. Broker still prepares only; bounded receipt/VM qualification remain later.
Director-approved workflow streamlining follows this clean committed slice.
Details: docs/decisions/2026-10-27_original-fixed-reply-pipe-role-transfer.md.

## 2026-10-27 — Typed fixed-stdio reply-pipe owners (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.3.1`)

R0885 adds private typed reader/writer factory for only stdio2 before threads:
exact FIFO/uid/access, tracked masked duplicate, CLOEXEC/nonblock and original
slot retained. Once claim before checks, ambiguous close never retries a reused
number. Four controls/nine isolated children pass. No active entrypoint/body/VM
route or Node permission from shape. Original Node transfer/wiring follows;
product/schema/macros unchanged.
Details: docs/decisions/2026-10-27_typed-fixed-stdio-reply-pipe-owners.md.

## 2026-10-27 — Original guest launch builder retained (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.2.2.1`)

R0884 holds actual Command before stdio moves and across setup/spawn error;
common private helper stores Child before parent copies drop. Explicit cleanup
releases failed builder after exact-child wait, no retry/stdio-role change.
Native failed-builder and selected two-case Node controls pass after a test-only
conversion correction; actual descriptors held/released and children reaped.
Pipe transfer/Python binding follows; macro/schema/product contracts unchanged.
Details: docs/decisions/2026-10-27_retained-original-guest-launch-builder.md.

## 2026-10-27 — Original Node response pipe allocated (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.2.1`)

R0883 allocates/retains typed anonymous reply pipe with original source bridge
before startup admission/spawn; checks CLOEXEC/nonblock/FIFO/read-write roles.
Two focused native transport/custody controls pass. No raw FD/caller constructor,
stdio route, child/VM/provider or inheritance qualification added. Fixed role
transfer/failed Command custody and Python binding follow; broker still prepares
only. No dependency/schema/product macro changes.
Details: docs/decisions/2026-10-27_original-node-response-pipe-allocation.md.

## 2026-10-27 — Native reply rights and pipe repair (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.3.1`)

R0882 finds hidden inheritable descriptor imports in ordinary/zero-buffer socket
reads on the selected runtime; isolated before/after controls reproduce. Tracked
native probe plus pipe negative control pass, observer exit0 is no safety gate.
No response reader activated. Own original Node reply-pipe allocation/binding/
receipt as P1 before running broker reads; native inheritance qualification also
stays before trusted opt-in. Current socket publisher remains candidate only.
Details: docs/decisions/2026-10-27_reply-rights-native-probe-and-original-pipe-plan.md.

## 2026-10-27 — Original protected source response (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.2`)

R0881 publishes exact admitted response bytes on the original bridge after
Session/capsule cleanup; Node counts stay separate and both failure causes
survive. Native diagnostic reproduces/fixes Darwin SHUT_RDWR after read-half
shutdown leaving writes open; separate directional stop retains all drains.
Six publisher/eight receiver/eight source controls pass after a test mock-binding
correction. Actual source/key/socket and six CLI children, simulated runtime/
issuer/engine; no positive Node/provider/VM claim. Broker receipt is next.
Details: docs/decisions/2026-10-27_original-protected-source-response-publication.md.

## 2026-10-27 — Response-capable original source adoption (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.2.1`)

R0880 adds explicit receive_for_response on the same original startup receiver:
success retains exact capsule/write direction, failure drains all rights and
keeps original causes. Legacy receive/fixed CLI stay unchanged. Eight focused
native controls pass, including sixteen refusal cases in both modes and final
shutdown faults. No Node/key/runtime/provider/VM or response-delivery claim.
Original protected publisher is next; macros unchanged.
Details: docs/decisions/2026-10-27_response-capable-original-source-adoption.md.

## 2026-10-27 — Retain original admitted response body (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.3.1`)

R0879 keeps exact bounded immutable response bytes on CompletedResponse and
returns them only for the original validated request. No lease/stream retained,
new dispatch or tuple change. Eight focused controls pass: post-cleanup bytes,
foreign equal-request refusal, privacy/origin semantics and unknown counts
preserved. Existing Node completion stays sanitized counts only; source delivery
and inference reply follow. No network/VM/native claim. Macros unchanged.
Details: docs/decisions/2026-10-27_retained-original-completed-response-bytes.md.

## 2026-10-27 — Original Node execution grant (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.2`)

R0878 adds no-argument original execution publication after fresh actual Node
admission, held-source/time checks and a once claim before await. Cancellation
closes control and retains original root/child; full-send state is diagnostic.
Original Call/producer binding also requires that original send. Actual Rust→
Python frame and selected two-case Node refusal/custody controls pass. Positive
VM coordination/native stay later; protected reply is next. Macros unchanged.
Details: docs/decisions/2026-10-27_original-node-execution-grant-publication.md.

## 2026-10-27 — Original parent execution grant (`PEER-COLLAB.4.3.2.2.2.4.3.4.4.1`)

R0877 adds one original execution slot before the Call notice on the same parent
reader. Exact Inputs/Event/channel/cut and strict execute_guest scope labels;
consume once, no transferred permit or renewed time. Duplicate/early/malformed
transitions cancel while original resources remain held. Twelve focused controls
pass, including seven existing notice controls. Fresh Node publication is next;
fixed broker still prepares only. No Node/provider/VM/native claim. Macros stable.
Details: docs/decisions/2026-10-27_original-parent-execution-grant-slot.md.

## 2026-10-27 — Original stopped fact retained across await (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.3.1`)

R0876 records only actual stopped per-call evidence with no caller usage/receipt.
Keep owner/frozen intent through storage await/cancel; preserve actual storage
error and prior IO for explicit recovery. FactRecorded may be Unknown, no outer
outcome/root settlement. Selected two-case Node control passes wrong-order/repeat,
same error/hold, no facts/events and child reaping. Positive source/late proof
remains later; actual VM execution/reply dependency is next. Macros stable.
Details: docs/decisions/2026-10-27_retained-original-stopped-call-fact.md.

## 2026-10-27 — Retained original completion/finish (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.3.2`)

R0875 collects original completion and explicitly finishes exact producer in the
retained controller. Keep actual stopped/wait-error owner plus any earlier IO
cause; no lost wait retry, usage/root fact from phase or caller receipt. Selected
two-case Node control passes wrong-order/repeated collection/finish, same error/
hold, empty metadata and child reaping. Positive source/wait-fault/native remains
later4.4; original late-fact/root proof follows. Macro/wire/schema stable.
Details: docs/decisions/2026-10-27_retained-original-completion-and-finish.md.

## 2026-10-27 — Contained grant clock/retained Dispatch (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.3.1`)

R0874 retains actual producer through fresh marker await and derives original
grant cut without caller selectors. Reproduced/fixed two false refusals: sampled
duration double-count and source remaining-payload origin. Three focused clock
controls plus selected two-case Node control pass. No positive source/native
claim. P1 native startup/late grant-consumption clock qualification is explicitly
owned before opt-in; no provider violation established. Macro/wire/schema stable.
Details: docs/decisions/2026-10-27_contained-grant-clock-and-retained-dispatch.md.

## 2026-10-27 — Retained source setup/readiness (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.2`)

R0873 extends original controller through fixed preparation/launch/readiness,
retaining actual input/preparation/process errors and exact producer owner.
Wrong-order/repeated steps preserve custody, no caller selectors or renewed time;
readiness is original data only. Updated selected two-case Node control passes
misordered steps/same error/hold and child reaping after a test-edit setup fix.
Successful source paths remain later4.4; running stages follow. Macros stable.
Details: docs/decisions/2026-10-27_retained-original-source-setup-and-readiness.md.

## 2026-10-27 — Retained source reservation controller (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.2.1`)

R0872 returns an original source controller before async reservation. Preserve
actual input/error/worker custody outside the future; abandoned Reserving is
uncertain and repeated steps report state without retry. Phase data creates no
controller or permission. One selected Node control passes two actual cases,
unpolled/no-added-hold/exact-error recovery and child reaping. Successful/suspended
source reservation remains later4.4; setup/running stages follow. Macros stable.
Details: docs/decisions/2026-10-27_retained-original-source-reservation-controller.md.

## 2026-10-27 — Original guest uncertainty with loans (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.5.1`)

R0871 records bound root uncertainty through the actual guest worker while
pending/producer/cleanup loans remain. One private frozen reason/time survives
reborrow/retry; actual admission closes without report, final usage, refund or
reconstructed local owner. Shared intent preserves the owned late-proof path.
Two selected Node controls pass loan/concurrent replay and rollback/late synthetic
proof; actual source/VM/provider remains later. Wire/SDK/schema/macros stable.
Details: docs/decisions/2026-10-27_original-guest-uncertainty-with-process-loans.md.

## 2026-10-27 — Original exchange source publication (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.5`)

R0870 binds exact Sender to original exchange before publication, exports source
leases between metadata and terminal wait, preserves terminal races and retains
Call/Inputs through caller cleanup. Constructor/local close drains owned scopes
and preserves all errors, without closing borrowed bridge. Ten focused controls
pass, including three actual isolated receiver probes; a peer-loss setup error
was retained/corrected. No actual Node/VM/provider qualification. Producer library
children complete; uncertainty/execution/native remain owned. Wire/macros stable.
Details: docs/decisions/2026-10-27_original-exchange-source-publication.md.

## 2026-10-27 — Fixed original source launch (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.4`)

R0869 consumes original preparation into fixed source launch/control. Allocate
pair before moving pending; retain original worker/call/endpoint/cut and failed
Command stdio. Original extents/live source checks bracket fresh Dispatch;
late completion checks custody without renewing spending time. Focused actual
socket/spawn-error and legacy Node refusal controls pass. Actual positive source
ready/call/VM/provider remains unqualified under4.4; broker publication5 follows.
Wire/SDK/schema/macros stable. Details: docs/decisions/2026-10-27_fixed-original-source-fixture-launch.md.

## 2026-10-27 — Original source preparation frame (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.3.2`)

R0868 encodes strict bounded source preparation from retained input/policy/call/
actual pending hold. Remaining life comes from the same absolute cut; copied
config/frame renews nothing and moves no handles. One selected Rust control passes
actual Python decoding/legacy refusal plus association/cap/whole-wrapper bounds.
Original input stays intact until fixed controller allocation/launch4; actual
positive Node/VM/provider remains later. Wire/SDK/schema/macros stable. Details:
docs/decisions/2026-10-27_original-source-preparation-frame.md.

## 2026-10-27 — Original input fixed source preparation (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.3.1`)

R0867 adds no-argument prepare_fixture on actual GuestProducerInput. It keeps the
whole original input, derives config from retained policy/call and holds fixed
source/private work with one absolute contained cut. Claim before checks/opens;
recovery retains the spent attempt. Two selected library controls and one Node
control (premature/foreign original pending custody, two reaped children) pass.
No positive original call/VM/provider qualification. Frame/control handoff follows;
macro/wire/SDK/schema stable. Details: docs/decisions/2026-10-27_original-input-fixed-source-preparation.md.

## 2026-10-27 — Fixed source producer receipt/cleanup (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.2`)

R0866 adds fixed isolated source producer startup: bounded prepare data and
actual source rights before watcher/exec, paired protected input matching before
key/runtime, original dispatch/response-bound completion loop. Session then source
leases close before completion; parent survives both, borrowed stdio wrapper
detaches. Seven source controls and3legacy+3bridge controls pass, including six
actual CLI refusals and synthetic issuer/runtime/response flow. Closed-peer OS
refusal and invalid-argument cleanup masking reproduced/fixed before signoff.
No actual Node marker/provider/VM qualification. Rust original source preparation
follows; wire/SDK/macros stable. Details: docs/decisions/2026-10-27_fixed-source-producer-receipt-and-cleanup-order.md.

## 2026-10-27 — Source fixture preparation data (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.1`)

R0865 adds strict bounded protocol2 prepare_source_fixture data nesting the
existing fixture configuration and original guest-call labels. Require exact
scope/work agreement and first sequence; reject descriptor/extra fields and
legacy selection. Frozen private-repr data carries no source/dispatch authority.
Two focused controls pass success, schema/bounds/duplicate/scalar/mismatch and
legacy-family refusal. No protected input, channel, query, child or producer is
started. Fixed source receiver/producer startup follows; wire/SDK/macros stable.
Details: docs/decisions/2026-10-27_source-fixture-preparation-data-contract.md.

## 2026-10-27 — Fresh original producer reservation (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.3`)

R0864 adds no-argument reserve_producer_input: original received call/policy/cut,
one private attempt across await, fresh actual Node reservation, existing input
custody after recheck. Drop of an incomplete attempt cancels control; errors
preserve original root and any known pending/endpoint owner without retry/refund
inference. Selected reservation+affected input controls pass 2tests/4Node cases;
actual held maxima unchanged on premature/wrong-family/repeated refusal. First
compile caught borrowed error-source lifetime; expose original inner I/O cause,
same selected checks pass. Positive actual broker call/combined reservation/
producer/uncertainty qualification remains4/4.4. Fixed producer work follows;
wire/SDK/macros stable. Details: docs/decisions/2026-10-27_fresh-original-producer-reservation-and-once-attempt.md.

## 2026-10-27 — Original producer input and pending-call custody (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.2.3`)

R0863 consumes actual PendingHostCall into an opaque input owner with its
original worker loan. Require exact turn pointer, original ready/call and
configured maximum; claim one handoff before checks, move producer endpoint
under a small mutex and retain pending/endpoint in every error owner. No public
FD/command/label constructor or dispatch. Standalone endpoint-once and selected
two-case Node refusal controls pass; two real source children reaped, no facts/
events/added root debit. Existing reservations remain held. Library bridge/input
parents complete within scope; actual successful broker-call handoff/producer
startup/native qualification remain later. Fresh original hold binding follows.
Wire/SDK/macros stable. Details: docs/decisions/2026-10-27_original-producer-input-and-pending-call-custody.md.

## 2026-10-27 — Original Node source bridge and launch family (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.2.2`)

R0862 explicitly holds/launches the fixed source-broker family. Original Node
creates both anonymous endpoints, moves publisher once to fixed stdout, checks
held CLOEXEC flags and retains exact producer endpoint through successful direct
cleanup; errors retain original owner. Existing modes stay separate. Selected
actual Node control passes four cases, including pending-turn loan, one fixed
missing-input child and three family mismatches. No rights received by Node,
producer handoff, positive protected readiness, VM/provider or new budget facts.
Original handoff under loans follows; wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_original-node-source-bridge-and-launch-family.md.

## 2026-10-27 — Fixed source-bridge broker bootstrap (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.2.1`)

R0861 adds an explicit isolated argument-free Python entrypoint requiring a
dedicated anonymous source bridge in stdio1. Reject control aliases, mark bridge
noninheritable before watcher/query startup, retain it through original input
cleanup/watcher join, and detach its borrowed stdio wrapper on every exit.
Prelude/read share earliest preparation cut; old CLI unchanged. Six focused
controls pass including six real CLI children, actual bridge lifetime/alias and
borrowed physical ownership. No call/export/VM/provider or Node bridge wiring;
Node endpoint creation/retention follows. Wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_fixed-source-bridge-broker-bootstrap.md.

## 2026-10-27 — Compare actual producer inputs before key/queries (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.2.2.3`)

R0860 compares all eight actual protected producer source handles with received
original leases, plus strict original call labels and canonical body data. The
explicit paired capsule/offer Session option checks before runtime queries,
again before key access and on later session checks. Default fixture flow stays
unchanged; no permit is returned. Five focused controls pass: equal-byte work/
profile copies and foreign/closed inputs refuse before query/key construction;
positive case reads one synthetic local key after matching and uses simulated
runtimes. Pending-query cleanup retains sources. Capsule library complete within
this scope; original Node bridge/hold/producer entrypoint/native qualification
remain pending. Product wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_actual-producer-input-comparison-before-key-and-queries.md.

## 2026-10-27 — Original-call opened-input publication (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.2.2.2`)

R0859 exports only the exact GuestBrokerCall's eight held source roles. Claim
one export on the original call before checks/I/O, compare original file stamps,
hold call/provider scopes across bounded send, and attach rights only to the
first successful byte write. Refusal shuts down the borrowed dedicated bridge
and retains original sources. Seven focused actual FIFO/file/socket controls pass,
including source/cancel refusal, partial rights, backpressure and original close
coordination. Receiver final-shutdown interruption leak reproduced and fixed by
retaining custody through shutdown. No key/query/VM/provider/Node integration.
Actual producer-input
comparison follows; wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_original-call-opened-input-publication.md.

## 2026-10-27 — Startup-only opened-input capsule receiver (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.2.2.1`)

R0858 adds bounded protocol2 source-lease receipt before Python watcher threads
or exec. Eight fixed roles, original file-version pins, root/volume/private/ACL/
read-only checks and immediate noninheritability; all refusal paths drain rights,
including unexpected later ancillary handles. Single attempt and one contained
cut; close claims every fd before draining/preserving errors. Six actual socket/
file controls pass after normalizing malformed JSON refusal types. No key/query/
VM/provider/Node integration; guarded original sender and actual producer match
follow. Product wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_startup-only-opened-input-capsule-receiver.md.

## 2026-10-27 — Dependent source close custody (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.2.1`)

R0857 reproduces the same released-fd retry in six named dependent owners and
credential-stdin constructor writer cleanup. Claim descriptors/closed state
before native close; VM Images drains both disk slots/stack and retains every
failure. Same fd-reuse bank passes all named cases; added multiple-error control
passes after preserving the group, and four existing pending-image lifetime
controls pass. No key read/query/VM/provider. Capsule implementation remains next;
product wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_dependent-source-close-custody-and-error-draining.md.

## 2026-10-27 — Claim source descriptors before ambiguous close (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.1`)

R0856 reproduces a P1 source-integrity hazard: HeldBytes/Directory leave their fd
stored when native close releases it then reports failure; repeat/context cleanup
can close an unrelated file reusing that number. Claim the fd before native close,
preserve its error and never retry the ambiguous integer. Same actual private-file/
fd-reuse control fails both wrappers before fix and passes after. No key/query/
provider/VM. Native rights/inheritance constraint and owned capsule plan captured;
capsule implementation remains next, no shipped bridge claim. Macros/SDK stable.
Details: docs/decisions/2026-10-27_claim-source-descriptors-before-ambiguous-close.md.

## 2026-10-27 — Guest control under original turn loans (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.1`)

R0855 reproduces mutable-control E0502 while PendingHostCall borrows the original
turn. Shared original endpoint operations, atomic attempt/cancel flags and once-
stored data now permit control/refusal/cancellation through that loan. Shutdown
retains descriptor/source/root; exclusive finish closes/waits after loans end.
One actual Node control and three affected stream controls pass; incorrect Mac
post-shutdown address-as-liveness assertion was diagnosed and replaced with
actual FD identity. No provider/VM/full concurrency claim; exact opened-input/
hold binding follows. Product wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_guest-control-under-original-turn-loans.md.

## 2026-10-27 — Original terminal Node broker notice (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.4.2.3`)

R0854 sends one refused/unknown frame from retained original call/worker custody,
under unchanged work/source checks and contained nonblocking send cut. Errors
close control retaining child/root; local send diagnostics prove no peer receipt,
cleanup, usage or release. Focused actual-stream control passes exact bytes,
expired-before-bytes and real backpressure after correcting blocking-helper reuse;
no timeout weakening. Original body/hold binding follows. No automatic VM/provider
or positive Node/VM exchange claim; product wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_original-terminal-node-broker-notice-publication.md.

## 2026-10-27 — Retained original Node broker-call reception (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.4.2.2`)

R0853 adds one original selected/ready worker receive under retained launched
cut/source/policy, matching original scope/first sequence and storing bounded data.
Any refusal closes control and retains child/root; labels remain inspectable and
prove no body custody, hold/Dispatch or producer permission. One focused actual
anonymous-stream control passes exact bytes/unread tail, size/partial/EOF/root
cut cases; library compiles. No automatic call/VM or positive Node integration
claim. Original terminal notice send follows; product wire/SDK/macros stable.
Details: docs/decisions/2026-10-27_retained-original-node-broker-call-reception.md.

## 2026-10-27 — Original contained guest control clock (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.4.2.1`)

R0852 claims one private launched work cut before spawn, bounded by configured
guest lifetime and original remaining root wall. Startup publication/receive
uses its minimum with the original readiness cut; reads never renew time. One
focused clock invariant control passes exact expiry, root/guest/startup bounds,
once start and invalid inputs; production library compiles. No new child/VM/
provider/native qualification or permission follows. Original call reception is
next; public product wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_original-contained-guest-control-clock.md.

## 2026-10-27 — Explicit fixed Node broker startup (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.4.1`)

R0851 adds explicit held protocol2 source/host-policy startup with original Node,
channel, private environment and direct-child custody. Cross-family launch refuses
before spawn; once readiness requires the exact selected family/original scope.
The fixed isolated broker main still performs preparation only. One selected Node
control passes six cases; six Python controls pass including actual CLI refusal.
Original root remains held after errors/cleanup, with no hold/Dispatch/refund or
VM/provider/default execution. Actual call receiving/body/producer binding follows;
public product wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_explicit-fixed-node-broker-startup.md.

## 2026-10-27 — Retained original guest call exchange (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.3.1`)

R0850 composes the exact original inputs/parent into a prepared owner returned
before publication. One run arms, publishes and takes a matching terminal notice
under the original cut; notices and errors retain original call/input descriptors
until explicit caller cleanup. Five focused socket/FIFO/file/thread controls pass,
including post-send cancellation/notice ordering and peer/source/foreign refusal.
No automatic retry, producer cleanup or budget fact follows; current preparation
never starts an exchange or VM. Successful response4 and explicit Node startup
remain separate. Public wire/SDK/macros unchanged. Details:
docs/decisions/2026-10-27_retained-original-guest-call-exchange.md.

## 2026-10-27 — Original parent and terminal call notice slot (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.2.1`)

R0849 retains original parent channel/cut/Event and one exact before-publication
Call slot. Sole bounded reader validates notice labels, cancels conservatively
and allows one data take with no resource/hold release or retry/success advance.
Seven actual socket/FIFO/file/thread controls pass after reproduced cancelled-
reader linger fix; every reader joined. V2 preparation remains unarmed, v1/fixture
parent unchanged. No VM/Node/provider/native claim. Composed lifetime follows;
public wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_original-parent-and-terminal-call-notice-slot.md.

## 2026-10-27 — Bounded guest call notice data (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.3.1`)

R0848 adds bounded Rust protocol2 refused/unknown notice encoding and strict
immutable Python parsing/original call-label comparison. Data inspection works
after closure; no channel receive, slot/resource release, cleanup or budget facts
from dispositions. Three Python controls and one selected Rust test pass both
actual isolated Python frame decodes/exact child cleanup and hostile boundaries.
No actual Node/VM/provider/native claim; serial owner follows. Current worker/
public product wire/SDK/macros unchanged. Details:
docs/decisions/2026-10-27_bounded-guest-call-notice-data.md.

## 2026-10-27 — Original bounded guest call publication (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.2.3`)

R0847 binds optional borrowed original control during preparation and adds one
attempted Call publication with no caller FD. Original source/cancel/privacy/
nonblocking guards and fixed send cut stay within root time; partial/failure
closes bound channel, retains call/input scopes and never resets/retries. Five
focused actual socket/FIFO/file controls pass exact send/once/source/partial/
backpressure cases. No Node acceptance/hold/Dispatch or producer proof; current
preparation loop never publishes. Serial exchange follows; macros/SDK stable.
Details: docs/decisions/2026-10-27_original-bounded-guest-call-publication.md.
Blocking hook recurrence also repairs first SCRIPT-CONTROLS diagnostic loss:
retain full first checker/module native output/status, no diagnostic rerun;
polarity controls and actual staged gate pass. Original lost cause remains unknown
under existing P1; no timeout/test weakening. Details:
docs/decisions/2026-10-27_first-script-control-failure-retention.md.


## 2026-10-27 — Original guest broker call input custody (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.2.2`)

R0846 consumes original FIFO input into held typed canonical request/private CA
copy under exact parent Event/cut, host canonical caps before call work and
original source guards. Readonly/noncopy owner closes only its own descriptors,
retaining parent/files; no nested broker/session locks. Five focused actual FIFO/
file controls pass including early refusal, replacement and cancellation during
copy. No key/query/provider/channel send/Node hold or producer proof. Original
private publication follows; public wire/SDK/macros stable. Details:
docs/decisions/2026-10-27_original-guest-broker-call-input-custody.md.

## 2026-10-27 — Original session lock protects broker metadata (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.2.1`)

R0845 reproduces original guest source/work/FIFO/image FD release during broker
metadata inspection: outer broker lock cannot serialize independent Session
close. Use original session state lock, separate broker/session acquisition and
final outer closed check. Same gated actual-file/thread control fails before fix
and passes after; threads/FDs consumed. No VM/provider/Node/native/full-bank claim.
DBIQNP semantic introspection proposal reaffirmed/durably captured without pivot
or implementation. Public wire/SDK/macros stable; staged-call owner follows.
Details: docs/decisions/2026-10-27_original-session-lock-protects-broker-metadata.md.

## 2026-10-26 — Original broker readiness and parent cancellation (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.3.1`)

R0844 adds internal protocol2 bounded offer/readiness under original cut starting
before first read. Protected inputs retain sole unarmed parent cancellation;
EOF/expiry/extra input closes scopes, joins watcher then closes channel. Five
focused actual socket/small-file/thread controls pass including partial frames,
blocked preparation and no clock renewal. No VM/provider/staged call/grant or
new CLI/default route; protocol1 unchanged. Original staged-call custody follows.
Public wire/SDK/macros stable. Details:
docs/decisions/2026-10-26_original-broker-readiness-and-parent-cancellation.md.

## 2026-10-26 — Original protected guest broker inputs (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.2`)

R0843 composes protected fixture provider profile/original private CA before
original GuestSession/reader under original cut/cancel. Readonly/noncopy owner
forwards pending cleanup while all scopes stay held; constructor drains late
registrations after close callback. Five focused small-file/FIFO/injected-child
controls pass with missing key/no runtime query, source/expiry/cancel and early
nonfixture/badCA refusal. Raw frame cap stays distinct from canonical request
maxima. No actual VM/provider/Node grant; protocol2 readiness follows, protocol1
worker unchanged. Details: docs/decisions/2026-10-26_original-protected-guest-broker-inputs.md.

## 2026-10-26 — Explicit versioned guest broker preparation data (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.3.1`)

R0842 encodes bounded protocol2 broker preparation from original Rust guest
scope/config and host provider policy/operator CA path. Strict Python nested
immutable parser reuses old guest rules; one-call finite maxima/lifetimes/paths
are bounded. Three Python controls and one original Node cross-language control
pass: exact Rust→isolated Python decode/reap, legacy refusal and unchanged v1/
root/no-event assertions. No profile/CA/key open, VM/provider/grant or current
launcher change. Protected input owner follows; public wire/SDK/macros stable.
Details: docs/decisions/2026-10-26_explicit-versioned-guest-broker-preparation-data.md.

## 2026-10-26 — Host policy matched guest call decoding (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.2`)

R0841 adds strict Rust protocol2 call decoding against expected labels and
host-selected request/output maxima. Private wire serde denies malformed/extra/
duplicate/missing/type/path/digest/range data; returned immutable labels have
private Debug/readonly getters/Clone data. One selected Rust parser control passes
with no warnings. No work/channel/hold/Dispatch/source authority or schema
expansion from larger maxima. Original broker/channel binding follows; existing
protocol1/public wire/SDK/macros stable. Details:
docs/decisions/2026-10-26_host-policy-matched-guest-call-decoding.md.

## 2026-10-26 — Original staged guest call metadata (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.1`)

R0840 adds strict bounded immutable protocol2 guest_call labels and original
staged request frame encoding with before/after source/cut/cancel checks. Work,
canonical extent/output cap/hash derive from held input; no body/key/selectors,
channel send/once/hold/grant or authority from labels/digest. Four focused actual
file/data controls pass with no key/runtime, including encoding-time cancel/
replacement refusal. Protocol1 remains preparation-only; Rust decoder/original
channel/Node producer binding follows. Public wire/SDK/schema/macros stable.
Details: docs/decisions/2026-10-26_original-staged-guest-call-metadata.md.

## 2026-10-26 — Host-selected guest call policy data (`PEER-COLLAB.4.3.2.2.2.4.3.4.3.1`)

R0839 adds immutable provider-profile/fixture-port/one-call maxima/lifetime data,
separate from VM configuration. Existing canonical paths and finite budget type
are reused; positive bounds and lifetime within call wall are required. No
file/key/process/hold/Dispatch or copied policy authority. Focused Node library
cargo check passes; runtime/native integration remains later. Split broker
owners retain private request, original hold, protected producer/completion and
uncertainty. Protocol1/SDK/public wire/schema/macros/commands unchanged. Details:
docs/decisions/2026-10-26_host-selected-guest-call-policy-data.md.

## 2026-10-26 — Original guest FIFO reader ownership (`PEER-COLLAB.4.3.2.2.2.4.3.4.2.2`)

R0838 binds one pre-execution FIFO reader to exact GuestSession/source/cut/cancel,
owns a private nonblocking duplicate and serializes framed reads/close. Partial/
refusal poisons; recursion refuses before consuming another frame. Session state
claims coordinate factory/execution/close; original pending VM cleanup keeps
inputs before reader close, no callback masks it. Eight focused actual FIFO/
thread/small-file controls pass after reproduced recursive callback fix. No VM/
provider/Node grant or usage from bytes. Per-call Node broker binding follows;
public wire/schema/SDK/macros/commands unchanged. Details:
docs/decisions/2026-10-26_original-guest-FIFO-reader-ownership.md.

## 2026-10-26 — Explicit original live guest input inspection (`PEER-COLLAB.4.3.2.2.2.4.3.4.2.1`)

R0837 adds live input inspection for future FIFO use: original immutable sources
stay protected; mutable disk contents/timestamps may change while two held live
FD identities and fixed size/private-file guards must match. Initial/post-run
snapshot checks remain unchanged; Session selects live only after original
execution consumption. Four actual small-file/injected-producer controls pass,
including between-fstat utime, preserved strict checks and foreign/resize/source
replacement refusals. No actual VM/FIFO/Node grant/provider qualification.
Original FIFO lifetime follows; macros/SDK/public wire/schema/commands stable.
Details: docs/decisions/2026-10-26_explicit-original-live-guest-input-inspection.md.

## 2026-10-26 — Protected canonical guest request staging (`PEER-COLLAB.4.3.2.2.2.4.3.4.1`)

R0836 stages guest input through the existing exact protected profile/model/
schema validator before fresh exclusive private call work/canonical request.json.
Original held body/work remain checked; noncopy readonly owner closes only its
own FDs and retains files/caller profile. Four actual-file controls pass with no
credential file/key opens/runtime calls, plus no-attempt malformed/expired/cancel,
collision preservation and same-byte replacement refusal. No FIFO-origin/Node
permit/transport inferred; original FIFO lifetime and per-call broker follow.
Public wire/schema/SDK/macros/commands unchanged. Details:
docs/decisions/2026-10-26_protected-canonical-guest-request-staging.md.

## 2026-10-26 — Fixed guest child and private environment custody (`PEER-COLLAB.4.3.2.2.2.4.3.3.3.2.2`)

R0835 launches only original fixed guest preparation with fresh admission,
exclusive local700 HOME/TMP/cwd and held original source/program/control/work.
Exact child stays owned through EOF/direct wait; failure retains owner, no PID
signal/detached reaper/refund. Stopped custody returns exact ActiveHostTurn.
Two actual Node controls pass fixed Python missing-profile refusal/reap/private
mode/volume, expired/closed no-child, retained root/unknown recovery/no event or
terminal. No VM/model; positive protected-session/native remains later. Scoped
bootstrap/process implementation closes; original per-call broker follows.
Public wire/schema/SDK/macros/commands unchanged. Details:
docs/decisions/2026-10-26_fixed-guest-child-and-private-environment-custody.md.

## 2026-10-26 — Complete generated startup index link (`PEER-COLLAB.4.3.2.2.2.4.3.3.3.2.1`)

DOC0312 commits the generated Epoch link to the new guest startup-admission
section omitted from R0834 staging. It was already generated and in the built
book. Same leaf closes the omission before next selection; no runtime/code
change or repeated Rust check. Current qualification/macros remain unchanged.

## 2026-10-26 — Fresh original guest startup admission (`PEER-COLLAB.4.3.2.2.2.4.3.3.3.2.1`)

R0834 checks exact original Node Schedulable/fresh canonical scope admission,
with original source/program/remaining-wall before/after. The short transaction
writes no logical row/hold/marker/event, and mints no reusable launch permit.
One focused Node/SQLite/local/stub control passes initial success then closed/
revoked refusal with metadata still valid, retained root/no terminal/event.
No child/VM/usage granted; actual launcher calls at its own boundary. Protected
private environment/exact child custody follows; public wire/schema/SDK/macros/
commands unchanged. Details:
docs/decisions/2026-10-26_fresh-original-guest-startup-admission.md.

## 2026-10-26 — Bound guest lifecycle data codec (`PEER-COLLAB.4.3.2.2.2.4.3.3.3.1`)

R0833 encodes original PreparedHostGuest scope/config into bounded prepare_guest
frames and strictly decodes guest_ready payloads matching original scope. Private
immutable ready labels/source/program/wall checks grant no channel-origin,
consumption or execution authority. One selected original Node control passes
exact frame/schema and malformed/duplicate/foreign/type/selector/size refusals,
retained custody/root/unknown recovery, no warnings. Actual fixed child/transport/
cleanup custody follows; public wire/schema/SDK/macros/commands unchanged.
Details: docs/decisions/2026-10-26_bound-guest-lifecycle-data-codec.md.

## 2026-10-26 — Protected guest bootstrap readiness (`PEER-COLLAB.4.3.2.2.2.4.3.3.2`)

R0832 composes real GuestSession/readiness with one private worker lifetime that
starts before parsing. Original unarmed parent watcher cancels on EOF/deadline/
any extra input, remains held through session cleanup, then joins/closes channel.
Fixed isolated CLI exposes coarse refusals; no execution grant accepted. Six
focused small-resource/socket/thread/CLI controls pass with synthetic runtime
qualification; no actual VM/model or positive Node worker claim. Fixed Node
process custody follows, broker/native gates stay separate. Macro/SDK/wire/schema/
normal commands unchanged. Details:
docs/decisions/2026-10-26_protected-guest-bootstrap-readiness.md.

The entries before those above were rotated into reachable Git history at the
**fifty-first rotation** (`SIGNOFF-REPAIR.11.4.1.6`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show 4fe2baf55193bbfaa56f7e097be0bf7d11debc3c:LIVE_STATUS.md
```

That snapshot is 53700 bytes and 767 lines, and contains 63 dated
entries; its Git blob is `e98ae8214ce65916811eebf56fbdc2f97e89f69e` and its SHA-256 is
`603c757aa4f0783fa5c4567e6ac2b523107e66c5c0bdcc93e1cb8986aa31e191`. It carries the fiftieth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **11 record(s) rotated out, 53 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
