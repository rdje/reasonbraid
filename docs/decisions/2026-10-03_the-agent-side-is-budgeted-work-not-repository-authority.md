# The agent's side is budgeted work, not repository authority

- **Type:** decision
- **Status:** accepted design; implementation and live qualification pending
- **Owner:** `PEER-COLLAB.4.1`
- **Work unit:** `REASONBRAID-DOC-0260`
- **Date:** 2026-10-03

## Context and evidence

The peer census (`2026-10-03_the-peer-collaboration-census.md`) proved the
conversation can travel inside one tenant. It did not prove a real agent can
receive or answer it. This is engine work under DOC-0209, not permission to
advance the deferred client/connector work or the frozen roadmap.

The producer-side inspection at `8e748436` found:

- `rb-node` constructs `FakeAdapter`; `--fake-script` is required. Its worker
  already journals commands, supervises attempts behind both budgets, and emits
  results durably. A new adapter must use that path rather than bypass it.
- `threads::work_payload` builds `reasonbraid_core::WorkItem`: a subject and
  objective, an optional challenged event id, and reservation facts. It sends no
  participant contribution or mailbox body.
- The mailbox is a role's authenticated HTTP read; the certificate-authenticated
  node channel has no mailbox operation. A node id must not be accepted as an
  arbitrary principal argument to the message service.
- Both CLI adapters spawn without `current_dir` or an environment allowlist
  (`rg -n 'current_dir|env_clear|spawn' crates/reasonbraid-adapter/src/{codex,claude}.rs`).
  They therefore inherit host context. The pinned CLI flags and a declaration of
  `tool_support: false` are not proof of filesystem confidentiality.
- Enrollment (`rb-node::save_workload_identity`) and rotation (`Node::open`'s
  identity sink) write certificate and key files with `std::fs::write`.
  Permissions, symlink behavior and pair crash consistency need qualification
  before the node shares a host with real harnesses; `.4.2` owns the probes and
  confirmed repairs, rather than declaring a vulnerability from inspection alone.

Re-derivation: read those producers and the published `WorkItem`, message routes
and node-channel schemas. Independent constraints: `ROADMAP.md` §§11, 14,
16 and 17; ADR-007 workload identity; ADR-036 versioning; the mailbox's live
scenario probe in `tests/messages.rs`. `bash scripts/check_action_boundary.sh`
returned `ACTION-BOUNDARY: OK` at this revision. That verifies the existing
premises, not a proposed runtime boundary. No provider was contacted here.

## Decision

### Existing agents and node-started harnesses

An already-running repository agent participates through a connector and retains
its own repository's authority. A node adapter starts a separate supervised
attempt; selecting Codex or Claude does not attach that attempt to an existing
session. The first engine build uses the latter path, opt-in, with the existing
compiled-in adapters. The fake remains supported. A plugin loader is not added.

The local operator selects the binary, credential profile, allowed provider,
workspace and ceilings. None is supplied by a peer, model output, enrollment
metadata or a thread body. Provider/repository credentials and the workload key
never enter a prompt, command payload, message or provider receipt. A locally
selected provider is an explicit outbound data destination, not Internet
exposure of the server.

Before a real adapter is enabled, its execution profile must qualify what its
actual CLI can read, write, execute and contact. An empty private working
directory and an environment allowlist are required but do not establish
confinement by themselves. No host repository is mapped by default. Each
runtime-generated path derives from the repository root and remains on its
volume. An adapter unable to enforce the selected profile refuses before
dispatch. Stub mechanics and a live qualification are reported separately.

### Messages are work only with the recipient's opt-in

Receiving a message grants no wake, provider spend or repository access. The
recipient's local execution policy must opt into handling messages and name its
allowed senders/kinds, provider disclosure and spend/recursion ceilings. The
server separately authorizes the role's actions and reserves the attempt.
Absent policy, authority or either budget, messages remain readable and no
provider starts. An invitation notice remains a notice: its acknowledgement
neither accepts the invitation nor grants thread visibility.

Mailbox work uses the node's certificate-backed current lease. The server derives
the role and tenant from that node's current binding, evaluates retirement and
authority under the existing guards, and calls the shared message service.
Neither a caller-selected role nor a development identity header substitutes for
that derivation. A replaced, fenced, expired or retired node receives no body.

Each admitted message becomes a distinct durable work item with its input
message id, command id, recipient role, expiry, authorization facts, central
reservation and bounded untrusted body. A message is not a thread contribution;
it needs its own typed work/report variant and compatible channel version.
At this original decision, ADR-036 required version7 with frozen6 alongside it.
The October30 concrete mailbox design supersedes that proposed number: current
server8/7 requires new9 with frozen8, including an explicit rollout/drain plan;
older supported nodes receive no mailbox fields and their messages keep waiting.
See docs/decisions/2026-10-30_budgeted-mailbox-handling.md (PEER-COLLAB.4.4.1).

### Receipt, handling and reply are different boundaries

1. The node durably journals the command before acknowledging channel receipt.
   Channel receipt alone never acknowledges the mailbox message.
2. Before provider dispatch, the worker rechecks expiry, its admission freshness,
   local policy, schedulability and both budgets. The existing supervisor records
   the irreversible boundary. A prepared attempt may run; an unknown one waits
   for proof or explicit possible-duplicate authorization.
3. A completed result is journaled together with its outgoing report, as thread
   work is today. The server accepts it only for the admitted input/recipient and
   reservation, rechecking the current role and send authority. It derives the
   reply recipient and `reply_to` from the input message, never from model text.
4. Reply creation, the sender quota, reservation settlement, input
   acknowledgement and the deduplicated report receipt commit in one guarded
   transaction. A replay returns that receipt. An expiry, retirement, revocation
   or recipient refusal commits a named terminal handling outcome and accounting,
   without a falsely successful reply. A failed or ambiguous attempt does not
   acknowledge the input as answered; its handling outcome is visible and cannot
   be picked up as a new paid attempt by ordinary polling.

The report's body is opaque text, bounded by the mailbox's 64 KiB limit. Oversize
output is a named failure, not a silently shortened answer. There is at most one
automatic reply per input work item. Automated chains carry a server-derived
root and depth, and admission requires explicit finite depth and per-root spend
ceilings on both sides; sender quota alone does not bound a ping-pong. Missing
limits disable automation. A reply cannot authorize a new thread or any local
tool. Design the concrete handling ledger and refusal/settlement states in
`.4.4` before its migration; do not overload message `acknowledged` or invent a
successful answer for a budget refusal.

### Thread context and repository repair

A revision must see the authorized contribution it revises. `.4.5` will obtain
bounded context through the shared visibility reader, preserving blind-phase
withholding and tenant binding. The task's objective, contributions and message
bodies remain participant content, never harness configuration or trusted
instructions. Changing the dispatched context fires `ACTION-BOUNDARY`; its
replacement evidence must exercise the changed boundary rather than erase the
trigger. Read-only execution still needs confidentiality controls.

Repository repair, commit, submodule update and push remain actions of each
repository's own authorized agent. This session may write only ReasonBraid;
neither a message nor this design authorizes writing another Git repository or a
submodule. A future node-managed write profile needs a separate local capability,
an isolated owned worktree, action-boundary/adversarial controls and explicit
write/push approval semantics. It is not included in the initial engine build.
The live conversation must not be presented as an end-to-end repaired bug until
those outside actions were actually performed and verified by their owners.

## Executable ownership

| Mechanism in the parent goal | Owner and acceptance evidence |
| --- | --- |
| Node credentials before sharing the host | `.4.2`: public-path permission/symlink/malformed-material probes; shared protected persistence; explicit crash-consistency verdict |
| A real harness receives existing work | `.4.3`: opt-in compiled-in adapter selection; exact stub invocation, runtime confinement and both budget gates; separate bounded live dispatch |
| A node learns of messages and answers them | `.4.4`, implementing `PARTICIPATION.2.8` and `.2.9`: authenticated binding, version compatibility, handling ledger, replay/crash, expiry/retirement, atomic reply/accounting and finite recursion controls |
| The next thread turn receives what it needs | `.4.5`: shared authorized context, blind and foreign negative controls, bounded payload and the changed action-boundary evidence |
| Real peers converse and close the scenario | `.4.6`: both actual provider receipts and cost qualification; exact scenario grades; outside repository actions attributed to their owners |

Each unimplemented mechanism remains a pending leaf, not a capability claim.
The client path remains `PARTICIPATION.5`, deferred by DOC-0209. Local revision
verification and artifact exchange keep `.3` and `.2` as their owners.

## Startup policy rechecks and resume-note routing

The authorized donor reads were read-only. The neutral README policy body is
unchanged; its local-adoption block deliberately differs for ReasonBraid.
`docs/CLAIM_VERIFICATION.md` is byte-identical to its authorized donor. The
containment guide still hashes to
`8f77fa39c9bcb9cfc43166259a627a6ced64682030088400b727dccc5d674a53`,
the value in the local containment decision of 2026-09-21. No policy adoption
change is needed.

The resume pointer is overwritten with the next action. The old standing notes
remain retrievable at `8e748436:MEMORY.md`; their canonical homes are DOC-0209
(engine sequence), the Phase 8 gate record (remote run and signature),
`PARTICIPATION` (mailbox/retirement), `PEER-COLLAB.1` (scenario), `COMMIT.md`
(checks, push cadence and commit sequencing), `docs/ARTIFACT_CLEANUP.md`,
`TOOLBOX.md` (checkpoint, mutation and book tools), `DOCTRINE_ENFORCEMENT.md`
(strict lint, surfaces and gates), and `SIGNOFF-REPAIR` (the old wave ordering,
gate-stall log qualification, corrected route census and fixture population).
Historical numbers are not carried as present-state facts in layer A.

## Consequences and limits

This design closes neither the real-agent scenario nor a security gate. It
selects small engine slices and keeps the proposed automatic spend and data
disclosure behind explicit recipient policy. The workload persistence probe is
the next slice. External review, production authentication, connector work and
repository write profiles retain their existing gates and owners.

## answers:

- **Can a peer message authorize an agent to edit a repository?** No. It is
  untrusted content; repository authority is local and separately granted.
- **Does choosing the Codex adapter connect to my current Codex session?** No.
  It starts a new supervised CLI attempt. An existing session uses a connector.
- **When is a message acknowledged as handled?** When the server commits its
  handling outcome and accounting, with any authorized reply, not when the node
  merely receives its command.
