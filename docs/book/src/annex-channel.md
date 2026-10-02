# Annex E — The node channel in depth

## In short

The mechanics behind some of the [node channel](node-channel.md)'s guarantees: why
input the database cannot hold is refused for good, what stops a node's work loop,
when a command counts as offered, how a result and its event are written together,
and how revocation, replacement, replayed proofs and rotations interact with a
running session. It is for someone implementing or reviewing the channel.

## Input the store cannot hold is refused, permanently

The database keeps no U+0000 (the NUL character), in JSON or in text. Input
that holds one is refused as the caller's, and nothing of it is kept
(`SIGNOFF-REPAIR.4.4.10.1`):

```text
400 {"code":"unrepresentable_input","message":"the input holds a character the store cannot represent (U+0000); the same input will be refused again"}
```

This applies on the node channel, on the command API, and to the domain
stores behind it: profiles, snapshots, derivations, assessments, references,
quotas, evaluations, publications and charters (`SIGNOFF-REPAIR.4.4.10.1.1`,
`.4.4.10.1.2`). The charter read also used to answer a genuine store fault as
the caller's `400 invalid_command`, with the store's error text in the
message; that fault is now the server's `500`, and its detail stays in the
server log. A store that
genuinely fails a clean write still answers `500 dependency_unavailable`: the
first is permanent and the caller's, the second transient and the server's,
and a node treats the two in opposite ways. Before this repair the NUL case
answered `500`. A node whose provider output held a NUL therefore treated
the refusal as an outage: it reconciled, re-sent the same bytes, got the same
answer, and never returned to work (measured by `REASONBRAID-DOC-0154`). The
node now reads that answer as a refusal of that one event, for good. It
journals the refusal and stops offering the event, whether the refusal comes
when the worker first sends it or when a reconcile re-sends it
(`SIGNOFF-REPAIR.4.4.10.2`):

```text
node: nod_… — the control plane REFUSED event evt_… for good: unrepresentable_input (…); journaled, and not offered again
```

Only a refusal of the event's own bytes counts as permanent. Authentication
and fencing, an unknown node, a cursor disagreement, a store fault and a
protocol mismatch are all cured by a reconcile, so they stay what they were.
A node's own results never meet the NUL refusal: it replaces each U+0000 with
U+FFFD before delivery and states where, in `nul_positions`. The control plane
validates the positions and carries them onto the contribution
(`SIGNOFF-REPAIR.4.4.10.3.1`; the adapter chapter has the detail).

## What stops the work loop, and what does not

The reference node (`rb-node`) sorts a worker failure into one of three kinds
(`SIGNOFF-REPAIR.4.4.5.2`):

| Kind | Examples | What the node does |
| --- | --- | --- |
| The **channel's** | the worker's poll failed; the node's send of a finished result failed; a dispatch was refused because the node is not schedulable | reconcile and resume: the reconcile re-handshakes and re-emits every pending result under its original id |
| A **fact about one attempt** | the provider's response was lost and no status lookup can prove it (`outcome_unknown`) | nothing to recover: the attempt is already journaled, the worker logs it and moves on, and the retry gate owns the item (a retry needs the explicit possible-duplicate authorization) |
| One **item's** | the item's payload cannot be read | the item is dead-lettered, once, and the tick goes on to the other items; the server quarantines it for an operator |
| One **event's**, for good | the control plane refused the event's bytes: `400 unrepresentable_input`, or its body limit (`400`/`413`/`422`) | the event is journaled as refused, with the control plane's code and message, and never offered again; the node goes on (`SIGNOFF-REPAIR.4.4.10.2`) |

Anything else (a journal the node cannot write, for instance) still stops the
process. The decision is `WorkerError::calls_for_reconcile()`, in the library,
so it is tested there rather than inside the binary.

A reconcile that fails is retried after a wait that doubles each time: 1 s,
2 s, 4 s and so on up to a minute, never longer (`SIGNOFF-REPAIR.4.4.5.3`,
`reconcile_backoff`). The wait restarts at one second after each successful
reconcile. It used to be a fixed second for ever, so a control plane down for
an hour met 3,600 handshakes from every node, each carrying a certificate
proof. The log reads:

```text
rb-node: reconcile failed (…) — retrying in 1s
rb-node: reconcile failed (…) — retrying in 2s
rb-node: reconcile failed (…) — retrying in 4s
rb-node: reconciled
```

Before this repair a failed send and an unknown outcome both stopped the node
process, and one unreadable item abandoned every item after it in the same
tick. An example log from the item case:

```text
worker: nod_… dead-lettered cmd_… (reason: malformed work payload: unreadable reservation: …)
worker: nod_… emitted a contribute result for cmd_…
```

## Offered, and why the instant does not move

`offered` separates *the server has not tried* from *the server tried and the
node has not confirmed*. Rows sitting at `queued` say the node is not polling;
rows reaching `offered` and stopping there say it is polling and the responses
are not arriving. Before `migrations/0078` both read `queued`, and those are two
different faults.

The producer is the tail read itself. The handshake replay and the poll go
through one function, and the rows it returns are the rows a response carries,
so the mark is written by the same statement that reads the tail — a row cannot
enter the tail between a read and a separate update and be delivered unmarked.
A row the tail **withholds** — quarantined, or past its authority — is not
marked, because it was not offered.

⚠️ **The server records that the row went into a response, not that the bytes
arrived.** That is exactly what `transport_received` is for. A response lost in
flight leaves the row at `offered`, which is the state's whole purpose; the row
is offered again on the next poll, because the cursor did not move, and the
node's journal deduplicates by command id.

⛔ **`offered_at` is written once.** It records when the row *entered* the
state, so a node polling in a loop does not keep its oldest outstanding work
looking new — the same rule that decided which clock the inbox prune ages a
terminal by. A count of offers is deliberately **not** recorded: the question
the state exists to answer is answered by the state, and a column is not missing
until something needs it. A reader that must tell one offer from forty — a storm
control, most likely — is the trigger that would add one.

⛔ **One state of §10.6's ladder is still not derived, and the reason is that
nothing produces it.** `acknowledged`, in §10.6's sense, needs acknowledgement
semantics that are *explicit per event type*, and the channel's cursor ack
covers every row up to a cursor whatever their types. The inbox currently
carries two command kinds, `contribute` and `revise`, whose confirmation means
exactly the same thing, so there is no per-type contract to express yet.
Inventing one to fill a ladder slot would be a design commitment made to satisfy
a table. A state with no producer is an advertisement rather than a fact, so it
does not appear in the vocabulary this surface publishes; the trigger that would
revisit it is a command kind whose acknowledgement means something different
from a work item's.

## A re-delivery may change what the node may risk, never what it does

A command the node already holds may come back: a replay, or a re-ask of an
attempt whose outcome is unknown. When it comes back with a **fresh admission
decision**, the node takes the new decision facts and exactly two fields of the
work: its authorization. These are `allow_possible_duplicate` and the
`reservation` it runs under (`SIGNOFF-REPAIR.4.4.7.2.1`). Everything else stays
as first delivered: the work's kind, its target, and every other field that
says what to do. So a re-ask can let the retry gate re-run an ambiguous
attempt, under its own fresh reservation, but no re-delivery can turn a
contribution into something else. Before this, the node took nothing from a
re-delivery except the decision facts, so a re-ask could never reach it.

## A completed result and its event are written together

The node writes a finished attempt's `completed` record and its outgoing
`work_result` event **in one journal transaction** (`SIGNOFF-REPAIR.4.4.4.1`).
The event carries the content, the usage and the attempt id. So at no instant
is the attempt complete while its result exists only in memory:

| The node dies… | What the restarted node finds | What happens |
| --- | --- | --- |
| before the transaction commits | the attempt still `dispatched` | recovery marks it `outcome_unknown`; §11.3's proof or an operator adjudicates |
| after it commits | the attempt `completed` **and** the event pending | the reconcile re-emits the event with its original id |

A result the node cannot deliver at once is handled the same way. The worker
delivers the already-journaled event only while the node is `Schedulable`;
otherwise the event stays pending, the worker logs *the next reconcile
delivers it*, and the reconcile does. The node's own tests check
both paths against a stub control plane the node really reconciles with: an
immediate delivery, and a deferred result delivered exactly once, under its
original id (`worker_delivery`). Before this repair the two
writes were separate transactions, and an unschedulable node refused the
event write outright. The attempt then read `completed` with no event: the
handshake reported nothing, the retry gate refused the item as terminal, and
the paid result was lost for good.

An example of what a restarted node's journal holds after a death just past
the transaction:

```text
attempts         patt_…  completed
outgoing_events  evt_…   pending   {"kind":"work_result","attempt_id":"patt_…","content":"…"}
```

A node that is not schedulable does not start paid work at all (next
section), so a deferral now arises from a crash, or from a node that stops
being schedulable while an attempt is running.

## Revocation and a running session

Revoking a node does not cut the session it is running. That is a deliberate
choice — a node mid-command is not made to have never existed — and it means a
revoked node keeps polling, acking and emitting results until its lease runs
out. The bound on that tail is the lease clock: 60 s.

The bound is what had to be repaired. A heartbeat used to verify only the
fencing token, which reads no ledger fact, so a revoked node renewed its own
lease every minute, never reached the handshake that would have refused it, and
stayed fully operational indefinitely. The handshake and the certificate
rotation are the only two channel operations that re-present a certificate, and
a node that never stops never performs either. Revocation of a running node did
nothing, and kept doing nothing.

So the renewal now asks the question the handshake asks: does this node still
hold a certificate that is neither revoked nor expired? If not, the lease stops
being extended, and the session ends on the clock it already had. Nothing cuts
it short — the refused renewal moves no expiry — and the check sits on the
renewal rather than on the fencing verification precisely so that poll, ack and
events keep the tail the design intends.

## What the tail still receives — nothing new

That left one question open, and it is now decided: during the tail, the server
hands the node **no work at all**. Revoking a node is the operator withdrawing
trust in an identity; handing that identity newly enqueued work for a further
minute is not a courtesy to a running session, it is fresh authority granted
after the withdrawal.

So the delivery read asks the same question the renewal asks — does this node
hold a certificate that is neither revoked nor expired? — and while the answer
is no, the tail is empty. Concretely:

| Surface | A revoked node, inside its remaining lease |
| --- | --- |
| `poll` | **admitted**, `current_cursor` answers truthfully, **zero commands** |
| `ack` | admitted — the node still settles what it holds |
| `events` | admitted — results for work already in hand still land |
| `heartbeat` | refused `401 credential_refused`; the lease is not extended |
| `rotate` / `handshake` | refused `401` (the certificate proof) |

Two properties make that safe, and both are pinned by controls:

- **The work is withheld, not dropped.** The rows stay in the inbox with their
  cursors. This is why the filter sits on the delivery read rather than on the
  dispatch: the replacement ritual re-enrolls the *same* node id with a fresh
  certificate, and the withheld tail then replays to it in cursor order. A
  refusal at dispatch time would have destroyed that work instead.
- **It is a filter, not a refusal.** `poll` still admits on its fencing check
  and `ack`/`events` are untouched, so the session in flight is still not cut —
  it finishes and reports the work it already has, and receives nothing more.
  This is the same shape the zero-concurrency wake gate uses.

## What a replacement ENDS

Re-enrolling a node id onto a new machine is a **replacement**, and it closes the
old machine out on three fronts (`.4.1.5`). Each was left open until measured:

- **The old session.** The replacement bumps the node's lease epoch and expires
  the lease, so the replaced machine's fencing token matches nothing and its
  heartbeat is refused. ⚠️ This one matters more than it looks: the predicate
  above — *does this node hold a usable certificate?* — is satisfied by **any**
  usable certificate for that node id, **including the one the replacement just
  issued**. Without ending the lease, a replacement handed the machine it was
  replacing its session back.
- **The host.** `nodes.host_id` moves to the new host claim. A certificate
  rotation reads the SAN's host from that row, so a stale value silently
  reverted the certificate to the machine the node no longer runs on — within
  half a leaf lifetime, because rotation is automatic.
- **The incarnation.** The previous §8.1 incarnation's `valid_to` is closed.
  History is kept, never overwritten: a replaced role has two incarnation rows
  and exactly one open. An incarnation that never ends cannot be attributed
  against, which is the whole point of recording them.

⛔ None of this cuts the withheld work. The two properties are held together:
the replaced machine loses its session, and the tail still replays to the
replacement's own handshake.

The predicate is *a usable certificate today*, not *ever revoked*. The presence
view's `suspended` flag is close but is not the same question: it reads
"a revoked certificate exists and no unrevoked one does", so it correctly leaves
a replaced node unsuspended — but it never asks whether the surviving
certificate is still in date. A node whose only certificate has simply lapsed
reads `suspended: false` and is still handed nothing, because its renewal has
already stopped too.

## A captured proof cannot be replayed

Both authenticated operations — the handshake and the rotation — prove
possession of the workload key by signing a canonical set of fields. Neither set
used to contain anything that changed between requests, and the rotation's was
entirely static for a given node and certificate. So a captured request stayed
valid for as long as the certificate did, and could simply be sent again.

Driven against the unrepaired product, that meant:

| Replayed | Answer |
| --- | --- |
| A captured handshake | `200` — the replay takes a **new lease**, and the legitimate node's next heartbeat is refused `401`. It is fenced out of its own session. |
| A captured rotation | `200` — and a **second private key** for the same identity. Repeat for a third. |

Both requests now carry a `nonce`, chosen fresh by the node for each request and
covered by the signature. The server consumes it once: the first presentation
inserts it, and any later presentation of the same bytes is refused `401`.

**A nonce rather than a server challenge**, and the reasons are practical: a
challenge costs an extra round trip on every handshake and every rotation, a
timestamp-and-skew-window design would put a clock dependency on the
authentication path, and this is already the shape enrollment tokens use.

⚠️ **This refuses replays, not reconnects.** A node whose response was lost
retries with a *fresh* nonce and is served normally — including a second
rotation, which rotation's additive contract already allows. Consuming the
*certificate* instead would have been simpler and would have broken exactly that
recovery, because a retry and a replay present the same certificate.

The nonce is consumed only *after* the signature verifies, so an unauthenticated
caller cannot burn a value a legitimate node was about to use. Consumed nonces
are pruned per node on the next proof; a replay is useless once the certificate
it presents has expired, so retention outlives that by a wide margin.

⚠️ `nonce` is **required** on both requests — a request that omits it is `422`,
the same treatment `cert_der` and `proof_signature` already get. Server and node
ship together.

## A rotation in flight cannot outlive the revocation

Certificate rotation is additive — the old fingerprint stays valid until it
expires or is revoked, so a running session is never cut — and that raised a
question the design had not answered: what happens to a rotation that is already
under way when the operator revokes the node?

It used to finish. The rotation verified the proof, looked up the host and
inserted the new certificate as three separate statements, so its *decision*
("this certificate is live") and its *effect* ("here is a new live certificate")
were not atomic. A revocation that committed between them did not see the new
row, and the withdrawn node was left holding a usable certificate — which, since
both the lease renewal and the work delivery ask whether such a certificate
exists, handed it back its lease and its work.

Rotation now runs as one transaction that takes the node's row **first**, and
only then re-reads the certificate it was shown. That is the same row, in the
same mode, the revocation already takes before it changes anything, so the two
simply serialize:

| Order | Result |
| --- | --- |
| The rotation reaches the node row first | It commits a new certificate; the revocation then runs and revokes **both** identities. |
| The revocation reaches it first | The rotation waits, re-reads the certificate on the far side of the revocation, finds it revoked, and is refused `401`. |

Either way a revoked node holds no usable certificate, which is the property the
two checks above depend on.

⚠️ **The remaining honest limit.** Nothing at the transport re-checks a
certificate: the dev profile's wire is plain HTTP (see the deployment chapter's
Honest Boundaries), so a certificate's own expiry does not bound any surface
that never presents one. The database-side checks on renewal and delivery are
what carry it instead.

Filtered delivery by eligibility stays with Phase 3's directory.
