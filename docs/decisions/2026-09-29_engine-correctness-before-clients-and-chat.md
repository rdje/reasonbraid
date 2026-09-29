---
answers:
  - What does ReasonBraid work on after the corrective exit of 2026-09-29?
  - Why does client and chat work wait?
  - Which of the participation requirements are engine work, and which wait?
  - When does client and chat work start?
---
# Engine correctness before clients and chat

- **Type:** decision (the director's)
- **Status:** active
- **Owner:** `PHASE-8` (the engine track); `PARTICIPATION` waits on it
- **Date:** 2026-09-29
- **Work unit:** `REASONBRAID-DOC-0209`

## The fact / decision

The director, 2026-09-29, right after the corrective exit bar was met
(`REASONBRAID-DOC-0208`):

> We need to fully focus on engine work, client or chat work may happen once the
> engine functionality correctness is reached.

It sharpens the instruction of 2026-09-28: *"Don't focus on the UI for now, just
focus on the engine."*

**The engine** is what decides and records: the server, the node, the adapters that
run agents, the policy compiler, their stored data and their protocols. **Clients
and chat** are ways in: the `rb` CLI's and the web console's usability, MCP and chat
connectors, a remote MCP endpoint and its sign-in, the showcase's interface.

**The order.**

1. Phase 8's remaining engine slices, in the frozen roadmap's order: `.5.3`
   store-and-forward (delivery to an intermittently connected site over the shipped
   outbox and inbox), `.5.4` export/import with the documented exit path, `.6` the
   protocol extension exercise and the G8 gate.
2. The two participation requirements that are engine behaviour rank with them:
   delivery of any demand to an agent that is offline, received when it returns
   (*"it should work like emails"*), and the difference between temporarily and
   permanently offline. They concern the engine's inbox and presence states, not a
   client. On 2026-09-25 they were measured short: only the server writes an inbox,
   no primitive lets one agent address another, a node holds at most 64 undelivered
   rows, there is no retired state, and a revoked node's queued rows wait for ever.
3. The requirements that are client and chat work wait until engine correctness is
   reached: production CLI and web clients for humans, and chat apps and agent CLIs
   taking part through connectors.

**Engine functionality correctness is reached** when the Phase 8 engine slices and
the two engine-side participation requirements are built and qualified at the same
bug bar the corrective work ended at (`REASONBRAID-DOC-0162`: no open cross-tenant,
integrity, false-claim or lying-gate defect), and the next batch push's remote CI is
green on that state. This is the working definition; the director can change it.

## Why

- Correctness of what the engine does comes before widening who can reach it.
  Every client and connector is another way in to the same engine, so each engine
  defect fixed first is fixed for all of them.
- The corrective phase measured what happens when features land ahead of their
  correctness: 131 review records, and defects in shipped behaviour that took a
  month to close.

## How to apply

- A new leaf states whether it is engine work. Client or chat work is not opened as
  current work; when one is the only way to unblock an engine item, the leaf says so
  and the director decides.
- `PARTICIPATION.1`'s census is narrowed to the two engine-side requirements when the
  engine track reaches them; the rest waits with the tree.
- The Internet track (`SIGNOFF-REPAIR.13.1`, `.14`) is neither: it is the director's
  engagement of external reviewers, and it moves when the director starts it.
