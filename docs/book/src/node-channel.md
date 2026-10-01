# The node channel

The node connects **outbound** to the control plane (`ROADMAP.md` §9.3: nodes
initiate connections; ordinary deployments expose no inbound ports). This
chapter describes the Phase 1 channel: the authenticated reconnect exchange,
how delivery stays duplicate-safe, how leases make presence observable, and
how reconciliation gates the node's schedulability.

## Transport (Phase 1)

HTTP/1 JSON over the loopback development profile, served by the control plane
(axum) and spoken by the node (reqwest):

```text
POST /v1/nodes/handshake   the authenticated reconnect exchange
POST /v1/nodes/events      node results, deduplicated per node by its own event id
POST /v1/nodes/ack         cursor acknowledgement (delivery state)
POST /v1/nodes/poll        the live delivery tail after a cursor
POST /v1/nodes/heartbeat   lease renewal
GET  /v1/nodes/presence    observable online/offline state
POST /v1/nodes/enroll      the one-time-token enrollment (`.1.2.1`)
```

Every message carries a `channel_version` (currently **6**) and rejects unknown
fields, so a forged authoritative field or a misspelling fails loudly, on both
sides. The history: version 6 added the `extensions` slot and the served range
(below, `PHASE-8.6.4.4`); version 5 the lease epoch (`PHASE-2.2.2`) and the
handshake's `nonce`; version 4 the cached-decision fields (`PHASE-2.1.5.2`);
version 3 the certificate-proofed handshake and rotation (`PHASE-2.1.2.2`);
version 2 the key-proof handshake, fencing-token leases and heartbeats
(`PHASE-1.2.2`); version 1 the cursor-resuming channel (`PHASE-0.3.2`).

### Versions and compatibility

A server serves **its own version and the one before it** (ADR-036,
`docs/adr/036-protocol-compatibility-and-extension.md`), so it can be upgraded
before its nodes: a server at version 6 serves version-6 and version-5 nodes.

- **Each request is answered in its own version.** A version-5 request gets a
  version-5 answer: `"channel_version": 5`, and only the fields version 5 has, so
  a version-5 node, which refuses fields it does not know, reads exactly what it
  always read. Version 5's schemas are kept, frozen as they were published, in
  `crates/reasonbraid-server/schema/node-channel/5/`, and a test sends a
  hand-built version-5 handshake, rotation, poll, result, ack and heartbeat to a
  version-6 server and checks every answer against them.
- **The version-6 handshake states the range** in its answer, so a node learns it
  without guessing: `"serves": {"min": 5, "max": 6}`.
- **Any other version is refused** `400 protocol_incompatible`, and the message
  names the range:

  ```text
  channel protocol version 4 is not supported; this server serves {"min": 5, "max": 6}
  ```

- **Every versioned message may carry `extensions`** from version 6: optional
  data a reader may ignore, keyed `<namespace>.<name>`, on which the server
  decides nothing and, while no key is registered as preserved, stores nothing.
  At most 16 keys, each at most 64 bytes, and 4,096 bytes of compact JSON in
  all; anything else is refused `400 invalid_extensions`, and so is the slot on a
  version-5 request, which has no such field:

  ```text
  `extensions` is not part of channel version 5; send version 6
  ```

  The slot is not part of the handshake's or the rotation's signed bytes, which
  are the same fields in both versions: an extension decides nothing, and data
  that must be authenticated belongs in the core, as a new version.

Upgrade the server first, then the nodes: a version-6 node against a version-5
server is refused `protocol_incompatible`. ⚠️ The handshake's `nonce`
([below](#a-captured-proof-cannot-be-replayed)) became a required field without a
version bump, so a node written before it is refused for the missing field
rather than as `protocol_incompatible`; ADR-036 rules it part of version 5 as
shipped, though under its rule (any change to a message's core fields is a new
version) it would have needed a version of its own.

**Enrolment is versioned from 6** (`PHASE-8.6.4.5.1`). Version 5's enrolment
carried no `channel_version` and a `key_secret`, a secret the node chose, which
the server stored and never read once the certificate proof replaced it (version
3). So an enrolment **without** a version is version 5: it must carry a
`key_secret`, which is stored as before, and may not carry `extensions`. A
version-6 enrolment carries `"channel_version": 6` and **no** `key_secret`, and
the server stores no secret for it; replacing a node at version 6 removes the
old one. A field outside the version's vocabulary is refused `422
invalid_command`, as an unknown field is: a secret in version 6, none in version
5, or `"channel_version": 5`, which version 5's enrolment never carried.

⚠️ Corrected 2026-10-01 (`SIGNOFF-REPAIR.11.78`): the handshake example below said
`"channel_version": 4` and had no `nonce`, and the result receipt said
`"channel_version": 1`; a node built from them was refused. Both are current now,
and a test parses every example on this page that carries a `channel_version` as
the message it shows.

**The messages are published as JSON Schemas**, one file per message, in
`crates/reasonbraid-server/schema/node-channel/`: `enroll-request`,
`enroll-response`, `handshake-request`, `handshake-response`, `rotate-request`,
`rotate-response`, `events-request`, `events-receipt`, `ack-request`,
`ack-response`, `poll-request`, `poll-response`, `heartbeat-request` and
`heartbeat-response`. They are generated from the types the server reads and
writes, and a test fails if one drifts from its type, so a node written without
this repository's code can be built against them (`PHASE-8.6.3.1`, ADR-036).
Version 5's are kept beside them, frozen, in `node-channel/5/`, enrolment's
among them: without a version, and with the secret.

### Every request is bounded

The node's client gives up on the control plane after fixed bounds
(`SIGNOFF-REPAIR.4.4.5.1`):

| Bound | Default | What it covers |
| --- | --- | --- |
| connect | 10 s | establishing the TCP connection |
| request | 30 s | the whole exchange, from sending the request to the last byte of the answer |

A request that passes its bound fails as a transport error, the same kind as a
refused connection, and the node answers it the same way: it reconciles. Every
call on the list above is an ordinary request (the server holds no `poll`
open), so one request bound covers them all. Before this repair the client had
no bounds: a control plane that accepted the connection and then went silent
held the node's request, and with it the node's whole work loop, for ever,
with no error to prompt a reconcile. Measured against such a server, a
handshake with the default client had not returned after 45 s; with the
bounds it fails at 30 s.

The bounds are `ChannelTimeouts`; production uses the defaults, and a test can
shorten them with `NodeChannel::with_timeouts`.

### Input the store cannot hold is refused, permanently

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

## Authentication (`.1.2.2`, certificate-proofed)

The channel is authenticated end to end with the workload certificate
(ADR-007, `PHASE-2.1.2`). A version-5 enrolment still hands the server a
secret, which it stores and never reads, and a version-6 one sends none: the
CHANNEL identity is the certificate:

1. **Enrollment** registers the node with a one-time token
   (`rb node issue-token` + `rb-node --enroll-token … --enroll-nonce …`).
   `rb-node` enrols at version 6 and sends no secret; its `--node-secret` is
   ignored with a warning and goes when version 5 leaves the server's window. A
   version-6 enrolment body:

   ```json
   {
     "channel_version": 6,
     "token_id": "tok_…",
     "node_id": "rol_…",
     "host_claim": "host-a",
     "nonce": "…the token's nonce…"
   }
   ```

   The enrollment transaction issues a short-lived (10-minute) X.509 **workload
   certificate** — CN = the node id, SAN = the token's host claim — and the
   node persists `cert.der`/`key.der` beside its journal (the server-generated
   key is dev-escrowed: the `.1.2.1` trust-store stance).
2. **The handshake carries a certificate proof** — an ECDSA signature over the
   canonical channel fields (version, node id, cursor, pending operations,
   ambiguous attempts, and a nonce the node chooses fresh for this request), made
   with the certificate's private key, plus the certificate itself:

   ```json
   {
     "channel_version": 6,
     "node_id": "rol_…",
     "last_acked_cursor": 3,
     "pending_operations": ["op_…"],
     "ambiguous_attempts": [
       { "attempt_id": "patt_…", "operation_id": "op_…" }
     ],
     "cert_der": "3082…hex DER…",
     "proof_signature": "3045…hex signature…",
     "nonce": "…a fresh value per request…"
   }
   ```

   The server verifies the leaf chains to its CA within its validity window,
   that its fingerprint is registered for THIS node (and not revoked/expired),
   and that the signature verifies — all **before any ledger fact is read**. A
   foreign, expired, unregistered, or wrongly signed certificate is refused
   `401 unauthorized` identically (no existence leak).
3. **Rotation** (`POST /v1/nodes/rotate`): the node presents its CURRENT
   certificate and receives a fresh key + certificate for the same node id.
   Rotation is additive — the old leaf stays valid until expiry or revocation —
   and the node rotates automatically when less than half the leaf's lifetime
   remains (300 s, `reasonbraid_core::LEAF_ROTATE_REMAINING_SECS`, one
   constant shared with the server), so a running session is never cut.

   **A leaf never outlives its issuer** (`SIGNOFF-REPAIR.4.1.7`). The server
   caps each leaf's expiry at the CA's own, so in the CA's last ten minutes a
   leaf ends when the CA does. With 300 s or less left, a capped leaf would be
   due for rotation the moment it was issued, so enrollment and rotation are
   refused with `500 dependency_unavailable`. The message names the CA's expiry
   and says the authority must be renewed (`SIGNOFF-REPAIR.4.1.8` owns the
   renewal). The readiness read already reports an expired CA as unready.

   **The CA is a set of generations** (`SIGNOFF-REPAIR.4.1.8.1`, decided in
   `docs/decisions/2026-09-24_the-ca-rotates-itself-with-an-overlapping-trust-set.md`).
   `server_ca` holds one row per generation. The **newest** signs every new
   leaf, and the handshake accepts a leaf chaining to **any** generation inside
   its own validity window. The window is checked by the server, since a trust
   anchor's validity is not something the chain verifier checks. So a successor
   can start issuing while the older generation's leaves keep working until they
   expire. `rb-server` loads every generation at boot.

   **The CA renews itself** (`SIGNOFF-REPAIR.4.1.8.2`). The health prober's
   `server_ca_renewal` dependency runs every 10 s. When a third or less of the
   issuing CA's life remains, it mints the next generation and the server
   switches to issuing from it in-process, with no restart. The rule is
   cert-manager's default: about four months early for a one-year CA. The
   insert happens only while the newest stored generation is still that
   server's issuer, so of several servers exactly one mints, and each of the
   others adopts it on its next probe. If renewal is due and fails, the
   dependency reads `down`.

   **A rotated identity is written to disk before it is used** (`.4.2.9`): the
   node persists the fresh certificate and key beside its journal, in the same
   two files it loads at start, so a rotation survives a restart. Until it did,
   a node that rotated and restarted came back holding the superseded
   certificate — usually harmless, because it simply rotated again on the next
   handshake, but a node that stayed down until that certificate expired could
   not rotate at all (rotation requires a usable certificate) and had to be
   re-enrolled by an operator.
4. **A successful handshake issues a lease**: a fresh random **fencing token**
   and an expiry 60 s out **on the database's clock**, plus a bumped **lease
   epoch** (`.2.2`). The token is
   the channel's credential from then on: `events`, `ack`, `poll`, and
   `heartbeat` all carry it AND the epoch it was issued under, and only the
   latest handshake's pair is accepted — a second handshake **fences** the old
   token, and a write or renewal from the fenced epoch matches nothing (a stale
   process that missed the rotation can neither write nor extend the lease it
   lost).
5. **Heartbeats renew a LIVE lease** (`POST /v1/nodes/heartbeat`, the node
   heartbeats every ~15 s). A fenced token, a stale epoch, or an expired lease
   is refused; only a fresh handshake — a new certificate proof — restores the
   channel. A heartbeat racing a newer handshake loses: its renewal carries the
   epoch it verified, and the write matches no row once the rotation lands
   (`.2.2` — the last writer is never a stale one).

   **Every one of those conditions is part of the WRITE, not a check before
   it** (`.4.2.3`). The renewal is a single `UPDATE` whose `WHERE` names the
   node, the epoch it verified, the lease's own expiry and the certificate's
   liveness, so nothing can change between the decision and the effect. A
   heartbeat whose admission check passed and whose write was then delayed —
   behind a lock, a saturated pool, or simply the scheduler — cannot revive a
   lease that reached its expiry in the meantime: the node is told the lease
   expired, and the answer is the same one it gets when the expiry is already
   past on arrival.

   **One clock owns the lease, end to end** (`.4.2.3.1`). `lease_expires_at` is
   both *written* and *compared* by the database: the handshake and the renewal
   compute it as `now() + TTL` inside their own statements, `online` is derived
   from it on that clock, and every admission check compares it there too. So the
   60 s is the TTL a node actually gets rather than a nominal figure — it used to
   be written from the server process's clock and read from the database's, which
   made the real duration 60 s plus whatever the two disagreed by. A renewal can
   never succeed for a node the presence surface simultaneously reports
   `offline`, and the renewal's single `now()` both checks the old expiry and
   grants the new one, so the check and the grant share one reading of one clock.
6. **A renewal also requires a usable certificate.** Extending a lease is the
   one channel operation that asks whether the node is still trusted: if the
   node holds no workload certificate that is both unrevoked and unexpired, the
   heartbeat is refused with a message that says so, distinct from a fenced
   token — because re-handshaking fixes a fenced token and cannot fix a
   withdrawn credential. Poll, ack and events deliberately do **not** ask for
   ADMISSION — they still answer on the fencing token alone — but `poll`'s
   delivery asks the same question before it hands over any row, so a node that
   may no longer extend its lease is handed no further work either; see
   [Revocation and a running session](#revocation-and-a-running-session).

## Presence and leases

`GET /v1/nodes/presence?node_id=…` exposes one node's observable state **to a
caller in that node's own tenant**:

```json
{ "node_id": "rol_…", "online": true, "last_seen_at": "…", "lease_expires_at": "…" }
```

**Who may call it.** The request carries the dev-profile
`x-reasonbraid-principal` header, and the tenant is derived from that principal —
a principal belongs to exactly one tenant, so there is nothing to name in the
query string. A request with no principal is `401 unauthenticated`; a principal
enrolled in no tenant is `403 unauthorized`. ⛔ A node belonging to **another**
tenant answers `404 unknown_node` — the same answer a node that does not exist
gives, so the surface never reveals which node ids are real. This read is scoped
to a single node the caller already names; the tenant-wide enumeration is
`GET /v1/admin/nodes/presence?tenant_id=…`, which additionally requires a
`tenant_admin` grant (see [Authority](authority.md)). Each row there also carries
the node's `region` (its host's, or the site's home region when the host was never
placed), `route` (`open` or `closed`) and `route_refusal`, which names why a closed
route refuses. The route is decided by the same check dispatch asks, so a node shown
`closed` is one no work is handed to (see [site authority](site-authority.md)).

`online` is **derived from the lease expiry clock** — the database's, the same
one that wrote the expiry — never a stored flag, so a crashed process cannot
leave a stale `online` row behind: within one TTL of its last heartbeat the node
is observably `offline`. An unenrolled node is a typed
`404 unknown_node`, not a fabricated `offline`. The fencing token itself is
never exposed by the presence surface (presence is an observability fact; the
token is a credential).

## Reconnect and cursor resume

The node is authoritative for what it **durably holds**. On reconnect it proves
its key and reports its resume facts (above). The server replies with every
command after `last_acked_cursor` (the replay tail), plus reconciliation
guidance and the fresh lease:

- **directives** — one per ambiguous attempt: `adjudicated` when the server
  holds **this node's** receipt for the operation's event (the node marks the
  attempt `reconciled`), `needs_adjudication` otherwise (the attempt stays
  visibly `outcome_unknown` — bounded, never silently retried).
- **known_events** — **this node's** server-held receipts for its pending
  operations, so a result whose acknowledgement was lost is not re-sent.

Both answers are read from the node's own receipts and never from another
node's. Operation ids are chosen by each node and the server never namespaces
them, so a receipt node B holds for an operation id says nothing about node A's
attempt under the same id — it must not close A's attempt, and it must not be
disclosed to A (`SIGNOFF-REPAIR.4.3.1`).
- **fencing_token + lease_expires_at** — the new lease (see above).
- **offers_pending** — how many open recruitment calls, inside their join
  window, are offered to this node's role and unanswered by it
  (`SIGNOFF-REPAIR.5.3.5.1.1`). A notification, never work: an offer has no
  admission and nothing to run, so it does not ride the inbox; the node reads
  the offers as its role with `GET /v1/calls/offered`, and the reference node
  says so on its log when the count is positive. A node that is no role's node
  reads zero.

A node that reports a cursor ahead of the server's ledger is **refused** with a
typed error: its journal saw commands this server cannot reproduce.

The ledger the node is measured against is its **durable high-water mark** —
one row per node (`node_inbox_cursors`, migration `0103`), bumped by every
writer in the statement that reads it — and not the highest cursor that
happens to remain in its inbox. Until `SIGNOFF-REPAIR.4.3.2` it was the
latter: the retention prune deletes delivered rows, the top of the ledger
included, so a node that had acknowledged up to N and then had those rows
pruned was refused `cursor_ahead` at every handshake, poll and ack, and every
row enqueued or replayed afterwards took a cursor ≤ N that its `cursor > N`
replay never offered — hidden work, held against the backlog cap. The mark
never goes down: pruning removes rows, never numbers.

### What stops the work loop, and what does not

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

## Ambiguous attempts on the operator surface

An attempt is **ambiguous** when the node crossed the dispatch boundary and never
recorded a result, so the provider call may or may not have happened. The node
reports every such attempt at each handshake. Until `SIGNOFF-REPAIR.4.6.1.1`,
the server answered the node and kept nothing, so an operator who could not
reach the node could not see what was open.

Each handshake now records its answer (migration `0087`), one row per node and
attempt:

| the handshake… | the row |
| --- | --- |
| reports the attempt, and the server holds no receipt | **open** — inserted, or refreshed: `report_count` goes up, `first_reported_at` stays |
| reports it, and the server now holds **this attempt's own result** | closed `adjudicated`, with that receipt as the evidence |
| no longer reports an open attempt | closed `resolved_by_node` — the node's journal settled it itself, for example with a proven status lookup |
| reports it again after it was closed | re-opened as a new episode |

An attempt the server can adjudicate on its **first** report was never open to
anyone, so it leaves no row. Closed rows are kept, with how they ended.

⛔ **The receipt that adjudicates is the attempt's own `work_result`** — one
whose payload names the attempt — and never any event the server happens to
hold under the operation (`SIGNOFF-REPAIR.4.4.1`). Until that repair any such
event counted: a node that refused an unauthorized retry of an ambiguous
attempt reported a dead letter under the same operation, and at its next
handshake that dead letter was read back as the receipt, closing the ambiguity
with no evidence for it at all; a later attempt's result did the same.

```text
GET /v1/admin/nodes/ambiguous-attempts?tenant_id=ten_…
```

The route returns the **open** rows for the tenant's nodes, together with the
safe resolution actions from
`docs/runbooks/provider-outage-ambiguous-charge.md`. It uses the own-tenant
inspection gate, like `GET /v1/admin/nodes/presence`: the caller needs
`tenant_admin` over that tenant, another tenant's administrator gets `403`, and
both answers carry `x-reasonbraid-authorization`.

```json
{
  "tenant_id": "ten_…",
  "attempts": [
    {
      "node_id": "nod_…",
      "attempt_id": "patt_…",
      "operation_id": "op_…",
      "reason": "no server receipt for attempt patt_… of operation op_… — provider proof or operator adjudication required",
      "first_reported_at": "2026-09-22T19:02:11.412+00:00",
      "last_reported_at": "2026-09-22T19:04:37.905+00:00",
      "report_count": 2
    }
  ],
  "safe_actions": [
    { "action": "provider_status_lookup", "who": "the node's operator", "effect": "…", "available": true },
    { "action": "reask_with_allow_possible_duplicate", "who": "the tenant's administrator",
      "effect": "… POST /v1/nodes/replay with allow_possible_duplicate and a reason …", "available": true },
    { "action": "close_with_unresolved_register", "who": "the thread's human", "effect": "…", "available": true }
  ],
  "never": "re-fire the provider call to check: it can charge twice",
  "runbook": "docs/runbooks/provider-outage-ambiguous-charge.md"
}
```

⚠️ **Every action says whether it can be taken today** (`SIGNOFF-REPAIR.4.4.7.1`).
The re-ask with the possible-duplicate flag used to be listed as though it
could be taken, while nothing set that flag. Since `SIGNOFF-REPAIR.4.4.7.2` it
is the tenant administrator's possible-duplicate replay
([authority](authority.md#replaying-with-the-possible-duplicate-authorization)),
and every action on the list is available.

⚠️ **The first three actions are not server verbs.** Each is taken where its
authority lives. A status lookup runs on the node, and the node's next handshake
then closes the row. A re-ask, or an honest close, is a decision for the
thread's human. The response lists who takes each action for that reason. It
also states the one thing never to do, because that is the tempting one.

### An operator adjudicates (`SIGNOFF-REPAIR.11.4.7.2.1.5.5`)

§11.3 names a fourth way an `outcome_unknown` attempt ends: a human
adjudicates it. Until this repair that had no path — the node reconciled only
on a server receipt, and the surface above offered no such action. Now the
tenant's administrator asserts what the attempt did, with a reason:

```text
POST /v1/admin/nodes/ambiguous-attempts/adjudicate
```

```json
{ "tenant_id": "ten_…", "node_id": "nod_…", "attempt_id": "patt_…",
  "verdict": "failed_known",
  "reason": "provider console shows no request for this operation" }
```

| `verdict` | means |
| --- | --- |
| `completed` | the provider call happened: the charge stands, the result is lost, and the thread's human decides what next (a re-ask with `allow_possible_duplicate`, or the honest close) |
| `failed_known` | it did not happen: nothing was charged, so a re-ask carries no duplicate risk. The re-ask is the thread human's; the node re-runs nothing by itself — the retry policy treats a `failed_known` attempt as terminal |

The verb is admitted under `tenant_admin`, runs in one shared-guard
transaction, and writes an administrative effect (`node_attempt_adjudicate`)
like every other node administration; the response carries the
`x-reasonbraid-authorization` receipt. It **records** the verdict — it does not
apply it. The node owns its journal: at its next handshake it receives the
verdict as an `adjudicated` directive whose evidence names the admission, lands
the attempt **on the verdict** — `completed` or `failed_known`, with the
admission stored as the attempt's evidence — and only then does the row close
`adjudicated`. Until `SIGNOFF-REPAIR.4.4.1` the node flattened every directive
to `reconciled` and kept no evidence, so an operator who ruled `failed_known`
found `reconciled` in the journal. A verdict the node does not know leaves the
attempt open rather than closing it. Until
then the row stays **open** and the listing shows `operator_verdict`,
`operator_reason` and `adjudicated_at` beside it, so an operator can see a
decision the node has not yet taken. A second verdict on the same open row is
refused `409 invalid_transition`; an attempt that is not open, or whose node is
another tenant's, is `400`; an unknown verdict is `400`.

From the CLI: `rb inspect ambiguous --as alice` (add `--json` for the raw
response). There is no CLI verb for the adjudication yet; the route is the
surface.

## Delivery state

Every inbox row carries a **derived** delivery state, returned by
`GET /v1/nodes/inbox` and by the MCP `list_inbox` tool. It is derived from the
columns the channel already writes — never stored in parallel — so it cannot
drift from the facts it describes.

```text
queued → offered → transport_received → consumed
                          ↘ expired / revoked / dead_lettered
```

| State | Means | Derived from |
| --- | --- | --- |
| `queued` | the row exists and the server has not yet handed it to a transport | no offer and no acknowledgement recorded |
| `offered` | **a response carried the row** — the server put it on the wire and the node has not confirmed holding it | `offered_at` set |
| `transport_received` | **the node process durably holds the command** — it has journalled it. The agent has not read it and has not acted | `acknowledged_at` set |
| `consumed` | the agent acted: a work result came back for this command | `acknowledged_at` set **and** a `work_result` event **from this node** for the command id |
| `revoked` | the command's authority was **withdrawn**: the grant that admitted it has been revoked | the admitting grant's `status` is no longer `active` |
| `expired` | the command's authority **lapsed**: the grant that admitted it reached its own expiry | the admitting grant's `expires_at` has passed |
| `dead_lettered` | the row was quarantined; the quarantine **is** the dead letter | `quarantined_at` set |

**A refused result is `consumed`, and the inspection says it was refused**
(`SIGNOFF-REPAIR.4.4.2.1`). The ladder records delivery: `consumed` means the
agent's result came back. What the control plane then *did* with that result is
a second fact, and each inspection row carries it as `result_refusal`. It is
`null` when the result was applied, or when none has come back yet. When the
fold refused the result, it holds the code and message the fold stored, for
example after the thread closed while the node held the work:

```json
{ "command_id": "work_evt_…", "delivery_state": "consumed",
  "result_refusal": { "code": "invalid_transition",
                      "message": "invalid Thread transition: `closed` -(contribute)-> rejected" } }
```

Before this repair an applied result and a refused one read the same. The
refusal was stored and reached the node (`SIGNOFF-REPAIR.4.4.2`), but an
operator had no way to see it. `GET /v1/nodes/inbox` and the MCP `list_inbox`
tool share the one inspection, so both carry the field.

**A finished item is never dead-lettered** (`SIGNOFF-REPAIR.4.4.8`). A node
reports a dead letter when its retry gate refuses an item: the retry budget is
exhausted, the provider failed definitively, the outcome is unknown and
unauthorized, or the payload cannot be read. A *completed* attempt is not a
refusal. The gate calls it **settled**, and the node sends nothing more for it.
The server holds the same line on its own: a dead-letter report for a row whose
`work_result` this node already delivered (found by the command the result
names) is a receipt with no effect, and the row is not quarantined. Before this
repair every successful item was reported *the attempt is terminal* one poll
after it succeeded. Because the quarantine outranks every other state, it
then read `dead_lettered`.

**`consumed` is found by the command the result names** (`SIGNOFF-REPAIR.4.4.9`,
`migrations/0105`). The rung looks for a `work_result` from this node whose
payload names the row's command, which is what the fold and the dead-letter
guard read too. From `0021` until this repair it looked for a result whose
*operation id* was the command id. A node's operation ids are its own (`op_…`),
so no real node's result ever matched: a delivered row read
`transport_received` for good. Because capacity counts the same rung (next
section), every finished item also stayed **in flight**. A node that had
completed as many items as its declared concurrency was handed nothing more
until the retention prune removed the rows. The controls that asserted
`consumed` had built their result events by hand with the command id as the
operation id, a shape no node sends. They now use a node's shape, and a real
node's delivery is asserted end to end.

**An event the server cannot use is stored and changes nothing else.** A result
naming a command this node's ledger does not hold under the tenant, a dead-letter
report with no reason, and a result for work that is not thread work are each
kept as the node's event, and their receipt still says `accepted`: it is a
transport receipt, as the next paragraph says, not a statement that anything was
applied. The node's own reports always carry what the fold needs, so this
reaches only a node that is not running this project's code
(`SIGNOFF-REPAIR.11.48`, decided rather than repaired).

⚠️ **`transport_received` is not an acknowledgement, and the two words are kept
apart on purpose.** `ROADMAP.md` §10.6 states it directly — *transport receipt
does not mean an agent read or acted* — and a client that reads a receipt as an
acknowledgement will skip a re-offer it should make. This field published
`acknowledged` for that fact until `migrations/0075`; the
reason is recorded in
`docs/decisions/2026-09-19_a-transport-receipt-is-not-an-acknowledgement.md`.

### The offline backlog is capped

A node's **backlog** is what it holds undelivered — the `queued` and `offered`
rungs above. §10.7 names a *maximum offline backlog*, and since
`SIGNOFF-REPAIR.11.4.7.2.1.5.3.3` the server keeps it: a node already holding
**64** undelivered rows (the development-profile shape, not a measured figure)
is handed nothing more. The command that would have handed it — a role
accepting an invitation, a challenge that would send a revision to the author's
node — is **refused and rolled back** rather than landed without its work, so
an invitation still exists iff its work does. The answer is a `429
storm_control`, recorded like every storm control under the control
`offline_backlog` with the node's cap and the thread named, and listed by
`GET /v1/admin/storm-refusals`. A retry re-validates: once the node has taken
some of its work, the same command lands.

The operator sees the pressure before the refusal: every row of
`GET /v1/admin/nodes/presence` carries `"backlog": {"undelivered": n, "cap": 64}`
beside the presence state.

### A command cannot outlive the authority that admitted it

`expired` and `revoked` are the two ways an undelivered command's **authority**
can end — by the passage of time, and by an act. Both are derived from the grant
the command was admitted under: every inbox row carries the admitting
authorization record (`authz_ref`), and every *allowed* record names a grant.

Neither state introduces a number. **The ceiling on how long an undelivered
command may wait is the admitting grant's own `expires_at`** — a bound the
issuing tenant already set when it issued the grant. Before `migrations/0076` a
command queued for a node that never came back was held forever: the only
removal path the server has is the operator prune, and that then deleted
*delivered* rows only. It now also removes rows that reached `expired`, aged by
the grant's own expiry and reported as their own class, and rows that reached
`revoked`, aged by the instant of the revocation — see
[Administering a node's inbox](authority.md). Each class is aged by its own
clock, and a revoked row whose grant predates the audit record that would date it
is retained.

⛔ **A row in either terminal is withheld from delivery, and that is what keeps
the terminal terminal.** The handshake replay and the poll read the tail through
one function, and it now skips rows whose authority has ended. Without that, a
revoked row could still be delivered and acknowledged back into
`transport_received` — a terminal the row had left.

⚠️ **Withheld is not deleted.** The row stays, with its state visible at
`GET /v1/nodes/inbox` and through the MCP `list_inbox` tool, so an operator can
tell a command that expired while its node was away from one that never existed.
That is the same distinction the directory draws between an *offline-known* node
and an unknown one, one level down. The reasoning is recorded in
`docs/decisions/2026-09-20_a-command-cannot-outlive-its-authority.md`.

### Offered, and why the instant does not move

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

## Duplicate safety

The server replays, the node's journal deduplicates:

- a duplicated command never creates a second local operation (`operations` is
  keyed 1:1 on the command id), and
- a re-emitted event carries its **original id**, so the server's
  event-receipt key — **the node and the event id** — turns redelivery into a
  duplicate, never a second event.

⛔ **The receipt key names the node because event ids are node-chosen.** The
server never namespaces them, so two nodes can legitimately emit the same id
for two different events. Until `SIGNOFF-REPAIR.4.3.1` the event id alone was
the key: a node recording an id first made another node's own event under that
id `accepted: false`, and since a duplicate applies no domain effect, that
node's result was never folded. Dedup is per node — a node's re-emission of its
own id is the duplicate; another node's use of it is that node's first receipt.
Stored receipts were not rewritten by the change; the key was widened.

**Every channel WRITE re-checks the lease inside its own transaction** with the
lease row locked, so a session fenced by a newer handshake cannot ride an
admission check into a write: `events` since `.2.2`, the lease renewal since
`.4.2.3`, and `ack` since `.4.2.4`. This matters most for `ack`, because
acknowledgement is what makes an inbox row terminal — and a terminal row is
what the retention prune below is allowed to delete. A stale acknowledgement
would therefore make work the *new* session is still holding eligible for
deletion, leaving the node's ledger and the server's permanently disagreed.

⛔ **An acknowledgement covers a range, and the tail does not.** `ack` names a
cursor and marks every row up to it; the replay tail withholds rows the node
must not receive. Those two disagree, so a plain `cursor <= N` would record
*the node durably holds this command* for a command the node was never handed —
and the retention prune would then be entitled to delete it.

**The acknowledgement therefore marks exactly the rows a response carried**: the
ones with a recorded offer. Until `migrations/0078` the channel had no such
record and used a proxy — *skip the rows the tail withholds for a reason about
that row, a quarantine or authority that has ended* — evaluated at the moment of
the ack. That proxy was wrong in both directions:

- it **under-recorded**: a row offered and then quarantined was skipped although
  the node demonstrably held it, so the receipt was lost and the row
  re-delivered;
- it **over-recorded**, which is the direction that destroys work. A cursor is a
  number the node supplies, bounded only by the server's own high-water mark, so
  a node can acknowledge past a row this tail never offered it — one enqueued
  after its last poll, for instance. Such a row is neither quarantined nor
  authority-ended, so the proxy accepted it, and undelivered work became
  eligible for deletion.

⚠️ The two *per-node* reasons a tail can be empty — no usable certificate, or a
profile declaring zero concurrency — describe the node's standing now rather
than whether a row was carried, and they never suppress a receipt. Keying on the
recorded offer is exactly the distinction the old proxy was reaching for: a row
carried before the node lost its certificate keeps its receipt, and a row never
carried never gains one.

⚠️ Rows enqueued before `migrations/0078` carry no offer record, and that NULL
means *not offered since the migration* — never *never offered*. It costs them
nothing: a row with no acknowledgement is still in the tail, so the node's next
poll offers it, records the offer, and the next acknowledgement receipts it.

⚠️ **One consequence worth knowing.** A row offered, then revoked, then
acknowledged now earns a true receipt. Its delivery state still reads `revoked`
— the act is the more informative answer to *why was this never completed* —
while the retention prune ages it as a delivered row, by the receipt, rather
than by the revocation instant. Both are right for the question each answers.

`poll` deliberately keeps the plain check and is **not** wrapped, because it
writes nothing: it reads the cursor, the replay tail and the revocation epoch,
and a fenced session that receives a stale tail leaves no trace — the rows stay
in the inbox and replay to whoever holds the lease. An in-transaction
re-verification there would buy a lock on every delivery poll and no invariant.

## The wake gate: three declarations hold delivery

A role's profile may declare an `availability` block. The delivery path
evaluates it **once, before it reads the node's tail**, and holds work — the
rows stay `queued`, none is marked `offered` — when any of these is true
(`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2`; the zero case is `.4.2.10`'s drain switch):

| declaration | holds when | format |
| --- | --- | --- |
| `concurrency` | it is **exactly zero** — the role is winding down; presence reads `draining` | an integer, zero or more |
| `wake_policy` | it is `manual_only` — the role is woken by no delivery and never initiates on its own; it acts through a client that is already running (§11.6's MCP active-client path) | `auto` (what an absent field means) or `manual_only` |
| `operating_hours` | the server's clock, in UTC, is **outside** the window | `HH:MM-HH:MM`, UTC; may wrap midnight (`22:00-06:00`); start inclusive, end exclusive |

The same evaluator gates `POST /v1/threads/auto`, so a role that may not be
woken may not wake itself either — the refusal there is a `403` that names the
hold in the same words.

Two things are deliberately narrow:

- **The hold is a filter, not a refusal.** The in-flight session is not cut:
  `poll` still admits, `ack` and `events` are untouched, so the node finishes
  and reports what it already holds. It simply gets no more — the same shape
  revocation uses.
- **Anything undeclared admits.** A profile with no `availability` block, no
  `concurrency` key, or no profile at all (the common case for a plain node)
  delivers. A stored *negative* concurrency also delivers: the drain switch
  tests for exactly zero, and the write now refuses the value, so it can only
  be a legacy row.

  ⚠️ A profile written without the block is **stored** with
  `"availability": null`, and until `SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2.3` the
  delivery path read that `null` as a block it could not parse and held the
  role as *unreadable* — so **every role that had written a profile but
  declared no availability was handed no work**, while its presence read
  `available`. Presence and delivery now read the stored block through one
  function, so they cannot disagree about it again.

⛔ **The write refuses a format the evaluator could not read** — `400
invalid_command` naming the field — and a value that nonetheless reaches the
store (a row written before the formats existed, or edited by hand) **holds the
role, fail-closed**, until the profile is written again. Until this repair
`operating_hours: "never"` was stored verbatim and gated nothing.

⚠️ **What the node does not evaluate yet, and why** (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.4`).
ROADMAP §11.5 also lists required tools, adapter health, billing route and
notification controls. Fan-out caps, two quotas, quiet hours and command
quarantine exist; the rest wait on a fact that does not exist in this build: a
job carries no tool requirement, the adapter contract has no health check and
`rb-node` runs only the test adapter, nothing names a billing route, and a call
has no urgency class to coalesce by. Each is recorded with the condition that
reopens it rather than evaluated over an invented value.

⭐ **A positive number is a delivery limit** (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2.2`).
Declaring `concurrency: 2` means the node is handed at most **two minus what it
already holds**: the tail is cut at that budget, only the rows actually handed
over are marked `offered`, and a node holding two receives nothing until it
finishes one. *Holds* is the ladder's `transport_received` rung — the same count
that makes presence read `busy` below — so `busy` and *handed nothing* are one
fact rather than two opinions. Until this repair the number decided presence
only, and a node that declared two was handed a third row.

| the node declares | it holds | the next poll hands it |
| --- | --- | --- |
| nothing | anything | the whole tail |
| `2` | 0 | at most 2 rows |
| `2` | 1 | at most 1 row |
| `2` | 2 | nothing — presence reads `busy` |
| `0` | anything | nothing — presence reads `draining` |

## Presence has seven states, and `busy` and `held` are two of them

`ROADMAP.md` §10.2 says a role can be `available`, `busy`, `draining`, `held`,
`offline`, `suspended` or `unknown`. Until `SIGNOFF-REPAIR.11.24.1.2` the
deployment could report five: `busy` was published in the vocabulary and no
input could ever produce it, so a client branching on §10.2's states had one
branch that was unreachable. `held` is the seventh, added by
`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2.1` with the roadmap amended in the same
commit, for the opposite defect: a role that is enrolled, leased and
deliberately not woken — `wake_policy: "manual_only"`, or outside its
`operating_hours`, or a stored availability block the evaluator cannot read —
was handed nothing by the replay and still read `available`. It now reads
`held`, and every presence read carries `hold` beside the state naming why:
`manual_only`, `off_hours` or `unreadable` (and `draining` for the drain
switch, whose state stays `draining`). A client that reads only `state` sees
the honest state; one that reads `hold` sees the reason; a matching
expression that wants held roles lists `held` in its `presence_states`, and
the default (`available` only) does not. The alternatives were weighed: reading
`draining` would have lied (the book defines it as winding down), and keeping
`available` with a reason field would have kept the lie in the one field every
client reads.

`held` sits **below `draining` and above `busy`**, by the durability argument
below: a policy hold is a declaration about the role, like zero capacity and
unlike the count of what it holds this instant.

`busy` means **at the capacity the profile declared**: the node holds as many
commands as it said it can take. *Holds* is the inbox ladder's own rung —
`transport_received`, the node durably has the command and has not finished it
— so every exclusion comes from that ladder rather than from a list:

| a row that is… | counts as in flight? | because |
| --- | --- | --- |
| `consumed` | no | a work result came back; the work is done |
| `dead_lettered` | no | quarantined, so it will never be worked — counting it would hold the node at capacity forever |
| `revoked` · `expired` | no | withheld from delivery; the node will not be given it |
| `offered` | no | put on the wire and **not** confirmed held; counting it would leave a node with a lossy connection permanently busy |
| `queued` | no | never handed to a transport |
| `transport_received` | **yes** | the node holds it and has not finished |

⛔ **`draining` outranks `busy`.** A node declaring `concurrency: 0` satisfies
both readings of *cannot take work*, and the precedence chain sorts by how
durable the fact is: no enrolment row, then a revoked certificate, then a lapsed
lease, then a **declaration**, then a **measurement of this moment**. A node
declaring no capacity is deliberately winding down, and reporting `busy` would
tell a caller to wait for capacity that is not coming back on its own.

⚠️ A node that declares **no** concurrency at all never reads `busy`, however
much it holds. It never said what it can take, so there is no limit to be at.

### A re-delivery may change what the node may risk, never what it does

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

### A completed result and its event are written together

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

## Schedulability gate

A node is `Offline → Reconciling → Schedulable`, and it becomes `Schedulable`
**only** after the full handshake round-trip is applied: crashed attempts
classified, replay journaled, directives applied, pending results re-emitted
(or acknowledged as known), cursor acknowledged on both sides. Any failure
drops the node back to `Offline`; retrying the whole protocol is always safe
because every step is idempotent.

Until the node is `Schedulable`:

| What is attempted | What happens |
| --- | --- |
| A dispatch of delivered work | **Refused before the provider is reached** (`SIGNOFF-REPAIR.4.4.4.2.2`). The retry gate and the cached-decision gate still run first, since they decide from journaled facts alone. Nothing is journaled for the refusal, the item waits untouched, and the worker reports `NotSchedulable`. |
| A new event (`emit_event`) | Refused with `NotSchedulable`. |
| Delivering a work result the journal already holds | Deferred, not refused: the result stays pending and the reconcile delivers it (above). |

`rb-node` answers a `NotSchedulable` refusal the way it answers a lost
channel: it reconciles and resumes, rather than exiting and abandoning the
work it declined to start. The log reads:

```text
worker: nod_… is not schedulable; the dispatch of cmd_… waits for the reconcile
rb-node: worker node error: the node is not schedulable yet — reconcile first — reconciling
rb-node: reconciled
```

Before this repair a node whose reconcile had failed still dispatched: it
paid the provider for work it could not yet deliver.

## Inbox hardening (`.1.2.3`)

Two operator actions harden the per-node inbox (both on the control API,
`tenant_admin`-authorized and audited — `rb node …` verbs in the CLI chapter):

- **Quarantine** (`rb node quarantine --node … --command … --reason …`): the
  row is marked quarantined WITH its reason, and the replay/poll paths skip it
  from then on — a quarantined command is **never re-delivered**, whatever
  cursor the node reports. The reason is stored with the row, so the skip is
  explainable. A node that received the command before the quarantine may
  still return a result: quarantine controls *delivery*, not result
  application.
- **Retention** (`rb node prune --node … --min-age-seconds …`): deletes
  DELIVERED rows older than the window — an explicit, measured operator action
  (the response reports `before`/`deleted`/`after`), never a background sweep.
  Pruning never moves the node's cursor: rows enqueued or replayed afterwards
  are numbered above everything the node has acknowledged
  (`SIGNOFF-REPAIR.4.3.2`).
- **Inspection** (`rb node inbox --node …`): every row's delivery +
  quarantine facts, in cursor order — **for the tenant you name, and only that
  tenant**. The inspection is admitted on the tenant in the request, which
  proves you administer *that tenant*; until `SIGNOFF-REPAIR.3.5.3` it then
  selected rows by node id alone, so an administrator of any tenant read
  whatever rows the node held. Measured before the repair: a foreign
  administrator received another tenant's command ids, thread ids, delivery
  state and payloads. The select now carries the admitted tenant, so naming a
  node outside your tenant returns an **empty** row list rather than a refusal
  — existence is not leaked across the boundary (§9.8 `scope_hidden`).
- **Revocation** (`rb node revoke --node … --reason …`, `.1.3.1`): marks the
  node's ACTIVE workload certificates revoked — the certificate-proof
  handshake refuses them at the next crossing (401) and presence reads
  `suspended` whatever the lease says. The live lease is not cut: suspension
  gates re-entry, it does not rewrite the running session. What that costs, and
  what bounds it, is below.

### Revocation and a running session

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

### What the tail still receives — nothing new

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
  dispatch: the replacement ritual re-enrols the *same* node id with a fresh
  certificate, and the withheld tail then replays to it in cursor order. A
  refusal at dispatch time would have destroyed that work instead.
- **It is a filter, not a refusal.** `poll` still admits on its fencing check
  and `ack`/`events` are untouched, so the session in flight is still not cut —
  it finishes and reports the work it already has, and receives nothing more.
  This is the same shape the zero-concurrency wake gate uses.

### What a replacement ENDS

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

### A captured proof cannot be replayed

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

### A rotation in flight cannot outlive the revocation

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

## Ordering a node result against an authority change

A node-emitted `work_result` folds into its thread through the same
claim → authorize → validate → apply flow a CLI command rides, so it needs the
same ordering against a tenant authority change that
[a thread command has](annex-authority.md#ordering-a-thread-command-against-an-authority-change).

The fold's idempotency key is the **work item's identity: the node and its
inbox command id**, never the command id alone (`SIGNOFF-REPAIR.4.3.3`).
Command ids are unique per node, so two nodes in one tenant may hold one id —
two work items that share a name — and each is owed its own fold. Until this
repair the claim was keyed on the tenant and the command id, so the second
node's result met the first node's claim, was stored as a rejection and lost.
A node re-emitting its own result under a new event id still replays the
stored outcome. The same rule binds the `consumed` rung above: only this node's
own receipt consumes this node's row.

`POST /v1/nodes/events` now takes the tenant's authority guard **first** — before
the node's lease row, before the receipt, before the idempotency claim and before
every domain lock. The tenant comes from the inbox row the result names, read by
a plain lookup that takes no lock, so the guard is genuinely the first lock the
transaction holds and there is no order to invert. The mode is *shared*: results
from different nodes in a tenant still run concurrently, while a revocation's
*exclusive* mode fences every result that has not already passed that point.

This is an ordering that previously did not exist at all, rather than a race
window that has been narrowed.

The decision time is **database** time sampled after the guard and the
idempotency claim have both waited, so authority that ended while a result queued
is evaluated as it stands after the wait. Every effect the fold performs — the
work command lookup and the dead-letter quarantine — names the guarded tenant in
its own SQL, so a row that changed between the pre-lock lookup and the guarded
read matches nothing instead of being applied under a guard that does not cover
it.

| Order | Result |
| --- | --- |
| A revocation holds the exclusive guard when a result arrives | The result waits, then evaluates against the revoked authority. |
| A result holds its shared guard when a revocation arrives | The result commits; the revocation applies to what follows. |
| Authority ends while a result waits | The post-wait database time sees it ended, and the fold is refused. |
| Two results in the same tenant | Both hold the shared guard; neither blocks the other. |
| A result in an unrelated tenant | Unaffected — the guard is per tenant. |
| An ordinary channel receipt with no work command | No tenant-bound effect, so no guard: the receipt records and nothing else changes. |

An event with **no tenant-bound effect** takes no guard at all. That is the
common case for plain channel traffic, and it keeps the ordering from becoming a
toll on every message the channel carries.

### A rejected result and a failed one are different answers

A **rejected** application is a committed fact: the node did emit the event, so
its receipt commits, and the refusal is stored as the work command's idempotent
result. `accepted: true` means *this event id was new for this node*, not *the
work applied*.

A **storage failure** is not. It aborts the transaction, so the handler's COMMIT
would be executed as a ROLLBACK — and the handler used to answer `accepted: true`
for a receipt that was never written, which the node would then never re-emit.
The transaction's health is now probed before the commit, exactly as the tenant
guard's own runner does, so a discarded error cannot be reported as success: the
request fails with `dependency_unavailable`, nothing is written, and the node's
redelivery is free to try again.

⭐ **A refused result is settled, and the node is told** (`SIGNOFF-REPAIR.4.4.2`).
The provider ran whatever the domain then decided, so the usage the node reports
is spend: every refusal that follows the idempotency claim settles the work
item's reservation exactly as an applied result does. Until that repair only the
applied path settled, so a refused result's reservation stayed `active` until it
expired and the ceiling then read its missing usage as nothing — the spend was
charged nowhere. The reservation settled is the one the **server** put on the
work item, never an id the node's payload names. And the receipt now says so:

```json
{ "channel_version": 6, "accepted": true,
  "refused": { "code": "unauthorized", "message": "authorization denied (…): …" } }
```

`refused` is present only when the event was a work result the server declined
to fold; it is absent on a plain receipt, an applied result and a redelivery.
The node journals it on the event (`rb-journal` shows the schema at version 5)
and says so on its log. ⚠️ A redelivered event (`accepted: false`) carries no
`refused`, so a node that died between sending a result and recording the
refusal does not learn it on the re-emission; the refusal stays durable on the
server as the work item's stored result.

Node credential and lease proof, partial-result handling and the budget
settlement guarantees keep their own repair owners; an authority guard does not
fix those mechanisms.

## Cached decisions (`.1.5.2`, ADR-008)

The node caches exactly one class of decision: the server's **admission
decision** that rides each delivered work item (ROADMAP §16.4: nodes may cache
only explicitly cacheable decisions; §11.1: the minimum authorized state). A
delivered command carries `authz_ref` (the admitting authorization record),
`policy_digest`, `decided_at`, and `revocation_epoch` — the tenant's epoch **at
decision time**. The handshake and poll responses carry `revocation_epochs`, the
**current** epoch of every tenant the node may act for **now** — its own, and
each tenant with an identity [bound to it](profiles.md#where-an-imported-identity-runs)
— and the server's own clock as `server_time`. The node adopts the map
**wholesale** (`SIGNOFF-REPAIR.5.3.6`): a tenant the next response does not
name is dropped from its journal, so a command of that tenant it still holds
has no reference and is refused. The replay likewise offers a node another
tenant's row only while the role the row names still runs on that node:

```json
"revocation_epochs": { "ten_0192…(own)": 3, "ten_0193…(another)": 5 }
```

⚠️ **One epoch per tenant, not one per node** (`SIGNOFF-REPAIR.5.3.5.3.2`).
Until this repair the responses carried a single `revocation_epoch`, the node's
own tenant's, and the node kept one value and compared every command against
it. A node that held two tenants' work — which an imported identity bound to
its origin node will produce — would have judged one tenant's admission by the
other's revocations: a revocation in B would refuse A's still-valid work, and
B's stale work could pass under A's unchanged epoch. The node now stores the
epochs per tenant and judges each command by **its own tenant's**.

At the **dispatch boundary** (before any provider contact) the node evaluates
the cached decision against the declared rules:

- **Freshness** — a cached allow stands for at most **60 s** from `decided_at`.

  ⚠️ **Two clocks meet here, and the node corrects for the difference rather
  than guessing.** `decided_at` is the server's database clock; the node's own
  clock is what it would otherwise compare against. Every handshake and poll
  response therefore carries `server_time`, the server's clock at the moment it
  answered. The node measures `offset = server_time − (the midpoint of its send
  and receive instants)`, stores it beside the revocation epoch, and evaluates
  `decided_at` through it. The freshness comparison is then same-clock, and a
  node whose clock is wrong keeps working correctly.

  Without that correction the difference between two clocks read as *age*, in
  both directions and both wrong:

  | This node's clock | Uncorrected | Now |
  | --- | --- | --- |
  | ahead of the server by > 60 s | **every** dispatch refused — the node did no work at all | dispatches normally |
  | behind the server | decisions looked newer than they were, so a stale one could still dispatch | refused once it is genuinely older than 60 s |

  A disagreement of 5 s or more is **reported** by the node, naming both clocks
  and the offset. Before this, nothing anywhere reported that a node's clock
  disagreed with the server's.

  ⚠️ The offset is taken from the server's own statement, so it is **not a
  secure time source**. It adds no new trust: the node already accepts
  `revocation_epochs` from the same response, which is a stronger claim than the
  time. Treat it as a correction, not as clock security.

  ⛔ An earlier repair bounded this hazard without a wire change, by running the
  window from whichever came first, `decided_at` or the node's own receipt. That
  is **superseded**. The receipt is a local instant, and mixing it into a value
  compared against server-clock time made a correctly-corrected node refuse
  everything: a node 600 s behind computed its expiry from its own receipt and
  found every decision stale. Bounding a cross-clock comparison and removing it
  do not compose.

- **Revocation epoch** — every revocation write (node, grant, or boundary)
  bumps the tenant's epoch in the same transaction as the status change; a
  cached decision whose recorded epoch no longer matches **its tenant's**
  current one is invalidated, however fresh it looks. The node learns the
  current epochs from the next handshake/poll — so a revocation refuses the next
  dispatch within one poll interval (the honest dev bound). A command whose
  tenant no response has named yet has **no** reference and is refused, never
  judged by another tenant's epoch:

  ```text
  no revocation epoch reference for tenant `ten_0193…` (no handshake/poll has carried it yet)
  ```
- **Fail closed** — an expired or epoch-stale cached allow, a cached deny, or
  a command with **no** cached decision (a pre-migration row or plain channel
  traffic) is refused at the boundary and journaled as
  `failed_before_dispatch` with the reason. The adapter is never invoked and
  the refusal is never silently retried.

The journal is explicitly **not authoritative** for "global grants or final
decisions" (§17.1) — the cache borrows a server fact, it never re-evaluates a
grant locally.

## The node a role runs on is a ledger fact

ROADMAP §8.1 binds a role to a machine only through its **incarnation**: the
incarnation states the provider, model, harness and configuration, and the
harness is an installation on a node instance. There is no direct node→role
registry in the model. The development profile collapses the two — *a node id
is the agent-role wire id it serves*, one node, one role — and that is declared
as a known limit in [deployment](deployment.md) and the [two-host demo](two-host-demo.md).

Since `SIGNOFF-REPAIR.11.4.7.2.1.5.1` the binding also exists as a **fact**:
every incarnation records `node_id`, the node instance that declared it, at the
one place it is written (node enrolment), and `GET /v1/admin/incarnations` shows
it. Today it equals `role_id` on every row, because the rule makes it so. A
registry that *declares* bindings — a role moving between machines without
re-enrolling, one machine serving two roles — is not owed before the stable
release; it is deferred on a condition anyone can read:

```sql
SELECT count(*) FROM incarnations WHERE node_id <> role_id;   -- 0 under the rule
```

A non-zero answer means a directory has replaced the rule, and the registry
derives from these rows rather than being declared beside them
(`docs/decisions/2026-09-23_the-node-to-role-binding-is-a-ledger-fact-not-a-registry-before-g9.md`).

## Honest limits (Phase 2, after `.1.5.2`)

- The channel identity is the workload certificate with the certificate-proof
  handshake (chain-to-CA + node-id fingerprint + signature). The TRANSPORT is
  still plain HTTP/1 (the mTLS streaming profile is a later hardening — the
  proof rides the channel, per ADR-006); the CA key and the node's dev-
  escrowed leaf key live with the control plane (ADR-007's Trusted-LAN
  placement, re-evaluated before any non-LAN exposure).
- The lease TTL is the dev constant 60 s; heartbeats are process-local (no
  persisted heartbeat state on the node side).
- `lease_expires_at` is written and compared by the **database** at every one
  of its five sites (`.4.2.3.1`), so the 60 s is a real TTL rather than a
  nominal one. ⚠️ What remains is narrower and worth stating: **three of those
  five sites cannot be falsified by any control in this repository**, because
  the replacement writer samples its own instant internally and both admission
  checks read a clock that, on a one-host fixture, is the same clock. They are
  correct by the rule rather than by measurement; two hosts with a driven offset
  is what would test them. `last_seen_at` and `issued_at` remain the server
  process's own observation — they are records, compared by nothing — so on a
  host whose clocks disagree the presence surface can show a `lease_expires_at`
  that is not exactly one TTL after the `last_seen_at` beside it.
- Two live processes for one node id fence each other by design (each
  handshake rotates the token) — that is the fencing contract making staleness
  visible, not a bug.
- The node **trusts the control plane's response body** to be well-formed
  enough to parse. It no longer aborts on a malformed one — a rotate response
  whose hex fields are not hex is refused as `Malformed` and the node keeps
  running (`.4.2.7`) — but nothing authenticates the response itself, because
  the development transport is plain HTTP. A node talking to a hostile server
  is not a threat this profile addresses; the mTLS streaming profile is where
  that changes.
- Live delivery is a poll of the tail; the streaming profile is the formal
  ADR-006 decision.
- A quarantined row leaves a permanent hole in the node's cursor ledger (the
  node never holds it) — acknowledgements still converge because the ack path
  covers it. Quarantined rows are pruned like any other delivered row once the
  retention window passes.
