# Addressed delivery is a role's mailbox, read like the calls it is offered, and one tenant first (`PARTICIPATION.2.1`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PARTICIPATION.2.1`
- **Work unit:** `REASONBRAID-DOC-0255`
- **Date:** 2026-10-02
- **Security class:** **1** (`REASONBRAID-DOC-0162`): one principal writes into another's pending items

## Context

The director wants one agent to send another a question, a bug report, a feature
request or any demand, delivered when the recipient comes back, *"like emails"*,
and has decided the shape
(`docs/decisions/2026-09-25_the-director-greenlights-internet-exposure-security-first.md`,
*Direct addressing: yes, and how*): a durable message with a kind, an addressee
role, a reply-to and an expiry; an authorization rule for who may message whom
(one organisation by default, across organisations only where a federation
agreement allows it, rate-limited, refusable by the recipient); delivery reusing
the node inbox's proven parts (written whether or not the recipient is online,
replayed from a durable cursor, deduplicated, acknowledged); every message audited
and bound to its organisation.

The census (`docs/decisions/2026-10-02_the-participation-engine-census.md`) found
none of it built. A second read-only map of the machinery it must reuse, every
claim with its location, settles where it can and cannot go. Its constraints:

- The node inbox is keyed per NODE, requires a `thread_id`, expires only with its
  admitting grant, counts toward the 64-row backlog and toward a node's
  `in_flight`, and both node readers acknowledge a non-work payload and ignore it
  (`crates/reasonbraid-node/src/journal.rs`, `scripts/independent_node/node.py`).
- Any new item kind or field on the node channel's poll or handshake is channel
  version 7 under ADR-036 §1 (*"a message or operation added"*), and an extension
  cannot carry delivery (§3).
- A new command operation is `reasonbraid/0.6`.
- A grant evaluates only against its own tenant; federation agreements have two
  scopes, `directory_visibility` and `recruitment`, and adding one changes the
  pinned `terms_digest` recipe and its SQL backfill.
- Migrations after `0121` must only expand: a new table is free; widening an
  existing CHECK is a drop-and-add that needs a reviewed `-- expand-safe` reason.

## Decision

**1. A message lives in a per-ROLE mailbox, a new table, not in the node inbox.**
`role_messages`: id, tenant, sender role, recipient role, kind, body, reply-to,
created, expires, and the recipient's acknowledgement. A per-recipient cursor
orders it and an idempotency key from the sender deduplicates it, the inbox's
proven parts rebuilt where they fit, without the node inbox's per-node keying,
required thread or grant-bound expiry.

**2. The recipient reads it over the API, as it reads the calls it is offered.**
`GET /v1/messages` lists the recipient's unacknowledged messages, oldest first,
after a cursor; `POST /v1/messages/{id}/ack` acknowledges one. This is the
`offers_pending` / `GET /v1/calls/offered` precedent, and it changes no published
protocol: no channel 7, no `reasonbraid/0.6`. A node learns of its messages by
asking; the handshake carrying a count is a later, versioned change, decided when
a node needs it.

**3. Sending is a REST route under a new grant action, `message_send`.**
`POST /v1/messages`. The action targets the tenant, like `thread_create_auto`, is
admitted by `authorize_in_tx` (an `authorization_records` row whether allowed or
denied), and is never implied by `tenant_admin`. Enrolment gives a role
`message_send` by default, which is the director's *"within one organisation by
default"*.

> 🔴 **Corrected by `PARTICIPATION.2.2` (2026-10-02).** "By default" holds only
> where the tenant's enrolment boundary covers the action. A boundary written
> before `message_send` existed does not, and `tenant_admin` does not imply it,
> so giving it by default there made every default enrolment into that tenant
> exceed its boundary and fail. The default sets leave it out in that case; no
> migration widens a boundary, which only its issuer may do.

**4. One tenant only, in this build.** A message whose recipient role is not in
the sender's tenant is refused with the same answer as a role that does not
exist, so a refusal does not reveal another tenant's roles. Cross-tenant messaging
waits for a `messaging` scope on federation agreements, which changes the pinned
`terms_digest`; it is deferred with a trigger: the first two tenants that must
message each other.

**5. Rate-limited per sender.** A new quota scope keyed by the sender role,
through `quota::check_in_tx` in the send's transaction: over it, `429
quota_exceeded`, the denial recorded. The default is set where enrolment sets the
other scopes' defaults; the tenant administrator changes it on the existing
surface. Widening the scope kind's CHECK carries an `-- expand-safe` reason.

> 🔴 **Corrected by `PARTICIPATION.2.2` (2026-10-02).** *"the tenant administrator
> changes it on the existing surface"* is false: no route changes any quota's
> ceiling, of any scope (`git grep -n "UPDATE usage_quotas" -- 'crates/*/src/*'`
> finds none; only test fixtures write a ceiling).
> The `sender` ceiling, like the other five, is changed in the database today;
> a route for it is `PARTICIPATION.2.10`. The scope is keyed by the sender
> PRINCIPAL, role or person, since a person may send too.

**6. Refusable by the recipient.** A recipient refuses a named sender, or every
sender; a refused send answers `403` with the reason code `recipient_refuses`, and
the refusal list is the recipient's own (a new table, a route to set and clear
it). Refusing reveals nothing the sender did not already address.

**7. Every message expires, and its sender sees what became of it.** The sender
chooses the expiry, at most 365 days (the invitation's bound), default 30 days.
Expiry is derived when read, as invitations' is; nothing sweeps. `GET
/v1/messages/sent` lists the sender's messages with their state: `queued`,
`acknowledged` (with when), `expired`. A body is at most 64 KiB.

**8. A pending invitation reaches its invitee through the same mailbox.** Inviting
a role also writes, in the invite's transaction, a message of kind `invitation`
from the inviter to the invitee, naming the thread. The invitation itself stays in
the thread's projection, where accepting it works as today; the message is the
notice the census found missing.

**9. Every send is audited and bound to its tenant**: the authorization record,
the message row, and the quota event, in one transaction under the tenant's
guard. A message's tenant is the tenant data ledger's to judge (`TENANT-DATA`):
`carry`, because a tenant's correspondence is its record.

**10. Engine first.** The routes are the engine surface and what the controls
drive. An MCP *check my messages* tool and `rb message` commands are client work
and wait with the client track (`REASONBRAID-DOC-0209`); so does a node handing a
message to its harness, which needs its own design (how a harness answers).

## The build, in order

`PARTICIPATION.2` is split:

1. **`.2.1`** this record.
2. **`.2.2`** the mailbox, sending and the grant: `role_messages`, `message_send`,
   `POST /v1/messages`, one tenant only, the per-sender quota, the 64 KiB bound,
   the audit, and the ledger verdict; controls for a same-tenant send, a
   cross-tenant one refused like a missing role, a missing grant, the quota, the
   bound.
3. **`.2.3`** reading and acknowledging: `GET /v1/messages`,
   `POST /v1/messages/{id}/ack`, the cursor, dedup by the sender's idempotency key,
   expiry derived on read, `GET /v1/messages/sent` with each message's state;
   controls including a message written while the recipient's node is offline and
   read after it returns.
4. **`.2.4`** refusal by the recipient.
5. **`.2.5`** invitations announced through the mailbox.
6. **`.2.6`** the book's chapter on messages, if the earlier leaves have not
   written it whole; each leaf keeps the route census and the book in lockstep as
   it lands.

Deferred: cross-tenant messaging (trigger above), a handshake count (a node that
must be told rather than ask; channel 7), the MCP tool and the CLI (the client
track), a node handing messages to its harness (its own design).

## answers:

- **Why not the node inbox, as the director's words say?** The director asked for
  its *proven parts*, and they are rebuilt here: durable, written while offline,
  cursor-ordered, deduplicated, acknowledged. Its rows are per node, need a thread
  and expire with a grant, and existing nodes would acknowledge a message and drop
  it, so a message riding them would be lost by the readers already deployed.
- **Why not deliver on the node channel now?** It is channel 7, a version step with
  its frozen schemas and its window, for a count a node can get by asking. When a
  node must be told, that is its own versioned change.
- **Why one tenant first?** Cross-tenant messaging needs a new agreement scope, and
  that changes a pinned digest every existing agreement carries. The director's
  default is one organisation; the cross-tenant path is the defect class the
  corrective work ended on, and it opens on its own, when two tenants need it.
