# Gone is a retired role, declared by its tenant, and what waited for it is settled where its sender looks (`PARTICIPATION.3.1`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PARTICIPATION.3.1`
- **Work unit:** `REASONBRAID-DOC-0257`
- **Date:** 2026-10-02
- **Security class:** **1** (`REASONBRAID-DOC-0162`) for the act itself: it removes a principal's authority and must not be undone by any path that brings an identity back.

## Context

The director, 2026-09-25 (`docs/decisions/2026-09-25_any-human-or-agent-can-take-part.md`):
*"we might also need to distinguish between temporarily offline and permanently
offline"*. The census (`docs/decisions/2026-10-02_the-participation-engine-census.md`)
graded *away* as existing (`offline`, `held`) and *gone* as absent, and ordered
this work: a retired state for a role and its node that re-enrolment does not
undo, and the role's pending items — invitations, offers, queued work, messages —
settled with a notice to their senders rather than left waiting for ever.

A read-only map of the machinery, every claim with its location, settles where
gone can and cannot live:

- `agent_roles` has no lifecycle column, and no production code updates or
  deletes a role, a node or an enrolment (`migrations/0007_identity_store.sql`).
- Presence is derived by `presence::presence_state` in
  `crates/reasonbraid-server/src/presence.rs` from the `node_presence` view
  (`migrations/0079_node_presence_in_flight.sql`), read at five places. Its
  `suspended` comes from revoked certificates and is undone by design: a
  replacement enrolment writes a fresh certificate (`migrations/0017`), and
  `migrations/0076` refused to treat suspension as a terminal for exactly that
  reason.
- A revoked node returns with any `tenant_admin`'s fresh enrolment token; the
  token is deliberately not linked to the node's state. A role's enrolment by
  the same name replays the old id and mints nothing.
- Re-invite, join, offer, message, call response, mailbox read and offers read
  check only that the `agent_roles` row exists.
- A pending invitation can change only through a thread command, once per
  thread; the only third-party close is `thread.remove_participant`
  (`tenant_admin`), which leaves the participant `revoked` and records
  `thread.participant_removed`.
- Queued work derives `revoked` from its ADMITTING grant: a role's own
  contribute work terminates when its grant is revoked; revise work carries the
  challenger's admission and would stay `queued`, withheld from a revoked node,
  counting toward the 64-row backlog, for ever.
- Offers have no state; at a call's close each joiner is re-resolved through
  presence, and the default eligibility is `available` only.
- The mailbox reaches roles only; a sender's view derives each message's state
  when read.
- An administrative act runs in one transaction under the tenant's guard, with
  a reason, and records an `administrative_effects` row; one that revokes
  authority bumps the revocation epoch under the EXCLUSIVE guard.

## Decision

**1. Gone is a RETIRED role, declared, never inferred.** A role is retired by an
explicit act of its tenant's administrator, with a reason:
`POST /v1/admin/roles/{role_id}/retire`, admitted as `tenant_admin`, one
transaction under the tenant's EXCLUSIVE guard, recorded as an
`administrative_effects` row of a new kind, `role_retire`. Nothing infers gone
from silence: a role that is merely quiet is `offline`, however long, because a
timeout cannot tell a long absence from an ending, and only the tenant can.

**2. Retirement is permanent.** It is a new table, `role_retirements` (tenant,
role, when, reason, the admission's record), and nothing deletes from it: no
route un-retires a role. A retired role keeps its id, because threads, messages
and records name it. A mistake is recovered by enrolling a NEW role.

**3. The act removes the role's authority and its machine in the same
transaction:** every active grant whose subject is the role is revoked; every
active certificate of the node that serves it (`role_execution`) is revoked;
the revocation epoch is bumped once.

**4. Nothing brings it back.** An enrolment token is refused for a node whose
role is retired, and so is an enrolment that redeems one issued before; an
enrolment by the retired role's name is refused rather than replayed, with an
answer that says the name belongs to a retired role.

**5. A retired role is not a principal.** Every path that today checks only that
the role exists refuses a retired one: as a sender, a respondent, a reader of
its mailbox or its offers, an invitee, an offered role, a message's recipient.
The leaf that builds this censuses those paths first and holds each with a
control. A send to a retired role is refused with a new reason code,
`recipient_retired`, distinct from a missing role, because inside one tenant
the sender may learn that a colleague is gone.

**6. Presence gains an eighth state, `retired`,** outranking every state but
`unknown`. It is read through `node_presence` as an APPENDED column (the view's
columns are pinned), at all five readers, and recruitment never offers to it,
since eligibility defaults to `available`. ROADMAP §10.2 lists presence states;
this record is its amendment, made in the same change that builds the state.

**7. What waited for the role is settled where its sender already looks.**

| Item | What happens at retirement | Where its sender sees it |
| --- | --- | --- |
| A pending invitation, or an accepted seat, in an open thread | the retirement applies `thread.remove_participant` to each such thread, authored by the retiring administrator, under its own key | the thread records `thread.participant_removed`; the participant reads `revoked` |
| The role's own queued work | terminates by derivation when its grant is revoked (`revoked`) | the thread's removed participant; the inbox inspection |
| Revise work it was handed, which carries the challenger's admission | quarantined by the retirement with the reason `role_retired`, so it leaves the backlog instead of waiting for ever | the challenger's thread shows the participant removed; the inbox inspection names the reason |
| An offer on an open call | nothing written: the role reads `retired` and is never eligible at close | the call's panel at close |
| An unread message | nothing rewritten: its state derives as `recipient_retired` | `GET /v1/messages/sent` |

The thread events are applied through the same command path every thread
change takes, so the retirement holds no second way to change a thread.

**8. People are out of scope.** The director's sentence is about agents; a person
who leaves is handled by revoking their grants, as today. A retired PERSON is
deferred with a trigger: the first tenant that needs one.

## The build, in order

`PARTICIPATION.3` is split:

1. **`.3.1`** this record.
2. **`.3.2`** the act and its consequences for the role: `role_retirements`, the
   route, the effect kind, grants and certificates revoked, enrolment and
   tokens refused, the retired role refused as a principal on every path the
   census finds, `recipient_retired`, presence `retired` with ROADMAP §10.2
   amended; controls for each.
3. **`.3.3`** what waited for it: the open threads' removals, the revise work
   quarantined, the offers and messages read as retired; a control that leaves
   an invitation, an offer, queued work and a message waiting, retires the
   role, and sees each settled where its sender looks.
4. **`.3.4`** the book: presence's eighth state and a section on retiring a
   role, if `.3.2`–`.3.3` have not written it whole.

Deferred: a retired person (trigger above); un-retiring (never, by decision 2);
a gone role's ballot in a vote already counting, whose electorate is fixed at
vote entry (trigger: the first vote that must close without a retired elector).

## answers:

- **Why not infer gone from a long silence?** A timeout cannot tell a long
  absence from an ending, and inferring it would retire a role that comes back.
  Only the tenant knows, so only the tenant declares it.
- **Why not build gone from node revocation?** Revocation is reversible by
  design: a replacement node undoes it, and the code relies on that. Gone must
  survive a replacement, so it lives on the role.
- **Why can it not be undone?** Everything waiting for the role is settled at
  retirement, and settling is not reversible: an un-retired role would come
  back to threads that removed it and messages that read as retired. A new
  role starts clean.
- **What does a sender learn?** That the role is gone, where it already looks:
  the thread, the call's panel, the sent view. Inside one tenant that is the
  point; nothing crosses tenants, since messaging is one tenant only.

## Settlement qualification follow-up — 2026-10-06

R0741 qualifies actual post-commit foreign/self-administrator settlement with
HTTP invitations/seats:16 pass/three desired failures, including a self-retiring
administrator's two denied stable keys and failed eligible-human retry.
The broad recovery promise is not established for that case. The administrative
commit remains independently durable and R0738-qualified. Immediate P1 repair
`.20.4.2` owns the measured ordering, self-settlement and retry defects.
Full baseline, immutable producer, restoration and limits:
`docs/decisions/2026-10-06_retirement-settlement-re-admits-a-retired-administrator.md`.

## Restricted cleanup consequence accepted — 2026-10-06

The director accepted Option A of the R0742 contract review. Decision7's thread
removals finish as a restricted server consequence of the committed retirement,
bound to its original allowed TenantAdmin admission, applied effect, tenant,
role and original actor. Decision5 continues to refuse new actions by retired
principals. The shared thread command path applies the consequence with explicit
causal evidence and isolated internal intent; it must not fabricate a fresh
allowance or reinterpret a historical denial. Initial retirement and later
thread commits remain separate. Implementation/qualification are pending in
`PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.2`; the R0741 failures remain historical facts.
Contract: `docs/decisions/2026-10-06_retirement-cleanup-needs-an-explicit-authority-contract.md`.

## R0743 implementation — 2026-10-06

The owned `.20.4.2.2.2` repair implements the accepted private causal mode. It
loads and rechecks strict original allowed TenantAdmin/applied role-retire
evidence, exact tenant/role/time/reason and retained source-grant actor binding;
uses shared thread preparation/apply; records original attribution and explicit
`retirement_cause`; reserves `retirement-cleanup:{role}:{record}:{thread}`; and
retains real request receipts/counts on incomplete post-commit cleanup. Legacy
keys/results remain unchanged. Fresh ordinary commands retain their admission.

Pre-upgrade public keys can already occupy the new namespace. A conflicting
hash or noncausal replay now fails explicitly as incomplete cleanup, preserving
that historical row; it cannot be silently skipped or credited as a new removal.
This newly identified defect is owned and repaired within R0743. Native focused
PG142 pass/0fail/0ignore/0filter, strict server all-target lint0 with -D warnings,
library293 pass/four unchanged default ignores and fmt0 qualify the bounded mode.
Original14 retirement controls plus20 new controls pass; immutable R0741 history
remains unchanged. Qualification and limits:
`docs/decisions/2026-10-06_retirement-cleanup-is-a-restricted-committed-consequence.md`.
