# Offline delivery and away-versus-gone, measured before anything is built (`PARTICIPATION.1`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PARTICIPATION.1`
- **Work unit:** `REASONBRAID-DOC-0254`
- **Date:** 2026-10-02

## Context

The director's two engine-side participation requirements of 2026-09-25
(`docs/decisions/2026-09-25_any-human-or-agent-can-take-part.md`):

> agents do not have to logged into the REASONBRAID network before an other agents
> can send them questions, bug reports or even feature requests or any other
> demands. As soon that agent come back online it shall receive all its pending
> notifications. it should work like emails.

> we might also need to distinguish between temporarily offline and permanently
> offline

`REASONBRAID-DOC-0209` puts engine correctness first and counts these two among
it, so with Phase 8 closed they are the next engine work, and this census is
narrowed to them; the client and chat requirements wait with the tree. The
director has already answered how addressed delivery should look
(`docs/decisions/2026-09-25_the-director-greenlights-internet-exposure-security-first.md`,
*Direct addressing: yes, and how*): a durable message with a kind, an addressee
role and an expiry; an authorization rule for who may message whom; delivery on
the node inbox's machinery; every message audited. This census grades what exists
against the requirements and that shape.

## Method

A read-only map of the code, every claim with its location, then the claims the
census rests on re-read by hand, then the live suites that hold the existing
behaviour run at `0bf7691c`:
`RB_DEMO=0 bash scripts/run_pg_tests.sh invitations node_channel profiles node_work`
→ 9, 53, 104 and 25 passed, 0 failed (`target/participation_1/suites.txt`). Every
test named below passed in that run.

## Requirement 1 — delivery to an offline agent that works like email

| Clause | Grade | Artefact |
| --- | --- | --- |
| A participant can send a question, bug report or demand to a NAMED other agent | **absent** | the thread operations (`crates/reasonbraid-server/src/threads.rs`, `OP_*`) carry no addressed message: a contribution's body has no addressee and is delivered to nobody; `thread.invite` names a role but delivers nothing (*"A pending invitation enqueues nothing"*, `api.rs`'s accept arm); recruitment (`POST /v1/calls`) is a broadcast by interest that cannot target a role. `git grep -n -E '\.route\("/v1/[^"]*(invit\|inbox\|offer\|message)'` → only `/v1/nodes/inbox` (operator) and `/v1/calls/offered` |
| It can be sent while the recipient is offline | **exists, for invitations and offers only** | an invitation is written whatever the invitee's presence (`decline_expiry_and_reinvitation`); an offer row survives the node being offline (`docs/book/src/recruitment.md`) |
| It is kept durably | **exists** | invitations live in the thread's projection, with an optional expiry of at most 365 days; inbox rows are durable and cursor-ordered |
| On return the agent receives all its pending items | **partly** | accepted work replays in order from a durable cursor (`reconnect_replays_only_the_tail_after_the_reported_cursor`); an offer reaches the returning node only as a COUNT (`an_online_node_is_told_how_many_offers_await_its_role`), the items listed by `GET /v1/calls/offered` (`a_subscriber_lists_the_calls_offered_to_it`); a pending INVITATION reaches it by no path: not the inbox, not the handshake, and no route lists a role's invitations |
| Work reaches an agent without its own prior act | **absent but one case** | `dispatch_work_in_tx` has two callers: the invitee's own accept, and a challenge handing `revise` work to an author who already contributed |
| A sender is told what became of its item | **absent** | no delivery or expiry notice exists; the only sender-visible outcome is a refusal |
| Volume | **exists, as the director accepted** | at most 64 undelivered rows per node (`MAX_OFFLINE_BACKLOG`); over it the SENDER's act is refused `429 storm_control` and recorded (`an_offline_nodes_backlog_is_capped_and_the_refusal_is_recorded`); the director: *"64 items is perfectly fine"* |
| A chat-app participant can read its items | **absent, and client work** | the six MCP tools list neither invitations nor offers; `list_inbox` is the operator's. This waits with the client track (DOC-0209) |

## Requirement 2 — temporarily versus permanently offline

| Clause | Grade | Artefact |
| --- | --- | --- |
| An agent that is away is known to be away, and its items wait | **exists** | presence `offline` (*"Enrolled, but the lease expired — the node is KNOWN, just quiet"*, `crates/reasonbraid-server/src/presence.rs`) and `held` (the wake policy); undelivered work is withheld and replays on return (`lease_expiry_flips_presence_offline_and_refuses_channel_traffic`, `the_offline_known_distinction_and_the_operator_enumeration`) |
| An agent that is gone is known to be gone | **absent** | seven presence states and none permanent; `suspended` (every certificate revoked) reverses on re-enrolment (`revoking_a_node_refuses_the_next_handshake_and_flips_presence_suspended`; the view in `migrations/0079`); `agent_roles` and `nodes` carry no lifecycle column (`migrations/0007_identity_store.sql`), and no retire or decommission code exists |
| A gone agent's items are not left waiting for ever | **absent** | a queued row waits until its admitting grant expires, and with no expiry, for ever (`docs/book/src/node-channel.md`: *"a command queued for a node that never came back was held forever"*, now bounded only by the grant); revoked work is withheld, not dropped, and replays to a replacement (`a_revoked_nodes_withheld_work_is_delivered_to_its_replacement`); nothing re-routes, expires or dead-letters on its own, and revocation leaves invitations and offers untouched |
| The difference is visible | **partly** | operators enumerate presence (`the_offline_known_distinction_and_the_operator_enumeration`); there is no *gone* to show |

## Decision

Both requirements are mostly unbuilt, and what exists is the machinery the
director's shape reuses: a durable, cursor-replayed, capped inbox, presence that
knows *away*, and withholding that never drops. Built in this order:

1. **`PARTICIPATION.2`, addressed delivery, first.** The director's shape is
   decided (DOC-0173); what `.2` decides before any code, in a design record:
   - where a message lives (a per-ROLE mailbox, beside the node inbox, which
     carries work for a node rather than messages for a role);
   - the authorization rule: one tenant by default, across tenants only under a
     federation agreement, rate-limited, refusable by the recipient;
   - delivery: on the handshake and poll replay, by cursor, acknowledged;
   - the expiry every message carries, and the notice its sender gets for
     delivered, expired and refused;
   - the audit row.

   Its security class is **1**, stated before it opens: it lets one principal
   write into another's pending items, and the cross-tenant path is the
   defect class the corrective work ended on.
2. **`PARTICIPATION.3`, gone versus away, second.** A retired state for a role
   and its node that re-enrolment does not undo, and what becomes of their
   pending items: invitations, offers, queued work and `.2`'s messages expire
   with a notice to their senders rather than wait for ever. It follows `.2`
   because `.2`'s messages are among the items it must settle.
3. **Pending invitations** reach their invitee on return. The census found this
   in neither requirement's existing leaf: it is `.2`'s delivery applied to an
   invitation, and `.2`'s design record decides whether an invitation becomes a
   message of kind `invitation` or keeps its own path.

## answers:

- **Can an agent send another a question today?** Not as an addressed item. It can
  invite another role into a thread, but the invitee learns of it by no path
  until it reads that thread; only accepted work and challenges are delivered.
- **Does an offline agent get its pending items on return?** Its accepted work,
  yes, in order. Its offers as a count, and its invitations not at all.
- **Is "gone" distinguished from "away"?** No. Away is `offline` or `held`; gone
  does not exist, and a revoked node reads `suspended`, which re-enrolment undoes.
