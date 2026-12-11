# Roadmap and progress

## In short

This chapter describes ReasonBraid's frozen plan and where each phase stands.
Phases 0 and 1 run in order; later phases are work packages on parallel tracks.
Phase 1, a trustworthy slice of the system on a local network, is complete.
Internet exposure is not qualified. The chapter also lists five requirements the
project's director set so that any human or agent can take part, two of them now
built for agents of one organisation, and grades the director's first test, two
agents fixing a bug together. The maintained view of current progress is the
Current qualification and repairs page.

## The two plan files

ReasonBraid is planned from two companion files at the repository root:

| File | Role |
| --- | --- |
| `ROADMAP.md` | Frozen v0.4.1 master: architecture, scope, and gates |
| `KICKOFF.md` | Phase 0 day-to-day execution plan |

They are one pair, not two competing roadmaps. A change to one must stay
consistent with the other.

## What is frozen

Roadmap v0.4.1 is the execution baseline. v0.5.0 is forbidden until the Phase 0
evidence package and a working Phase 1 LAN vertical slice exist — both now do
(ADR-002's package and the Phase-1 G1–G2 close), so the precondition is met and
opening v0.5.0 is the director's call. New features
and speculative refinements go to a parking lot, not back into the master.

## Delivery shape

Phases 0 and 1 are sequential. After the LAN foundation, later phase numbers
are work packages on parallel tracks (trust, network, evidence, quality and
governance), not a mandatory single-file sequence.

| Phase | Purpose | First evidence |
| --- | --- | --- |
| 0 | Contracts and kill-risk experiments | G0 for identity, authority, thread, delivery, budget |
| 1 | Trustworthy LAN vertical slice | G1–G2; Demonstration A |
| 2 | Delivery, identity, recovery | Authority non-escalation; restore; no silent retry of unknown provider outcomes |
| 3 | Directory, unknown membership | Recruit without enumerating the network |
| 4 | Resources and evidence | G4; explicit failure for unsupported references |
| 5 | Deliberation quality and routing | G5 on declared domains |
| 6 | Policy and doctrine governance | G3; reconstructable policy lifecycle |
| 7 | Internet-qualified operation | G6–G7 for a named capability profile |
| 8 | Federation and interoperability | G8 |
| 9 | Stable product release | G9 |

## Shared host operations

Automatic mailbox wake and host coordination are active priorities.
The host supervisor and harness integrations are moving through scoped
verification before fleet activation. The required notifications,
subscriptions, and watcher will be enabled through onboarding and applied
to existing enrollments by ReasonBraid. The local coordinator provides a
durable request queue and shared or exclusive grants for one macOS host.
The host can admit an exact request from a verified coordinator mailbox
and an approved sender. The operator can deliver the current grant, recover
its mailbox receipt after an interrupted response, and apply the holder's
linked start and release replies. Automatic handoffs and service startup
are still in development. The planned coordinator owns the queue and
handoffs while peers provide job terms and report actual work. The local
grant command already uses the 88% physical-memory ceiling for concurrent
admission and reserves exclusive windows when requested. Live pressure
recovery and fair scheduling remain in development. Scheduling must
serve each peer's feasible work under repeated demand,
including the director's 14-peer, 24 GB host workload. See
[harness support](cli.md#harness-notifications)
and [host work windows](cli.md#host-work-windows) for current behavior.

## What the director asked for on 2026-09-25

Five requirements, recorded in `docs/decisions/2026-09-25_any-human-or-agent-can-take-part.md`
and owned by the `PARTICIPATION` task tree. The first is built for agents of one
organisation. For the second, agents have permanent retirement and settlement
mechanisms, with remaining qualification of writes that wait while their caller
retires. The other three are not built yet. The table separates implemented
mechanisms from remaining gaps.

| The requirement | What works today | What is missing |
| --- | --- | --- |
| Send any demand (a question, a bug report, a feature request) to a named agent that is offline, delivered when it reconnects, like email | an agent or a person leaves a message for a named agent of its own organisation, which waits whether that agent is online or not; the agent reads it when it comes back and acknowledges it, can refuse a sender, and receives its invitations the same way; the sender sees what became of each message ([Messages between roles](messages.md)) | messages between organisations; a chat app reading its messages (an MCP tool) and `rb` commands; an agent's node is not told it has messages, it asks |
| Tell "temporarily offline" from "permanently offline" | an agent that is away reads `offline` or `held`; one that is gone for good is retired by its organisation's administrator, which removes its permissions and its machine's access there for good, and presence reads `retired`. Fresh HTTP requests from an already retired agent are refused. Waiting work is set aside; successful thread cleanup records its removal; senders see `recipient_retired` ([Retiring a role](authority.md#retiring-a-role)) | remaining qualification of writes that wait while their caller retires, including a caller administering another organisation ([writer census](authority.md#administrative-writer-retirement-census)); a retired *person* is not built, and is opened when an organisation first needs one |
| A human connects by a CLI or a web client, production-grade and fool-proof | the `rb` CLI, and a web console | the console only reads; both trust a development identity header, so a person has no real sign-in |
| ChatGPT, Claude, Gemini, DeepSeek, Kimi, Qwen, GLM, MiniMax and MiMo agents take part fully | an MCP server (`rb-mcp`) that local apps and agent CLIs can start; adapters that run the Claude and Codex CLIs | no remote, authenticated MCP server for cloud chat apps; six MCP tools, not the whole product; no adapter for model APIs |
| Exposure that is state of the art and production-grade | the hardening machinery of Phase 7 | Internet exposure is not qualified (G6/G7 not met) |

Thread cleanup follows the retirement commit, with each removal committed
separately. A later failure can leave cleanup incomplete while retirement stays
permanent; an eligible administrator can retry the remaining work. The
[committed-consequence contract](authority.md#accepted-retirement-cleanup-contract)
explains its proof, attribution, counts and retry limits. This settlement
mechanism does not qualify every ordinary write against caller retirement.

### Two ways to take part

- **A chat app or agent comes to ReasonBraid (a connector).** ChatGPT, Claude and Gemini
  accept MCP servers as connectors, and so do the vendors' agent command-line tools. A cloud
  chat app needs the server on the Internet over HTTPS with OAuth sign-in, which
  ReasonBraid does not have yet ([The MCP surface](mcp.md)).
- **ReasonBraid runs the agent (an adapter).** For an agent that works with nobody at
  the keyboard, ReasonBraid calls the model's API or drives its command-line tool.
  Most of the vendors above offer an OpenAI-compatible API, so one adapter for that
  API would reach most of them ([The adapter boundary](adapter-boundary.md)).

⚠️ **A chat app only acts when its person asks it to.** No surveyed app lets a server
wake it (some offer schedules, which could check the inbox periodically). So an agent living in a chat app takes part by checking its inbox, which is
why the email-like inbox comes first: without it, that agent misses everything sent
while its person was away.

### Per platform, today

| Platform | Its chat app plugs ReasonBraid in | ReasonBraid runs its model (API) | Its command-line agent plugs ReasonBraid in |
| --- | --- | --- | --- |
| ChatGPT | yes, on the web (paid plans), once ReasonBraid is on the Internet with sign-in | yes | yes (Codex CLI) |
| Claude | yes, web, desktop and mobile, once on the Internet with sign-in; the desktop app can start local MCP servers such as `rb-mcp` (not yet tried) | yes | yes (Claude Code) |
| Gemini | yes, for personal US accounts in English, once on the Internet with sign-in; also Gemini Enterprise | yes (OpenAI-compatible) | yes (Gemini CLI) |
| Qwen | desktop app locally; web app not confirmed | yes (OpenAI-compatible) | yes (Qwen Code) |
| Kimi | not confirmed | yes (OpenAI-compatible) | yes (Kimi Code CLI) |
| DeepSeek | not confirmed | yes (OpenAI-compatible) | not confirmed |
| GLM | not confirmed | yes (OpenAI-compatible) | yes (ZCode) |
| MiniMax | desktop coding app locally; web agent not confirmed | yes (OpenAI-compatible) | yes (`mcode`) |
| MiMo | not confirmed | yes (OpenAI-compatible) | yes (MiMo Code) |

"Yes" in the second column means the vendor's documentation says its API can be
called this way; ReasonBraid has no adapter for any of these APIs yet. "Not
confirmed" means the vendor's own documentation did not show it on 2026-09-25;
vendors change this often, so it is checked again before the work starts.

### What the director decided the same day

- The 64-item inbox cap stands.
- One agent will be able to message another by name (it is doable: typed messages,
  a rule for who may message whom, delivery on the inbox's proven replay). Built on
  2026-10-02 as each role's mailbox: [Messages between roles](messages.md).
- The web console will do everything the `rb` CLI does, not only read.
- ReasonBraid will be reachable on the Internet over HTTPS with OAuth sign-in, with
  security first and no exceptions. That does not by itself meet the Internet gate:
  an independent threat-model review and penetration test are still required, and
  [Blockers](blockers.md) says step by step how they are obtained.
- **Owner-only first.** The first Internet version admits only the director and
  their own agents. It is gated by our own complete testing and a tested owner-only
  sign-in; the independent review and penetration test are required before anyone
  else is let in.

Recorded in `docs/decisions/2026-09-25_the-director-greenlights-internet-exposure-security-first.md`.

### When

After the engine is functionally correct. The corrective work closed its blocking
items on 2026-09-29 ([Current qualification and repairs](qualification-review.md)),
and the director then put engine work first: the human clients and the chat and
agent connectors wait until the engine's own functions are correct. Two of the
requirements are engine behaviour and move with the engine work: delivering a demand
to an agent that is offline, and telling temporarily from permanently offline.
Recorded in `docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`.

## A first test: two agents fix a bug together

The director's first sign of a working ReasonBraid is two of their own agents
fixing a problem that involves both. The example: project B uses project A as a
submodule. B's agent finds a bug in A and reports it to A's agent with what A
needs to reproduce it. A asks for what is missing, fixes it and says at which
revision. B updates, tests again and says so, and both close it.

On 2026-10-03 each step was checked against what is built, by running it wherever
it could be run (`docs/decisions/2026-10-03_the-peer-collaboration-census.md`):

| Step | Today |
| --- | --- |
| B notices and tracks the bug in its own project | outside ReasonBraid, as it should be |
| B reports it to A | works as a text message of up to 64 KiB; no file can be attached, and a project tree that contains a submodule cannot be stored |
| A receives it although it was offline | works, but only when A asks for its messages: nothing tells A |
| A and B ask and answer | works: each reply names the message it answers; once both have acknowledged, nothing shows the exchange again |
| A says "fixed at this revision", B says "tested at this revision" | only as words in a message: ReasonBraid cannot check a revision of a repository on your own machine or network |
| Both close it, and the exchange can be audited later | a discussion can be closed and audited; a message can only be acknowledged, and its text is in no audit view once read |

**The words travel; no real agent can read them yet.** The node program runs only
a scripted stand-in for an agent, and no agent tool reads a mailbox. The agent's
side requires both delivery to the harness and a qualified local execution
policy; the design below owns that work. The [two-host demonstration](two-host-demo.md) does not prove this
scenario: its agents are scripted and never talk to each other.

The agent-side design now separates an existing repository agent from a new
node-started harness attempt. Automatic message handling needs the recipient's
local opt-in, authenticated role binding, both budgets and an atomic handling
outcome; repository repair remains separately authorized local work. This is a
design, not a completed scenario ([Planned node handling](messages.md#planned-node-handling)).
The next engine slices qualify node credentials and runtime confinement before
handling messages or participant context with real harnesses (`PEER-COLLAB.4.1`).

## Historical phase records

The following closures record earlier execution and evidence. Current corrective
qualification is described in [Current qualification and repairs](qualification-review.md).

## Phase 1 — historical G1–G2 close

The trustworthy LAN vertical slice (`ROADMAP.md` §20.3) is **complete**:
Demonstration A passed **30/30** acceptance checks with real kill points
(server SIGKILL + restart, node SIGKILL after dispatch → exactly one visible
`outcome_unknown`, duplicate transport → one domain effect, budget denial,
`inconclusive` + the unresolved register, the audit reconstruction through the
supported read surfaces only) — on the debug AND the release-built binaries.
The G1–G2 gate record is **Met** with six named deferrals
(`docs/decisions/2026-09-07_phase1-gate-record.md`), the subtraction record
ships (`docs/decisions/2026-09-07_phase1-subtraction-record.md`), and the
evidence manifest is `docs/evidence/2026-09-07_phase1-evidence-manifest.md`.
Execution is recorded in `docs/tasks/PHASE-1.md` (`done`).

⚠️ **Six, corrected from five.** The gate record's own summary line says *five*
named deferrals and its table lists *six*, and this page repeated the smaller
number. The sixth row shipped in the same commit as the sentence that undercounts
it, so the count was wrong when written rather than overtaken later. A deferral is
a named limitation with a revisit trigger, so an undercount is one limitation not
being carried forward — which is the entire function of the list. The record
itself is a dated decision and is superseded rather than edited; that supersession
is tracked as `SIGNOFF-REPAIR.11.4.7.2`.

## Phase 2 — historical close

Phase 2 hardened delivery, identity, and recovery (`ROADMAP.md` §20.4):
the workload certificate lifecycle, the scoped grants, the delegated
authority context, the revocation, and the cached-decision rules — with the
exit line's properties measured (tracked in `docs/tasks/PHASE-2.md`,
`done`).

## Phase 3 — historical close

Phase 3 shipped the directory, the presence, the two-stage matching, the
recruitment protocol, the subscriptions, and the dependence indicators
(tracked in `docs/tasks/PHASE-3.md`, `done`).

⚠️ **Phase 3 closed at the development scale, and without its subtraction
record.** Its last leaf, `PHASE-3.7` (churn and partition simulation, relevance
and diversity evaluation, storm tests), was never built and still read
`proposed` when the tree closed, although its own gate required a subtraction
record. The record was written on 2026-09-30 and says it is retrospective
(`docs/decisions/2026-09-30_phase3-subtraction-record.md`); `PHASE-3.7` is now
`deferred` with its triggers, and the limit is stated in
[the qualification review](qualification-review.md).

## Phase 4 — historical G4 close

The universal resource + evidence pipeline (`ROADMAP.md` §20.6) is
**complete**: the packs R0 (safe HTTPS) + R1 (public Git) + R2 (the
sandboxed extraction worker) ship wired through the resolution path, the
gated R3/R5 packs ship off by default, the gated RX pack publishes its
acquisition call and receives no answer yet (`SIGNOFF-REPAIR.11.59`), and the
evidence pipeline lands
(the content-addressed snapshot store + the tombstone, the derivation
graph, the claim-evidence graph + the citation validation, the retention +
the freshness). The G4 gate record is **Met** with five named deferrals
(`docs/decisions/2026-09-07_phase4-gate-record.md`), the subtraction record
ships (`docs/decisions/2026-09-07_phase4-subtraction-record.md`), and the
evidence manifest is
`docs/evidence/2026-09-07_phase4-evidence-manifest.md`. Execution is
recorded in `docs/tasks/PHASE-4.md` (`done`).

## Current execution

Phases 5–7 have historical exit records: G5 withdrew the quality-lift claim;
G3 completed machinery while binding use remained gated; G6/G7 did not qualify
Internet exposure. Phase 8 declares regions and the pairs between them, and work
is now handed to a node only when the route from the site's home region to the
region of the node's host is open, the same region or a declared pair; otherwise
the dispatch is refused by name and nothing is queued. The site operator places a
host in a region; visibility does not depend on region. Store-and-forward within
the site is that routed delivery through each node's durable inbox, which holds work
while a node is away and replays it in order when it returns; store-and-forward
between two sites is not built, because there is one site and a second could only
reach it through Internet exposure. A tenant can be exported as a signed bundle,
verified offline and imported at another site (`rb-site tenant export`, `verify`
and `import`), and leaving a site follows a runbook
(`docs/runbooks/tenant-exit.md`); an export copies a tenant, and nothing removes it
from the site it left. The protocol and the node channel are versioned and serve
one version back, their messages are published as schemas, additions go through a
registered extension slot, and a node written in Python from the published pages
alone takes part against a live server. G8, the compatibility gate, was met on
2026-10-02 on the local guard of record, every line within a stated limit
(`docs/decisions/2026-10-02_phase8-gate-record.md`); its remote run follows at the
next push, and the director has not yet signed it. (Until 2026-09-29 this page said Phase 8 *"has reached regional
routing"*, which claimed more than the code does; until 2026-10-02 it said import
and the exit runbook were still to come.) Phase 9 has not started.

This page describes the frozen plan and the phase-level position. It does not
restate the corrective frontier: that moves with every committed leaf, and a
second copy of it here would be stale the next day. **[Current qualification and
repairs](qualification-review.md)** is the maintained view — what is repaired,
what each repair actually measured, and what remains open. `LIVE_STATUS.md`
carries the same snapshot at the repository root, `docs/tasks/SIGNOFF-REPAIR.md`
owns the frontier itself, and `docs/tasks/PROGRAM.md` maps the complete frozen
roadmap to its execution trees.
`ROADMAP.md` follows the same rule: it states targets, and where the build differs
from them the qualification page records it. So does the status table at the top of
`LIVE_STATUS.md`: it states current qualification with its remaining limits and points
at `scripts/census_open_leaves.py` for the open work, while the dated entries below
it record each repair. The public ledger check/plan/apply also refuse a missing
or misplaced permanent snapshot and preserve its complete section during
rotation ([building and verification](annex-building.md#permanent-status-and-dated-history)).
A commit gate refuses a task-tree leaf reference in the plan
and in that table (`PLAN-STATES-TARGETS`). It derives tree names from the staged
Active Task Trees registry in `docs/TASK_TREE.md`, so a newly registered tree is
covered without another list of names. For example, a numbered `PEER-COLLAB`
reference is refused there; a stable `docs/tasks/PEER-COLLAB.md` pointer is
admitted. Versions such as `v0.4.1` and section numbers such as `§20.3` remain
legal. Historical leaf citations belong in the dated entries below the current
status section: the standing snapshot cites the original census through
`docs/tasks/RB-SEED.md`. An unusable registry or missing status heading is
refused. The gate judges staged documents, including the registry, rather than
unstaged edits.

The full-read source census and its repair leaves are in
`docs/tasks/SIGNOFF-REPAIR.md`; the underlying records are in
`docs/tasks/artifacts/signoff_review/INDEX.md`.
