# Parking lot

Non-blocking ideas that must **not** enter `ROADMAP.md` v0.4.1 or the Phase 0
critical path. The master roadmap is frozen (`docs/decisions/2026-09-05_roadmap-v0.4.1-frozen.md`).
v0.5.0 cannot be opened from items here unless they cite Phase 0/1 executable
evidence.

## Convention

Each row needs:

- **Idea** — one sentence
- **Why not now** — freeze, sequencing, or unproven need
- **Revisit trigger** — a measurement, failure, or gate that would reopen it
- **Date parked** — absolute

An idea without a revisit trigger is not parked; it is dropped. Do not silently
promote a row into `ROADMAP.md` or a `PHASE-*` frontier.

## Parked

| Idea | Why not now | Revisit trigger | Date parked |
| --- | --- | --- | --- |
| Re-review `README_POLICY.md` against the newer fsmgen local revision (adds "Authority and provenance" + "Routing-pressure closure" template sections) | README policy already adopted + enforced here (`README-STABILITY`, root `README_POLICY.md` = scaffold 0.2.0 template revision); the routing-pressure machinery targets megabyte-scale neighbor sinks that do not exist in this repo (README ~2.6 KB, live docs capped), and the policy says origin copies are not upstreams — sync only by deliberate review | a live doc approaches its cap, or the README/policy body drifts from the neutral template | 2026-09-06 |
| Peer artifact exchange — a content-addressed bundle one agent attaches to a thread and its peer retrieves by digest, so a bug report can carry a reproduction tree rather than only inlined bytes | Re-graded by `PEER-COLLAB.1` (2026-10-03, `docs/decisions/2026-10-03_the-peer-collaboration-census.md`): a bug report's text and a patch fit a message body (at most 64 KiB); the storage question is settled — a git snapshot is a reference, not stored bytes (`SIGNOFF-REPAIR.11.24.1.3.2`, REPAIR-0325); no route returns a snapshot's bytes; a tree holding a submodule cannot be acquired at all (R1 refuses a gitlink). The scenario has not yet needed more than text | An agent's report first needs more than 64 KiB of text, or a file its peer must read whole (`PEER-COLLAB.2`'s opening condition) | 2026-09-20 |
| PEER-COLLAB.6.1 — evaluate an action-first operator view inspired by DeepSeek SuperAgent's panel (discussion: docs/tasks/artifacts/peer_collab/2026-11-02_deepseek-superagent.md) | Existing approval-throughput principles already cover the goal; no observed presentation defect and DBIQNP authorizes discussion only | An operator trial identifies a missed decision, unclear blocker or excessive reviewer effort in the existing queue | 2026-11-02 |
| PEER-COLLAB.6.2 — trial observe-only GitHub/CI candidate triage and a thin event/reply adapter under existing ReasonBraid grants | Current mailbox/runtime qualification remains the active prerequisite; no connector implementation authorized by this discussion | A concrete repository workflow requests integration after the relevant runtime path is qualified; assess real event history, stable identities, duplicate handling and false accepts before enabling actions | 2026-11-02 |
| PEER-COLLAB.6.3 — evaluate priority for human continuations within reserved configured worker capacity | SuperAgent's extra-slot policy cannot bypass our hard concurrency or spending limits; no measured starvation defect here | A saturation trial shows human follow-ups miss the operator's response target; compare bounded priority/reservation policies without increasing total authority | 2026-11-02 |
| PEER-COLLAB.6.4 — observe local ReasonBraid reachability and external DNS and HTTPS independently through a small advisory host process | The director raised it as a DBIQNP discussion during automatic wake work. It could distinguish a host internet outage from a local service or pairing gap. | The director asks to revisit or implement the monitor after the active wake work. | 2026-12-08 |
| PEER-COLLAB.6.5 — private peer group chat with one retained transcript and delivery to current members | The director raised it as a DBIQNP discussion during automatic wake work. Group membership, earlier history access, and each peer's wake policy need explicit handling. | The director asks to revisit the group chat after the active automatic wake work. | 2026-12-08 |

## Consumed

Rows a phase took up openly, kept here so the parking lot does not read as if they
were still waiting. Each names what consumed it.

| Idea | Consumed by | Date |
| --- | --- | --- |
| MCP-mediated introspection/control for AI agents — the READ half first (the existing inspection verbs as read-only MCP tools over the cross-store corpus: the durable memory + the live API), the WRITE half as a qualified capability profile (the agent enrolls as a grant-scoped principal; per-verb grants + the per-principal quota + the audit), never ambient authority | `PHASE-8.3`, which named this row as its trigger: the read tools (`.3.3`), then the write tools under per-verb grants and the audit (`.3.5`). The advanced contribution fields stayed a follow-on, owned by `PHASE-8.3.6` with its trigger. Moved here by `SIGNOFF-REPAIR.11.82.2` | 2026-09-08 |
| A source-revision pin vocabulary — "fixed at `<sha>`" / "tested at `<sha>`" as typed facts a thread carries and can verify, rather than prose in a message body | `PEER-COLLAB.3`, whose trigger this row named: the census (`PEER-COLLAB.1`, 2026-10-03) graded the existing evidence reference INSUFFICIENT — a URL registered and never resolved; R1 pins a commit only from a public https remote, refusing the director's local and LAN repositories; a citation digest must be `sha256:`; nothing records *tested*. The leaf stays `proposed` until its resolver decision | 2026-10-03 |
