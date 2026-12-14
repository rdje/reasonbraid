# The node channel

## In short

How a node and the server talk. The node always connects out, proves who it is
with its workload certificate, and receives a lease; it then polls for work,
reports results and renews its lease. Work waits in the node's inbox while the
node is away, a delivery that arrives twice has one effect because results carry
their own ids, and a node that crashed recovers from its journal. This chapter
gives the protocol and its guarantees; the mechanics behind a few of them are
[Annex E](annex-channel.md).

## Outbound only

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
POST /v1/nodes/mailbox     the separate signed9 mailbox vocabulary
POST /v1/nodes/startup-declaration  read-only enrolled startup comparison (v1)
POST /v1/nodes/thread-context  bounded authorized thread data (v1)
```

Current channel requests carry a `channel_version` (protocol **9**). Typed
request readers reject unknown fields, so a forged authoritative field or a
misspelling fails loudly. Current Rust enrollment and rotation replies also enforce
the strict core; their frozen historical publications are described in the protocol guide.
Version9 adds the separate mailbox endpoint, requiring an original signed9 session.
Ordinary reports retain version8's vocabulary unchanged. Version8 added independently measured `usage.calls`. Version7 added known-failure
receipts and removed the four legacy ignored work-report fields. The history: version 6 added the `extensions` slot and the served range
(below, `PHASE-8.6.4.4`); version 5 the lease epoch (`PHASE-2.2.2`) and the
handshake's `nonce`; version 4 the cached-decision fields (`PHASE-2.1.5.2`);
version 3 the certificate-proofed handshake and rotation (`PHASE-2.1.2.2`);
version 2 the key-proof handshake, fencing-token leases and heartbeats
(`PHASE-1.2.2`); version 1 the cursor-resuming channel (`PHASE-0.3.2`).

### Versions and compatibility

The server and Rust node use **9**, with **8** still served. Each ordinary
response keeps its request's version. Version8 retains its exact strict counted
success/failure reports, extensions, range and enrollment vocabulary. Its sixteen
schemas regenerate from preserved sources into ignored
`crates/reasonbraid-server/schema/node-channel/8/`. Versions7,6 and5 remain
historical contracts outside the served window.

- Both versions accept bounded `extensions`: at most16 namespaced keys, each at
  most64 bytes, and4096 bytes of compact JSON. Invalid slots receive
  `400 invalid_extensions`. Extensions carry no authority and are outside the
  proof's signed bytes.
- Both handshakes return `"serves": {"min": 8, "max": 9}`. Other versions receive
  `400 protocol_incompatible`, with the range in the message:

  ```text
  channel protocol version 7 is not supported; this server serves {"min": 8, "max": 9}
  ```

- Enrollment at8 or9 carries an explicit version and no `key_secret`. A secret
  is refused `422 invalid_command`. Unversioned enrollment refers to retired5
  and receives the range refusal before its token is consumed.
- POST `/v1/nodes/mailbox` accepts the separate bounded9 vocabulary. Its body9
  does not upgrade a signed8 or unknown session: the current original token,
  epoch and signed9 binding must all match. Version8 receives no mailbox fields
  or commands, so messages for an8 node stay waiting.

Before moving an8 server to9, advance remaining7 nodes to8 and drain their
original7 pending reports during the8/7 window. Upgrade the server first, then
Rust nodes to9. A9 node cannot talk to an8-only server. Saved8 reports remain8
and replay unchanged during9/8; saved7 or unknown receipts cannot be relabeled,
dropped or resent as9. Server-known identities can still acknowledge without
resend. See [event identity and delivery context](node-journal.md#event-identity-and-delivery-context).
The independent Python writer remains8 and handles ordinary work only.

The complete publication includes all three mailbox schemas, with the original
sixteen ordinary8 contracts unchanged. Actual signed9/8 admission, the hand-built
ordinary8 window and production mailbox controls are checked separately from
actual old-binary rollout, rollback, TLS/issuer/provider qualification and full CI.
Normal reconnect now replays saved mailbox reports before schedulability, as
described below. Automatic retained-controller integration, protected operator
opt-in and the complete service conversation remain separate work. Installing9 enables
no provider route or host issuer. See the
[mailbox contract](messages.md#budgeted-node-handling-design),
[request schema](protocol.md#prepared-channel9-mailbox-request) and
[response schemas](protocol.md#prepared-channel9-mailbox-responses).

### Counted usage

Channel8 reads `WorkReportV8` with an independent optional `usage.calls` on
success and known failure. For example:

```json
{ "kind": "work_result", "command_id": "physical_A", "content": "answer",
  "usage": { "calls": 3, "input_tokens": 2, "output_tokens": 0,
             "wall_clock_seconds": 2 } }
```

`WorkUsageV8::dimensions()` preserves these dimensions. Missing/null/non-whole
calls stay unknown and charge at the actual parent hold. Known zero calls do
not erase independently measured tokens/time; known overrun remains in full.
The report supplies no reservation selector, cost/confidence override or
accounting authority flag. The type does not authenticate receipt origin.

A version-aware decoder carries all four dimensions through success, domain
refusal and known-failure settlement. Domain projection does not discard the
accounting count. Version7 retains its original one-call semantics and refuses
the added field. Failure idempotency hashes retain the full typed body,
including8 calls. Ordinary answers and failures bind their own physical
reservation.

The channel9 ordinary-report decoder selects the same strict
`WorkReportV8` payload as8. Known-failure routing and targetless validation use
that same version selection, so a9 failure cannot silently become an
unbound generic event. Mailbox reports remain separate: an ordinary report
carrying `mailbox_command`, `reservation_id` or `handling_authority` is refused.
No extra field or message is added to8.

Four selected release server unit controls pass for8/9 counted success/failure,
full failure hashes, missing/invalid/zero/overrun counts, strict routing and
unchanged6/7 legacy decoding. Their conservative-charge assertions use the
actual dimension projection, not a PostgreSQL settlement. The public window is now9/8. Ordinary9 and8 share
this exact counted payload;
mailbox operations use their separate endpoint. These decoder checks do not
qualify full billing, old-binary rollout or provider activation.
Method and limits: `docs/decisions/2026-10-26_count-preserving-server-report-decoder.md`
and `docs/decisions/2026-10-26_server-8-window-and-publication.md`.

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
`heartbeat-response`, plus `mailbox-request`, `mailbox-original-response` and
`mailbox-metadata-response`. They are generated from the types the server reads and
writes. These current exports are ignored local files: generate all nineteen
message/work schemas with the `write_node_channel_schemas` recipe in
[the protocol guide](protocol.md#where-the-schemas-are). Tests compare current
message vocabulary with the previous channel contract and check public
schema descriptions. The core's ordinary schema check holds channel8's report
to channel7 plus only the optional call count; its lightweight
`python3 -B scripts/project_env.py cargo test -p reasonbraid-core --lib write_channel_8_work_schemas -- --ignored`
command exports just the two work payloads, without requiring the other fourteen
files. The preserved8 recipe also regenerates all sixteen under
`crates/reasonbraid-server/schema/node-channel/8/`. Its authored sources share
the frozen7 envelope/work-item declarations, retain8's two strict response
boundaries and use the versioned counted core report. The selected controls
compare every ordinary9 schema's serialized bytes with preserved8, keep strict reports and
independent zero/unknown counts, and execute the actual exporter:

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-server --lib node_channel::schema_history::v8_tests:: \
  -- --include-ignored --nocapture --test-threads=1
```

Current publication adds only the three strict mailbox schemas; preserved8
stays sixteen schemas. All generated files remain ignored/untracked. Four known
Node dead-code warnings remain owned before strict qualification. Focused
publication and HTTP checks establish their named boundaries, without actual
old-binary/rollback or renewed G8 qualification.

The [current response contract](protocol.md#the-two-protocols) now
forbids unknown core fields for enrollment and rotation too. Both Rust enrollment
methods still return the original JSON value, after raw typed validation that
refuses unknown/duplicate core fields and malformed required data. The earlier strict-core repair changed only the two root strictness flags; valid server bodies,
ordinary8 vocabulary stays unchanged in the9/8 window. Four focused actual HTTP
controls and the complete current-versus-frozen schema comparison pass; this
is not full server/window qualification. Version7's messages and work payloads are
regenerated into ignored `node-channel/7/` with the
`write_historical_channel_7_schemas` recipe in the protocol guide. Their authored
source profile is preserved separately from current message fields and shared
with the compatibility tests. Exact publication replay and cold compilation of
the affected PostgreSQL test suites pass; live window qualification remains
subject to the limits above. Version6 also regenerates from archived sources
with `write_historical_channel_6_schemas`. This reproduces its old work-item
sentence that the server sends `false`; that wording was corrected in7 and is
not a statement about current authorized possible-duplicate dispatch. The
four compatibility fields accepted by its legacy report reader are deliberately
absent from published schemas. Version5's fourteen messages regenerate with
`write_historical_channel_5_schemas` from its original enrollment declaration
and archived shared fields. Its required `key_secret`, lack of extensions and
lack of a served-version range are historical contracts, not current enrollment
instructions. It had no published work-payload pair. Compatibility controls use
authored source recipes for all three historical versions.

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

### Requests stay at the configured endpoint

The shared node channel client refuses automatic HTTP redirects, including when
`with_timeouts` rebuilds that client. Lease tokens travel in JSON request bodies;
a307 or308 redirect can preserve the entire POST body at another endpoint.
Changing the request to GET is also refused. An operator must configure the
intended control-plane address directly.

Every3xx response returns `ChannelError::Server` with its original HTTP status,
fixed code `redirect_refused` and message `node channel redirects are refused`.
The client reads neither a redirect body nor its `Location` into that diagnostic,
and sends no second request. Ordinary direct replies and the10/30-second
connection/request defaults keep their existing behavior. For example, a307
from the heartbeat endpoint is an error; it cannot renew the lease through the
redirect target or send that target the lease token.

The focused native control uses two owned loopback listeners and a controlled
private test lease fixture. Before the repair,307/308 forwarded its exact token
body and302 reached the receiver after changing method. The repaired control
checks no forwarding, fixed sanitized errors and working direct heartbeat with
both default and rebuilt clients. It does not qualify signed session issuance,
TLS, mailbox custody or actual provider execution.

## Authentication (`.1.2.2`, certificate-proofed)

The channel is authenticated end to end with the workload certificate
(ADR-007, `PHASE-2.1.2`). Both served enrollment versions send no secret:
the channel identity is the certificate.

1. **Enrollment** registers the node with a one-time token
   (`rb node issue-token` + `rb-node --enroll-token … --enroll-nonce …`).
   `rb-node` enrolls at current version 9 and sends no legacy secret. The retired
   `--node-secret` argument is removed; an old script must drop it before
   upgrading. The enrollment body is:

   ```json
   {
     "channel_version": 9,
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

   Enrollment locks the matching one-time token row before reading the advancing
   database clock on that same transaction. It checks expiry against this
   post-lock UTC instant. The token consumption, certificate issue record and
   any incarnation boundaries use that same instant at PostgreSQL's microsecond
   precision. The returned certificate expiry comes from the signed
   certificate, whose validity is measured in whole UTC seconds.
   A token that expires while its unchanged row is locked by another transaction returns
   the existing audited `401 unauthorized`, with no host, node, certificate or
   token-use publication. The lock remains held through validation and mutation;
   token metadata and an earlier request-start time cannot authorize redemption.
   The focused unchanged-row HTTP regression now passes under
   `PEER-COLLAB.4.4.9.1.1`, alongside valid once-only enrollment, natural-expiry
   supersession and the declared database/process clock-agreement controls.
   This verifies the token-row admission point, not all later transaction waits
   or complete deployment/provisioning qualification.

   **Local storage protection:** enrollment and rotation share a writer for
   Linux POSIX permissions and macOS
   that creates both files with mode `0600`, including under `umask 000`, and
   replaces an existing file with a new inode. A hard link to the old file
   keeps its old bytes. Both destination names must be absent or regular
   files; a symlink, directory or other special file is refused before either
   destination changes. A held directory handle anchors the writes and
   replacements. The directory must belong to the running user and have no
   group/other write bits; `0700` and `0755` both work. On macOS the directory
   must also have **no extended ACL**, because an inherited read grant can
   remain effective even on a `0600` file. The node checks the directory and
   staged file through their held descriptors, refusing an ACL or a failed
   retrieval before writing bytes. It leaves the operator's ACLs untouched.
   Other host platforms refuse protected storage until qualified.
   Malformed hexadecimal
   enrollment material is refused before any file is written.

   For example, a node using `target/nodes/alice/node.db` stores its identity
   at `target/nodes/alice/cert.der` and `target/nodes/alice/key.der`. Give the
   node its own operator-owned directory. If either name is a symlink, remove
   that redirection through the operator's normal recovery procedure before
   enrolling again; the node does not follow it or overwrite its target.

   **Limit:** the certificate and key are published by two renames. The recovery
   implementation below repairs a valid pending publication before the
   cooperating reader loads the pair; earlier readers need offline preparation.
   Mode `0600` also provides
   no separation from a harness running as the same operating-system user.
   Runtime isolation remains a prerequisite for real-agent execution.

   **Recovery implementation, locally verified:** the previous reader's
   synthetic interruption probe loaded a mixed pair and attempted a handshake;
   a signature made with its key failed against its certificate.
   The ADR-037 experiment
   adds a bounded private `.rb-identity-pending` record containing the
   complete new pair. The new reader finishes its publication before
   loading either DER file, with cooperating readers and writers serialized
   on the held directory. It refuses unsafe legacy files and mismatched
   keys before network activity. An unsupported or corrupt pending record
   causes a refusal without fallback to older files. New material must also
   parse and match before the writer publishes any intent; an invalid response
   leaves the existing pair unchanged.

   The record is version 1, bounded to a nonempty certificate and key
   of at most 65,536 bytes each. It uses the same owner-only creation and ACL
   refusal as the DER writer. Publication syncs the complete record and
   its directory entry **before** either DER replacement, and sync both final
   replacements **before** retiring the record:

   | Interruption | Required new-reader restart |
   | --- | --- |
   | Before durable pending record | Keep the existing coherent pair; first enrollment has no identity yet |
   | Record durable, before or between DER renames | Complete the new pair from the record |
   | Both DER files durable, record still present | Idempotently complete the same new pair |
   | Record retired | Load the coherent final pair |

   Cooperating readers and writers use a nonblocking exclusive advisory
   directory lock; contention refuses instead of waiting indefinitely. Earlier
   binaries do not cooperate with it. Existing unsafe legacy files need
   operator correction or replacement before loading; securing an old file
   cannot undo an earlier disclosure. Local macOS controls kill the writer at
   six production publication boundaries and restart with a coherent old or
   new pair; 49 library and 12 CLI controls pass, with strict lint. The broader
   node confirmation passes 139 controls, with two optional live-provider
   controls skipped and one child helper invoked by its controlling test.
   Power-loss and network-filesystem qualification are not claimed.

   A later checkpoint with one test thread exposed a readiness-protocol defect
   in that crash test: libtest placed its status prefix on the same line as
   the child's marker, so exact-line detection timed out although publication
   reached the boundary. R1236 frames the marker on its own line and retains
   exact matching. The focused one-thread test passes all six kill/restart
   boundaries in0.68s. This repairs the test oracle; broader clean checkpoint
   verification remains due with the replay repair, and the earlier suite
   counts above are historical evidence.

   The current shipped CLI's six selected enrollment-storage controls also
   pass through the strict response parser: private files under `umask 000`,
   invalid or mismatched material preserving the old pair, redirected names,
   writable directories, inherited macOS ACLs and non-ASCII hexadecimal data.
   Their enrollment-only stub now supplies the complete typed response; its
   earlier missing identity metadata stopped the tests before storage. These
   synthetic controls use a stub that refuses every handshake and establish
   neither live enrollment nor a new full-suite or cross-platform result.

   The previous-binary rollback procedure is: stop all processes
   using the node directory, use the newer binary's offline recovery command
   to finish and validate the pair, then start the previous binary with the
   original `cert.der` and `key.der`. The implementation's command is:

   ```bash
   target/debug/rb-node --recover-identity --journal target/nodes/alice/node.db
   ```

   It requires neither `--node-id` nor `--fake-script`, starts no journal,
   network connection or provider, and refuses combination with enrollment.
   Success means pending recovery finished and the private final pair matches;
   it does not authenticate the node to the server or prove its certificate is
   still valid. If it refuses a corrupt/unsupported record, preserve the state
   and use operator restore or re-enrollment; do not bypass recovery with the
   old reader. A local qualification against the retained `6939d38a` reader
   passes 13 checks: separately constructed pending states before either
   final replacement, between replacements and after both replacements recover
   the expected pair, which signs and verifies and reaches the previous reader's
   handshake. Ordinary new-reader startup recovers the same states. Repeated
   offline preparation succeeds without creating a journal. Unsupported and
   truncated records preserve the old pair and pending evidence; permissive
   legacy files, redirected keys and mixed pairs without intent are refused.

   Reproduce the bounded qualification with synthetic identities:

   ```bash
   python3 -B scripts/project_env.py python3 -B scripts/rehearse_identity_rollback.py \
       --new target/debug/rb-node --old target/identity-rollback/rb-node-6939d38a
   ```

   The old executable is a retained local input, not a shipped dependency;
   rebuild that revision on the repository volume if it is absent. The JSON
   receipt names both binary hashes and retained evidence. These constructed
   reader states are separate from the production-writer termination controls.
   No live server authenticates these self-signed synthetic certificates.
   The release rollback rehearsal still qualifies the journal migration window
   from a coherent private identity; it does not test interrupted identity
   publication. Its fixture is private even under `umask 000`, and an identity
   refusal is reported before journal opening. Linux execution follows at the
   next remote gate; concurrent earlier readers remain outside the profile.
2. **The handshake carries a certificate proof** — an ECDSA signature over the
   canonical channel fields (version, node id, cursor, pending operations,
   ambiguous attempts, and a nonce the node chooses fresh for this request), made
   with the certificate's private key, plus the certificate itself:

   ```json
   {
     "channel_version": 9,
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

   Enrollment and rotation report `cert_expires_at` as a UTC `date-time` string.
   It carries the signed workload certificate's own `not_after` value, which is
   also stored with the certificate at its signed whole-second precision.
   On rotation, the server separately stores its UTC issuance observation in
   `issued_at` at PostgreSQL's microsecond precision.

   The channel keeps an in-memory server clock offset from each successful
   handshake. It measures the offset in shared UTC against the midpoint of
   the handshake request and response. It applies the offset at whole-second
   precision when checking the certificate before the next handshake.

   **A rotation attempts persistence before using the identity** (`.4.2.9`):
   the node writes the fresh certificate and key beside its journal, in the
   same two files it loads at start. A successful write survives a restart;
   a storage failure is reported and the node continues with the new identity
   in memory. Startup completes a valid pending publication or refuses; an
   error before intent can leave the previous identity. Until
   the persistence callback existed,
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
   written from the database clock, and every admission cutoff comes from that
   clock too: the handshake and renewal compute it as `now() + TTL` inside their
   own statements, and `online` is derived from it there. So the
   60 s is the TTL a node actually gets rather than a nominal figure — it used to
   be written from the server process's clock and read from the database's, which
   made the real duration 60 s plus whatever the two disagreed by. A renewal can
   never succeed for a node the presence surface simultaneously reports
   `offline`, and the renewal's single `now()` both checks the old expiry and
   grants the new one, so the check and the grant share one reading of one clock.

   The handshake and heartbeat return the exact stored lease expiry as a UTC
   `date-time` string. For example, a stored expiry of
   `2026-12-04T10:31:00.123456Z` yields that timestamp in the response.

   Transactional fencing first locks the matching node/token/epoch row and reads
   its stored expiry, then samples `clock_timestamp()` in a separate statement
   while retaining that lock. Merely putting the clock comparison in a locking
   `SELECT` was insufficient: its projection ran before the row-lock wait. A
   native control reproduced an expired lease being admitted when the holder
   locked the row without updating it. That case now refuses after the wait;
   token/epoch changes and an already expired lease keep their existing refusals.
   The caller still owns the transaction, including rollback of earlier writes.

   The mailbox guarded caller also takes the matching lease-row lock before its
   separate current-context clock read. A signed-session control holds that row
   without changing it, observes the actual blocked caller while the lease is
   live, and releases it after expiry. The caller refuses before entering its
   callback, with no host mutation, command or lease renewal. A fresh signed
   handshake restores admission only for its new token and epoch. Separate
   controls cover current Handle/Send checks after accounting waits, scan
   position restoration and first-admission rollback. These are selected
   producer results; the bounded locking-query review establishes where stored
   data and later time checks occur, not a universal guarantee for every SQL
   statement or a full runtime qualification.
6. **A renewal also requires a usable certificate.** Extending a lease is the
   one channel operation that asks whether the node is still trusted: if the
   node holds no workload certificate that is both unrevoked and unexpired, the
   heartbeat is refused with a message that says so, distinct from a fenced
   token — because re-handshaking fixes a fenced token and cannot fix a
   withdrawn credential. Poll, ack and events deliberately do **not** ask for
   ADMISSION — they still answer on the fencing token alone — but `poll`'s
   delivery asks the same question before it hands over any row, so a node that
   may no longer extend its lease is handed no further work either; see
   [Revocation and a running session](annex-channel.md#revocation-and-a-running-session).

## Signed handshake protocol metadata

Migration145 records the verified handshake's channel version with the issued
lease's token digest and epoch. The server writes all three in the same statement
that issues the fresh token and increments its epoch. The ordinary unversioned
`NodeChannelState::issue_lease` entry records unknown context; neither the current
binary nor a previous session supplies a missing version. Older rows stay unknown.

`lease_protocol_version` reads metadata only for the exact, unexpired pair:

| Stored context | Actual lease | Read result |
| --- | --- | --- |
| Signed8, matching token digest and epoch | Current and unexpired | `Some(8)` |
| Stale signed9 metadata left by an older writer | Token or epoch has changed | `None` |
| No recorded protocol, or expired lease | Any | `None` |

This binding matters during rollback: an older writer can rotate its ordinary
lease fields while leaving new columns untouched. The stale version alone must
not classify the replacement session. The token digest avoids storing another
copy of the credential text. A check constraint accepts either a complete tuple
or three nulls, while allowing old writers to leave stale metadata behind.

The result is a metadata snapshot that can become stale immediately, not mailbox admission,
binary attestation, a renewed credential or permission to contact a provider.
Actual current session, authority, policy, budget and custody checks remain
separate. Saved events also keep their own delivery context: a signed9 session
can replay an original8 receipt during the9/8 window without relabeling it.

The Node client also retains the exact signed request version with the token
and epoch installed by that successful exchange. It checks the reply's echoed
version before installing lease or clock state. A mismatched reply returns the
fixed `ChannelError::Malformed` message and leaves the preceding local lease
metadata unchanged. This does not undo any remote issuance; reconcile the
exchange before treating an old credential as current. A refused newer handshake
also leaves the locally retained version unchanged. Neither
`serves.max` nor the binary's current constant supplies a missing version.

```rust
let version = channel.handshake_channel_version()?;
// Some(8) after a successful signed8 exchange, even when the peer serves8/9.
```

Before a successful exchange, the method returns `NotAuthenticated`; an internal
lease installation without signed context retains `None`. This is a read-only
snapshot, which can stale immediately. The [mailbox request capture](messages.md#capture-a-request-before-journaling-its-intent)
retains this version with its original pair in one lock snapshot; later channel
reads cannot replace it. Actual current server guards remain necessary for
mailbox admission. Reading metadata cannot relabel a saved event or authorize
execution.

The selected `signed_handshake_protocol_is_bound_to_original_lease_pair` control
uses real signed9/8 Node/server HTTP handshakes and PostgreSQL. It checks exact
retention, refused10 preserving signed8, unknown issuance, independent token/epoch
drift, expiry and incomplete-tuple refusal. Mailbox capture accepts9 and refuses8.
The separately controlled wrong-version reply test retains its original8 request
and proves a mismatched reply cannot install local state; it does not verify
certificates. These are focused checks with seeded enrollment, not an actual old
binary, rollback, TLS, issuer or full-suite qualification.

## Presence and leases

`GET /v1/nodes/presence?node_id=…` exposes one node's observable state **to a
caller in that node's own tenant**:

```json
{ "node_id": "rol_…", "online": true, "last_seen_at": "…", "lease_expires_at": "…" }
```

Presence returns the stored lease's `last_seen_at` and `lease_expires_at` as UTC
`date-time` strings at PostgreSQL's microsecond precision. An enrolled node
without a lease returns `null` for both dates. Presence also uses the database's
evaluation time for hold reasons that depend on the role's operating hours.

Handshake and heartbeat return the lease expiry that PostgreSQL stored, as
UTC at microsecond precision. PostgreSQL determines the expiry from its clock
and the lease TTL. The server records its own observation time separately in
`last_seen_at` and also in `issued_at` when issuing a lease.
The issuance and renewal checks inject a process timestamp ten minutes ahead
of the database clock with an extra 123 nanoseconds. Both compare the
observation at PostgreSQL's stored microsecond precision and verify the
expiry returned to the node against the stored expiry.

When applying a node operation inside an existing transaction, the server
locks the matching lease first. It then samples the PostgreSQL clock and compares
both UTC instants at stored microsecond precision. A lease that expires during
the lock wait fails that check.

**Who may call it.** The request carries the dev-profile
`x-reasonbraid-principal` header, and the tenant is derived from that principal —
a principal belongs to exactly one tenant, so there is nothing to name in the
query string. A request with no principal is `401 unauthenticated`; a principal
enrolled in no tenant is `403 unauthorized`. ⛔ A node belonging to **another**
tenant answers `404 unknown_node` — the same answer a node that does not exist
gives, so the surface never reveals which node ids are real. This read is scoped
to a single node the caller already names; the tenant-wide enumeration is
`GET /v1/admin/nodes/presence?tenant_id=…`, which additionally requires a
`tenant_admin` grant (see [Authority](authority.md)). The administration view
reads both stored lease dates as checked UTC and renders them with the
explicit `+00:00` offset. It uses PostgreSQL's evaluation time for hold reasons.
Each row there also carries
the node's `region` (its host's, or the site's home region when the host was never
placed), `route` (`open` or `closed`) and `route_refusal`, which names why a closed
route refuses. The route is decided by the same check dispatch asks, so a node shown
`closed` is one no work is handed to (see [site authority](site-authority.md)).

Run `rb node presence --node nod_… --as reviewer` to read one node in the
acting principal's tenant. Run `rb node presence --as alice` for the
administrator's listing, which includes backlog and routing details. An
offline node can have expired lease dates or show `unrecorded` for both dates
if no lease was recorded. Both modes show a hold when the server reports one.
Add `--json` to keep the full response body for automation.

`online` is **derived from the lease expiry clock** — the database's, the same
one that wrote the expiry — never a stored flag, so a crashed process cannot
leave a stale `online` row behind: within one TTL of its last heartbeat the node
is observably `offline`. An unenrolled node is a typed
`404 unknown_node`, not a fabricated `offline`. The fencing token itself is
never exposed by the presence surface (presence is an observability fact; the
token is a credential).

Recruitment evaluates a lease against its own database-sampled eligibility
instant after guard/call waits, using the view's existing expiry column. This
keeps lease expiry aligned with the claim/wake evaluation time inside a longer
transaction; the public presence endpoint and view shape are unchanged. The
implementation has syntax/format smoke evidence; native recruitment timing
controls remain scheduled for the later verification batch.

## Reconnect and cursor resume

The node is authoritative for what it **durably holds**. On reconnect it proves
its key and reports its resume facts (above). The server replies with every
command after `last_acked_cursor` (the replay tail), plus reconciliation
guidance and the fresh lease:

- **directives** — one per ambiguous attempt. A recorded operator verdict for
  this node, attempt and operation yields `adjudicated` with its verdict and
  admission evidence. Otherwise, a receipt for this attempt's own result
  yields `adjudicated` with `reconciled`. Without either, `needs_adjudication`
  leaves it visibly `outcome_unknown`.
- **known_events** — **this node's** server-held receipts for its pending
  operations, so a result whose acknowledgement was lost is not re-sent.

Receipt lookups are scoped to this node. Operation IDs are chosen by each
node, so two nodes can use the same operation ID without sharing receipts
(`SIGNOFF-REPAIR.4.3.1`). An operator verdict also requires the stored operation
ID for the reported attempt.

The server stores when it received a node event in UTC at PostgreSQL's
microsecond precision. A repeat submission with the same event id for the
same node keeps the first receipt and its timestamp. When multiple receipts
match a reconnect lookup, the server selects by the stored receive time.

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

## The work a node is handed, and what it reports

A polled command's `payload` is a **work item** when the server hands the node
thread work: an accepted invitation hands the invited role a `contribute`, and a
challenge of a role's contribution hands that role a `revise`. The node answers
with an event whose `payload` is a **work report**: a `work_result` carrying the
answer, a `work_failed` for a definitive dispatched failure, or a
`work_dead_lettered` when it gives the work up. The channel's
messages type `payload` as any JSON, since a command or an event may carry
something else. These two payloads have schemas of their own,
`work-item.schema.json` and `work-report.schema.json`, beside the channel's
([where the schemas are](protocol.md#where-the-schemas-are)). The server builds
the one and reads the other through the types those schemas are generated from
(`PHASE-8.6.5.2`).

A work item, as a poll returns it inside a command:

<!-- work-item-example -->
```json
{ "kind": "contribute",
  "agent_role": "rol_0192…",
  "subject": "Should the parser accept a trailing comma?",
  "objective": "A recommendation with its reason",
  "reservation": { "reservation_id": "res_0192…",
                   "dimensions": { "calls": 1, "input_tokens": 4000,
                                   "output_tokens": 2000, "wall_clock_seconds": 120 },
                   "issued_at": "2026-10-02T10:00:00Z",
                   "expires_at": "2026-10-02T10:10:00Z" },
  "reservation_reason": null,
  "allow_possible_duplicate": false }
```

The node acts as `agent_role`. It contacts no provider without a reservation that
covers a call and is still held. `reservation` is `null` when the server refused
to reserve, and `reservation_reason` then says why. A `revise` also carries
`target_event_id`, the challenge event's ID. The challenge itself names the
contribution to revise. `allow_possible_duplicate` is
`false`: a node that does not know whether an attempt reached the provider does
not run it again, and gives the work up instead, with the reason
`retry_requires_authorization`.

A result, sent in an event once the attempt completed:

<!-- work-result-example -->
```json
{ "kind": "work_result",
  "command_id": "work_evt_0192…",
  "content": "Accept it: the grammar already allows one in arrays.",
  "usage": { "calls": 1, "input_tokens": 812, "output_tokens": 240,
             "wall_clock_seconds": 9 },
  "attempt_id": "patt_0192…" }
```

And the work given up:

<!-- work-dead-lettered-example -->
```json
{ "kind": "work_dead_lettered",
  "command_id": "work_evt_0192…",
  "reason": "retry_requires_authorization",
  "attempt_id": "patt_0192…" }
```

- **The server folds `content` into the thread** as the role's contribution or
  revision, and settles the reservation against `usage`. A count that is absent,
  null or not a whole number is charged at the reserved amount, never as nothing
  spent. When the thread refuses the result (it closed while the node held the
  work, say), the receipt's `refused` says why, and the refusal is kept as that
  work item's answer, as [Delivery state](#delivery-state) shows.
- **A report is strict.** One with a field the server does not read, or without
  `content` (a result) or `reason` (a dead letter), is answered in the receipt's
  `refused` with `invalid_command`, and changes nothing else: no fold, no
  settlement, no quarantine. A corrected report can follow under a new event id.
  An event whose kind is outside its version's report vocabulary remains an
  ordinary receipt. Channel6 also treats a missing command id that way; channel7
  validates recognized report shapes even without a resolvable command, returning
  `invalid_command` for missing required fields without changing a hold. Four fields
  are exceptions only in channel6, accepted and ignored because ReasonBraid's
  own node sent them before the report was published: `work_kind` and `reservation_id` beside
  the result, and `cost` and `confidence` inside `usage`. Channel7 refuses
  all four.
- **A dead letter takes the command out of delivery**, recording the reason,
  unless this node already delivered its result. With
  `retry_requires_authorization`, the server keeps the reservation counted,
  because the provider may have run.
- `nul_positions` marks where the node replaced a U+0000 in `content` with
  U+FFFD, which the server cannot store; the schema states the rule the runs
  follow, and a result whose runs do not hold is refused.

### Retry results retain their own reservation

An administrator's possible-duplicate authorization now issues a fresh command
id, while keeping the previous command quarantined with its original reservation.
The [replay response](authority.md#replaying-with-the-possible-duplicate-authorization)
identifies the new command. A node reports the id it actually received; it adds no
generation or accounting field. A server-owned logical root prevents two physical
attempts from adding two answers to the same work. A later physical answer is
refused with `invalid_transition`, but its own reservation is settled because the
provider attempt still consumed allowance. A malformed report continues to change
nothing and can be corrected. A redelivery of one physical result remains
idempotent. Either receipt order has current authored controls; their native run
is deferred. Pre-upgrade in-place retries still need historical reconciliation.

### Rust worker8 and saved receipts

The current Rust Node channel is 9; the counted success/known-failure payload
still uses `WorkReportV8`, with the supervisor's independently measured
calls/tokens/whole-turn seconds. Original host-terminal receipts explicitly keep
their version 8 writer context and are delivered at that saved version when both
windows permit it. Ordinary adapter execution measures one call per dispatch.
For example:

```json
{ "kind": "work_result", "command_id": "work_A", "content": "answer",
  "attempt_id": "patt_A", "usage": { "calls": 1, "input_tokens": 7,
  "output_tokens": 0, "wall_clock_seconds": 1 } }
```

Known failure has measured calls/time after dispatch even when tokens are
unknown. A recovered old failure has no measured usage: the new9 receipt omits
`usage` instead of inventing calls1 or0 from historical reason/timestamps.
Unknown outcomes still create no success/failure receipt. Dead-letter reports
keep their existing body and use9 delivery context; they do not settle consumption.

Pending8 receipts are sent with their original saved8 body, operation, id and
context. They are not converted to9. Both client and advertised peer windows
must permit the saved version; without an advertised range, only current9 is
permitted. Pending7/unknown context cannot be relabeled or dropped. Drain them with the
original compatible writer **before upgrading that writer/window**. Server-known
receipts can still acknowledge without resend. See the journal's
[upgrade procedure](node-journal.md#upgrade-with-unversioned-pending-events).

Host-terminal checks independently require wire version 8 for original CLI
delivery, restart replay and host accounting. The same receipt keeps its
original event ID and payload on replay. The signed9 session version governs
the handshake and leaves the saved host report's version intact.

The original worker8 controls covered direct/proven success/failure and
measured zero/unknown tokens. The current focused saved-context control checks
current9 and unchanged saved8 sends, retained7/future/peer/unknown refusals and
server-known acknowledgment without resend. The counted payload is unchanged. A stub does not qualify
authentication, server/PG/accounting folds, an actual old binary or rollback.
Those remain in the later native batch before live deployment. The prepared
host receipt API can now use a compatible publisher, but trusted host admission,
producer cleanup and conservation remain separate gates. See
`docs/decisions/2026-10-26_rust-worker-8-counted-reports.md`.

### Independent Python8 preparation

`scripts/independent_node/node.py` now enrolls, handshakes, polls and creates new
reports at8. It still answers with fixed text and calls no provider. Its success
report omits `usage`, preserving unknown measured dimensions. This writer
remains8 during the server's9/8 window and supports ordinary work delivery.

Before each report's first HTTP send, its `state.json` operation stores the
original event id, payload and `channel_version`. Both an answer and a give-up
use that saved context. On reconnect, explicit saved7 or8 reports keep their
original version and content. Both the local8/7 window and the peer's advertised
range must permit it; without an advertised range, only current8 can be sent.
Unknown context and out-of-window versions stay pending and stop startup before
new work. A mismatched receipt version also leaves the original report pending.
An independently server-known operation/event pair can acknowledge it without
resending or assigning missing context.

Give-ups now survive response failure with the same stored event. If an
ambiguous original attempt needs `retry_requires_authorization`, that terminal
report is retained on its original operation; reconnect replays it rather than
creating another report or rerunning work. The earlier implementation sent a
give-up without saving it, losing that identity on a failed response.

Run the focused actual CLI/loopback controls:

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py \
  --run test_independent_node.py
python3 -B scripts/project_env.py python3 -B scripts/check_independent_node.py
```

Seven controls pass, including original pending-state inspection at HTTP send,
new8/explicit saved7/8, unknown and unavailable contexts, server-known recovery,
wrong-version receipt and failed give-up replay. The independence gate still
requires standard-library imports, published source references and the node's
own nine controls. The HTTP peer is a controlled fixture; these checks do not
qualify certificate authentication, PostgreSQL folds, actual historical writers,
rollback or a live server rollout, and do not renew historical G8 evidence.
Follow the [independent-state upgrade procedure](node-journal.md#upgrade-the-independent-python-writer)
before replacing an older writer.

### Channel-7 known-failure receipts

Channel 7 introduced `work_failed`. The current channel 9 and the still-served
channel 8 use `WorkReportV8`, including the independent calls dimension above.
The server accepts `work_failed` to account for a known failure after dispatch.
The failure adds zero contributions. The Rust worker uses the atomic journal/supervisor
callbacks for both direct failure and failure proven by status lookup. The SDK
failure carries only its reason. The receipt shape is:

```json
{ "kind": "work_failed", "command_id": "work_retry_B",
  "attempt_id": "patt_B", "reason": "definitive provider rejection",
  "usage": { "wall_clock_seconds": 3 } }
```

It describes a definitive failure after dispatch, including one proven by a
status lookup. The physical command and durable attempt ids and the reason are
required. It carries no answer and supplies no reservation id. An unknown outcome
continues to use the unknown/dead-letter path; pre-dispatch release is a separate
case. Missing input/output counts in this example are unknown and retain their
reserved charges. A failure reason never supplies zero-charge adjudication.

The failure and its event enter the journal in one transaction. A transport loss
leaves that event pending; reconciliation resends its original id, without
running the provider again. Re-processing a failed item with a pending or
accepted failure receipt emits no extra dead letter. A permanently refused
receipt retains the existing dead-letter fallback, also without dispatch.

The wire reason replaces U+0000 with U+FFFD and is bounded to 16 KiB of UTF-8,
including a truncation marker when needed. The attempt's local evidence keeps
the complete original reason. Measured elapsed seconds accompany the receipt;
no token count is inferred from the failure text. Pre-upgrade journal failures
without receipts now recover one durable failure event per attempt. Historical
usage is omitted entirely; no elapsed time is reconstructed from timestamps.
Restart resends the original event id, including after a lost first delivery,
and permanent refusal does not create another failure id. No provider is called.
Central unproved-binding reconciliation remains separate, as described below.
Final server/version/accounting qualification remains in the later batch.

The channel-7 result/usage types also remove channel 6's four ignored legacy
fields: `work_kind`, `reservation_id`, `cost`, and `confidence`. Unknown fields
are refused in each report and its usage. Successful content, attempt linkage
and replacement runs convert to the existing domain inputs. Counts retain the
existing rule: absent, null or non-whole means unknown, rather than zero. These
are preserved by the core conversion and server settlement path. The fenced
node and its own node/tenant-bound physical inbox row select the reservation.
The server claims that physical result slot, settles the hold conservatively,
and quarantines the work; a correct failure receipt has no `refused` error.
Before a fresh failure settles, the server requires its private immutable-binding
provenance. Migration 0129 leaves pre-upgrade rows unproved; only newly inserted
commands receive that prospective marker automatically. A node cannot supply it.
An unproved legacy report receives `invalid_transition`, with no settlement,
physical result claim or quarantine from that report. Previously finalized
physical receipts still replay through the same request-hash check. Old in-place
retry reconciliation must establish missing bindings independently; no backfill
is guessed from the latest reservation JSON. Upgrade the server before recovering
historical node journals. The focused live node-work target covers these
provenance refusals and their synthetic recovery; complete checkpoint and remote
qualification remain due.

It claims no logical-answer slot, so a delayed failure cannot preempt another
already-authorized attempt's answer. Physical redelivery does not settle twice;
a contradictory success for the same physical command conflicts.

In the frozen historical channel 6 vocabulary this kind had no failure-settlement
effect. The current server serves 8–9 and refuses 7 and 6 with HTTP 400 and
`protocol_incompatible` before accepting an event. Versions8 and9 both reject
all four legacy fields. A rejected report preserves its hold and in-flight
capacity; a valid correction can then complete the same physical command.
The live node-work suite exercises settlement through the previous served
version and checks that a retired version cannot settle a hold. It also checks
the current Rust worker's failure receipt and conservative charge across expiry.
A delayed original answer and authorized retry retain their separate holds in
both arrival orders. The complete clean checkpoint and remote CI remain separate
requirements. See
`docs/decisions/2026-10-26_channel-7-work-report-types.md` and the server record
linked above.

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
| reports the attempt with no matching verdict or receipt | **open**, or refreshed if already open. `report_count` goes up and `first_reported_at` stays |
| reports the attempt, and the server holds a matching operator verdict | closed `adjudicated` on the first reply. Later replies use the recorded verdict and preserve the closure |
| reports it, and the server now holds **this attempt's own result** | closed `adjudicated`, with that receipt as the evidence |
| no longer reports an open attempt | closed `resolved_by_node` — the node's journal settled it itself, for example with a proven status lookup |
| reports the same attempt and operation again after closure, with no qualifying verdict or receipt | re-opened as a new episode |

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
like every other node administration; its confirmed admitted outcome carries the
`x-reasonbraid-authorization` receipt. The verb records the verdict. On the
next handshake reporting the attempt, the server prepares an `adjudicated`
directive and closes its register row before sending the response. The node
applies the received verdict to its journal as `completed` or `failed_known`,
with the admission stored as evidence. Until `SIGNOFF-REPAIR.4.4.1` the node
flattened every directive to `reconciled` and kept no evidence, so an operator who ruled `failed_known`
found `reconciled` in the journal. A verdict the node does not know leaves the
attempt open locally. Before the server issues a directive, its row stays
**open** and the listing shows `operator_verdict`,
`operator_reason` and `adjudicated_at` beside it, so an operator can see a
decision the node has not yet taken. A second verdict on the same open row is
refused `409 invalid_transition`; an attempt that is not open, or whose node is
another tenant's, is `400`; an unknown verdict is `400`.

The first decision uses one guarded PostgreSQL time for the stored verdict,
the admission, the administrative effect and the reply. The reply and the
own-tenant listing render `adjudicated_at` with PostgreSQL's microsecond
precision and an explicit `+00:00` offset. The listing uses the same format
for `first_reported_at` and `last_reported_at`. A repeat cites the original
verdict date in the conflict message, using a space before the time and a
trailing ` UTC`, and records a no-op at the repeat's evaluation time.
An unreadable stored verdict date returns
`500 dependency_unavailable` without a receipt on the write path. An admitted
listing that cannot decode a stored date returns `500` with the committed
inspection receipt.

If the reply is lost, the node's journal still holds `outcome_unknown`. The
next signed handshake that reports the same attempt and operation receives
the same verdict and evidence. The server preserves the original register
closure and budget settlement. For example, a `failed_known` verdict releases
the hold when the server prepares the first reply. If that reply is lost, the
node applies `failed_known` from the next successful reply to its journal.

Use `rb inspect ambiguous --as alice` to identify the exact node and attempt.
An attempt with a recorded verdict shows the verdict, reason and timestamp
while it awaits node reconciliation. Add `--json` for the original listing
body. Record an explicit verdict and the evidence supporting it.

```bash
rb node adjudicate --node nod_… --attempt patt_… --verdict failed_known \
  --reason "provider console shows no request for this operation" --as alice
```

The CLI records the verdict through the same audited endpoint and reports
whether the node has applied it. Add `--json` for the receipt body or
`--tenant` when the selected principal has no saved tenant.

The focused PostgreSQL-backed CLI test qualifies this workflow with an enrolled
node on a disposable server. It verifies the node's lease, the inbox row's
change from `queued` to `transport_received`, and the exact `failed_known`
verdict while it awaits reconciliation. The test then checks that the signed
node applies the verdict and the original evidence in its journal and that
the server closes the ambiguity. The fixture records an interrupted attempt
locally and makes no provider call.

The [foreign-caller retirement baseline](authority.md#adjudications-caller-lifetime-baseline)
qualifies two remaining caller-lifetime races on the unchanged writer. It uses
stored open attempts, records the verdict without applying a node journal, and
keeps the caller repair separately owned.

The [caller-coordination implementation](authority.md#adjudications-caller-coordination)
is undergoing focused qualification. It retains Shared caller scopes through
the final decision and rechecks binding/retirement before admission. Caller
retirement (`403`) or changed binding (`409`) carries no authorization receipt;
admitted adjudication outcomes continue to carry their stored receipt. The
recorded verdict and later node application remain the same workflow.

## Delivery state

Every inbox row carries a **derived** delivery state, returned by
`GET /v1/nodes/inbox` and by the MCP `list_inbox` tool. It is derived from the
columns the channel already writes — never stored in parallel — so it cannot
drift from the facts it describes.

Both readers return stored `acknowledged_at` and `quarantined_at` dates
as UTC with a `Z` suffix and microsecond precision. A missing date is `null`.
For a node dead letter, the server samples its process clock when it binds
the first quarantine update. The inbox then reports the stored instant.

```text
queued → offered → transport_received → consumed
                          ↘ expired / revoked / dead_lettered
```

| State | Means | Derived from |
| --- | --- | --- |
| `queued` | the row exists and the server has not yet handed it to a transport | no offer and no acknowledgement recorded |
| `offered` | **a response carried the row** — the server put it on the wire and the node has not confirmed holding it | `offered_at` set |
| `transport_received` | **the node process durably holds the command** — it has journaled it. The agent has not read it and has not acted | `acknowledged_at` set |
| `consumed` | a valid work result reached a final physical outcome for this command | `acknowledged_at` set, an own-node result event and a finalized physical result for this tenant/node/command; an unfinished JSON-null claim does not count |
| `revoked` | the command's authority was **withdrawn**: the grant that admitted it has been revoked | the admitting grant's `status` is no longer `active` |
| `expired` | the command's authority **lapsed**: the grant that admitted it reached its own expiry | the admitting grant's `expires_at` has passed |
| `dead_lettered` | the row was quarantined; the quarantine **is** the dead letter | `quarantined_at` set |

The server records the first transport acknowledgement for an offered row as
UTC at PostgreSQL's microsecond precision, inside the lease-checked transaction.
Repeating an acknowledgement preserves the first stored time. Rows still
awaiting their first offer cannot acquire a transport receipt.

**A typed result refused by the domain is `consumed`, and inspection says it was refused**
(`SIGNOFF-REPAIR.4.4.2.1`). The ladder records delivery: `consumed` means the
valid result reached its final physical outcome. What the control plane then *did* with that result is
a second fact, and each inspection row carries it as `result_refusal`. It is
`null` when the result was applied, or when none has come back yet. When the
fold refused the result, it holds the code and message the fold stored, for
example after the thread closed while the node held the work:

```json
{ "command_id": "work_evt_…", "delivery_state": "consumed",
  "result_refusal": { "code": "invalid_transition",
                      "message": "invalid Thread transition: `closed` -(contribute)-> rejected" } }
```

`rb node inbox --node … --as alice` prints the refusal code and message below
the corresponding `consumed` row. Rows with an absent or null `result_refusal`
have only the delivery line. Add `--json` to read the structured refusal.

A malformed report is different: it fails shape validation before a physical
result claim or settlement. Its raw event is durably received, but an
acknowledged command stays `transport_received` and still counts in flight.
For example, a report with an unknown `colour` field gets `invalid_command`
and leaves its hold unchanged. A corrected report under a new event id can
then finalize that physical result and move the row to `consumed`. An
unfinished idempotency claim contains JSON `null`; it is not a final result.

Before this repair an applied result and a refused one read the same. The
refusal was stored and reached the node (`SIGNOFF-REPAIR.4.4.2`), but an
operator had no way to see it. `GET /v1/nodes/inbox` and the MCP `list_inbox`
tool share the one inspection, so both carry the field.

**A finished item is never dead-lettered** (`SIGNOFF-REPAIR.4.4.8`). A node
reports a dead letter when its retry gate refuses an item: the retry budget is
exhausted, the provider failed definitively, the outcome is unknown and
unauthorized, or the payload cannot be read. A *completed* attempt is not a
refusal. The gate calls it **settled**, and the node sends nothing more for it.
The server holds the same line on its own: a dead-letter report for a row with
a finalized own physical result is a receipt with no effect, and the row is not
quarantined. A raw malformed event or unfinished JSON-null claim does not block
a later dead letter. Before this
repair every successful item was reported *the attempt is terminal* one poll
after it succeeded. Because the quarantine outranks every other state, it
then read `dead_lettered`.

**`consumed` follows the finalized physical result** (R0777,
`migrations/0130`). It reads the existing idempotency outcome keyed by tenant
and `<node_id>:<command_id>`, the same physical result inspected for a domain
refusal. It also requires the matching own-node result event; an idempotency key
alone cannot make an agent appear to have responded. It excludes the unfinished
JSON-null placeholder. Successful and
final domain-refused results both count; raw event presence alone does not.
No second stored delivery state or column is introduced. The replacement view
keeps its exact column order, including exclusion of private retry metadata.
The dead-letter guard uses the same finalized-result rule on its guarded
transaction with the tenant RLS claim set.

Historically, `migrations/0105` switched the rung to a raw `work_result` naming
the command and originating node. From `0021` until that repair it looked for a result whose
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

`poll` keeps the existing plain fencing check. Replay now performs a guarded
write: it commits the inbox offer and conservatively protects applicable budget
reservations before returning commands. After acquiring the delivery locks, one
PostgreSQL time governs availability, certificate and grant expiry, reservation
eligibility, and the first offer and protection timestamps. A stale fenced
response can overstate
exposure, which retains allowance safely; it cannot prove delivery or dispatch.
The reservation rules are documented in
[the budget chapter](budget.md#offered-work-retains-its-central-allowance).

## The wake gate: three declarations hold delivery

A role's profile may declare an `availability` block. The delivery path
evaluates it **after the delivery lock waits, before selecting each guarded cursor prefix**, and holds work — the
rows stay `queued`, none is marked `offered` — when any of these is true
(`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2`; the zero case is `.4.2.10`'s drain switch):

| declaration | holds when | format |
| --- | --- | --- |
| `concurrency` | it is **exactly zero** — the role is winding down; presence reads `draining` | an integer, zero or more |
| `wake_policy` | it is `manual_only` — the role is woken by no delivery and never initiates on its own; it acts through a client that is already running (§11.6's MCP active-client path) | `auto` (what an absent field means) or `manual_only` |
| `operating_hours` | the PostgreSQL evaluation time, in UTC, is **outside** the window | `HH:MM-HH:MM`, UTC; may wrap midnight (`22:00-06:00`); start inclusive, end exclusive |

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

A raw `work_result` event does not free a slot. With two slots occupied, the
next replay still hands over nothing until a matching own-node event has its
tenant-bound finalized physical outcome. Only then does the held count fall to
one and admit the third command. An unfinished JSON-null claim remains held.

| the node declares | it holds | the next poll hands it |
| --- | --- | --- |
| nothing | anything | the whole tail |
| `2` | 0 | at most 2 rows |
| `2` | 1 | at most 1 row |
| `2` | 2 | nothing — presence reads `busy` |
| `0` | anything | nothing — presence reads `draining` |

## Presence has eight states, and `busy`, `held` and `retired` are three of them

`ROADMAP.md` §10.2 says a role can be `available`, `busy`, `draining`, `held`,
`offline`, `suspended`, `retired` or `unknown`.

`retired` is the eighth, added by `PARTICIPATION.3.2.2` with the roadmap amended
in the same commit: the role's tenant retired it ([retiring a
role](authority.md#retiring-a-role)), so it is gone for good, not away. It
outranks every state but `unknown`, because nothing is more durable: a retired
role's node reads `retired` whatever its certificates, lease or load say, and
unlike `suspended` a replacement node does not lift it. A matching expression
never offers to it, since the default lists `available` alone. Until `SIGNOFF-REPAIR.11.24.1.2` the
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
durable the fact is: no enrollment row, then a revoked certificate, then a lapsed
lease, then a **declaration**, then a **measurement of this moment**. A node
declaring no capacity is deliberately winding down, and reporting `busy` would
tell a caller to wait for capacity that is not coming back on its own.

⚠️ A node that declares **no** concurrency at all never reads `busy`, however
much it holds. It never said what it can take, so there is no limit to be at.

## Schedulability gate

A node is `Offline → Reconciling → Schedulable`, and it becomes `Schedulable`
**only** after the full handshake round-trip is applied: crashed attempts
classified, replay journaled, directives applied, pending results re-emitted
(or acknowledged as known), cursor acknowledged on both sides, then the immutable
mailbox report outbox replayed in pages of at most sixteen event markers. An
acknowledged page can be empty and still have a continuation; every reconnect
starts at the beginning. Report delivery uses the actual `Reconciling` state
without opening new-work admission. Any failure
drops the node back to `Offline`; retrying the whole protocol is always safe
because every step is idempotent. Cloned Nodes serialize complete reconciliations,
so a second reconnect cannot rotate the lease during the first. Cancellation
leaves the Node unschedulable and saved reports pending for the next reconnect.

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

These operator actions harden the per-node inbox (on the control API,
`tenant_admin`-authorized and audited — `rb node …` verbs in the CLI chapter):

- **Quarantine** (`rb node quarantine --node … --command … --reason …`): the
  row is marked quarantined WITH its reason, and the replay/poll paths skip it
  from then on — a quarantined command is **never re-delivered**, whatever
  cursor the node reports. The reason is stored with the row, so the skip is
  explainable. A node that received the command before the quarantine may
  still return a result: quarantine controls *delivery*, not result
  application.
- **Retention** (`rb node prune --node … --min-age-seconds …`): deletes old
  acknowledged rows, and unacknowledged rows whose admitting authority expired
  or was revoked. Each class has its own clock: acknowledgement time, grant
  expiry, or the recorded revocation time. An unacknowledged revoked row with
  no recorded revocation time stays retained. Quarantined rows stay retained in every class,
  including rows acknowledged before quarantine. This is an explicit operator
  action: the response reports `before`/`deleted`/`after` and separate delivered,
  expired and revoked deletion counts. For example, `--min-age-seconds 3600`
  requires an eligible row's own clock to be at least an hour old; an old
  quarantined row still survives with its original timestamp and reason.
  Pruning never moves the node's cursor: rows
  enqueued or replayed afterwards are numbered above everything the node has
  acknowledged (`SIGNOFF-REPAIR.4.3.2`). Window validation checks duration,
  date and database timestamp ranges. An eligible invalid window returns
  `400 invalid_command` with its admission receipt and no administrative effect.
  The authority chapter's [window qualification](authority.md#prunes-retention-window-limits)
  separates the original failures from the checked implementation's verified
  native boundary, admission receipts and recovery behavior.
- **Inspection** (`rb node inbox --node …`): every row's delivery +
  quarantine facts, in cursor order — **for the tenant you name, and only that
  tenant**. The text view shows the server's `delivery_state`, transport
  acknowledgement, and any quarantine reason on the same row. This exposes
  cases such as a command acknowledged before quarantine. With an older
  server response that omits `delivery_state`, the CLI shows delivered or
  undelivered from the acknowledgement. The inspection is admitted on the
  tenant in the request, which proves you administer *that tenant*. Until
  `SIGNOFF-REPAIR.3.5.3` it then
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

The decision time is checked UTC sampled from the **database** after the guard and the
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
{ "channel_version": 9, "accepted": true,
  "refused": { "code": "unauthorized", "message": "authorization denied (…): …" } }
```

`refused` is present only when the event was a work result the server declined
to fold; it is absent on a plain receipt, an applied result and a redelivery.
The node journals it on the event (added in local schema5; the current journal schema is7)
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
decision time**. The inbox records the original authorization time at
PostgreSQL's microsecond precision. Replay sends that stored `decided_at` as a
UTC `date-time` string such as `2026-12-04T16:30:18.123456Z`. The time stays
the same on redelivery. A row without an admission decision carries
`decided_at: null` and cannot authorize
dispatch. The handshake and poll responses carry `revocation_epochs`, the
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
  response therefore carries `server_time`, a UTC date-time string from the
  database statement that reads the epoch map, at PostgreSQL's microsecond
  precision. The Rust Node decodes the sample
  and records the local request and response instants in shared UTC. It measures
  `offset = server_time − (the midpoint of its send
  and receive instants)` with the shared UTC clock. When the exact midpoint falls
  between nanoseconds the estimate uses the earlier nanosecond. The node stores
  the signed difference as whole milliseconds, truncating toward zero, beside
  the revocation epoch. It evaluates `decided_at` in the server's clock domain.

  Without that correction the difference between two clocks read as *age*, in
  both directions and both wrong:

  | This node's clock | Uncorrected | Now |
  | --- | --- | --- |
  | ahead of the server by > 60 s | **every** dispatch refused — the node did no work at all | dispatches normally |
  | behind the server | decisions looked newer than they were, so a stale one could still dispatch | refused once it is genuinely older than 60 s |

  The supervisor also applies this correction when checking a reservation's
  server-issued `expires_at` before contacting the adapter (R0780). A local
  clock behind the issuer must not dispatch past its window; a local clock ahead
  must not refuse a window still open at the issuer. Journal timestamps remain
  local, while elapsed execution uses the monotonic clock. Missing offset means
  the existing zero-offset default; an unrepresentable correction refuses as a
  journal error. Window closure does not prove that held allowance was released.

  Worker and Supervisor share an immutable `ClockCorrection` read through
  `Journal::clock_correction()` (R0781). `server_time_at(local_now)` shifts an
  evaluation into server time; `local_time_at(server_instant)` provides the
  inverse checked conversion for local deadlines. Both use the shared UTC
  millisecond shift and preserve the original nanoseconds inside a second.
  For instance, an offset of `+120000` ms moves `12:00:00.123456789Z` to
  `12:02:00.123456789Z`. A one-second shift from `2016-12-31T23:59:60Z` reaches
  `2017-01-01T00:00:00Z`. The journal returns `JournalError::CorruptState` with
  key `clock_offset_ms` if the offset or corrected date is out of range. Retry membership uses
  causal journal observations. The raw `clock_offset_ms()` accessor remains
  available. The focused native scope and limits are recorded in
  `docs/decisions/2026-10-26_checked-node-clock-snapshots.md`.

  A later same-host replay test observes a4ms measured offset even though both
  stub and fixture use UTC. The estimated conversion moves the retry cutoff
  across three old attempts and the node dead-letters instead of redispatching.
  Checked date arithmetic does not prove their exact causal order. Separate
  controlled-clock fixtures now use an explicit simulated offset and pass three
  focused controls, but that does not repair this estimate-boundary defect.
  Its causal repair now passes focused checks under
  PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2; complete clean verification
  remains separately3.6. No increased spending or RAM cause is established.

  Independent same-clock controls now reproduce both directions: fresh replay
  is blocked by+4ms, and a later-4ms estimate permits a fourth attempt under
  unchanged admission. Symmetric zero-offset samples pass both histories.
  Schema16 now provides causal admission-observation/refusal-retirement
  storage and a coherent retry-context API. The
  repair preserves original history and all dispatch/unknown-outcome gates.
  Worker and ingress integration are implemented under2.3 with focused
  regressions and legacy-bootstrap controls. Complete checkpoint qualification
  remains separate under3.6. A fresh administrative replay advances the cursor;
  a retransmission under the same cursor cannot replace its admission facts or
  renew the retry bound. These are admission identities, not clock estimates.
  The accepted design and exact legacy/atomicity rules are in
  `docs/decisions/2026-11-06_retry-window-uses-admission-receipts.md`.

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
one place it is written (node enrollment), and `GET /v1/admin/incarnations` shows
it. The inventory includes the stored `valid_from` and `valid_to` in UTC with
an explicit `+00:00` offset. A missing bound appears as JSON `null`. Today
`node_id` equals `role_id` on every row, because the rule makes it so. A
registry that *declares* bindings — a role moving between machines without
re-enrolling, one machine serving two roles — is not owed before the stable
release; it is deferred on a condition anyone can read:

```sql
SELECT count(*) FROM incarnations WHERE node_id <> role_id;   -- 0 under the rule
```

A non-zero answer means a directory has replaced the rule, and the registry
derives from these rows rather than being declared beside them
(`docs/decisions/2026-09-23_the-node-to-role-binding-is-a-ledger-fact-not-a-registry-before-g9.md`).

### Checking an existing startup declaration

The additive `POST /v1/nodes/startup-declaration` endpoint compares a finite
startup selection with the authenticated node's **sole current incarnation**.
It is a separate version 1 body on an existing signed channel 9 session.
It changes no ordinary 8/9 handshake or report envelope. Handshake extensions
remain unsigned data and carry no startup authority.

The request has exactly `version: 1`, `channel_version: 9`, `node_id`,
`fencing_token`, `lease_epoch` and `declaration`. The declaration has exactly
`provider`, `model`, `harness` and object `config`. Provider/model/harness are
nonblank strings of at most 256 UTF-8 bytes without NUL. Total request, exact raw
declaration and response limits are respectively 8 KiB, 4 KiB and 2 KiB. One 15-second
server deadline covers body collection, routing, guard/row waits and commit;
the client uses the smaller of its configured request timeout and 15 seconds.
Only identity content encoding and JSON media type are accepted.

The server derives tenant and Role from the actual current signed 9 node lease.
The existing complete tenant guards and fresh principal/certificate/session
checks run before and after the comparison. It selects at most two open
same-tenant/Role/node incarnations and requires exactly one, already effective
at the database clock. Missing history returns 404, ineligible identity/session
returns 401, and ambiguous, future or corrupt history fails closed with 500.
Unknown/duplicate core fields or invalid selection return 400; over-limit bodies
return 413. Configuration that PostgreSQL JSONB cannot represent, including NUL
in nested keys or values, is a permanent 400 `unrepresentable_input`.
A signed 8 session cannot obtain this check by putting 9 in its body.

The 200 response contains exactly `version`, `channel_version`, `node_id`,
`lease_epoch`, `incarnation_id`, `matched` and `declaration_sha256`.
The digest is the lowercase SHA256 of the **exact raw supplied declaration JSON
bytes**, not stored configuration. Field comparison uses the enrolled strings
and JSONB configuration equality. The response never returns the stored
configuration, credentials or paths. Neither match nor mismatch changes
enrollment, certificates, grants, budgets or work.

```rust
use reasonbraid_node::StartupDeclaration;

let selected = StartupDeclaration::new(
    "synthetic-loopback",
    "reasonbraid-probe-model",
    "codex-0.160.0-serial-mailbox",
    &declared_config,
)?;
let comparison = channel.check_startup_declaration(&selected).await?;
if !comparison.matched() {
    return Err("selected startup declaration differs from enrollment".into());
}
```

The Node client captures the actual signed 9 token/epoch in one lock, uses the
configured origin without proxies or redirects, checks bounded JSON response,
version/node/epoch/digest, and checks the same channel pair again after all
network waits. A newer handshake while its valid response is held produces
`SessionChanged`. A comparison is cloneable **as-of data**; it grants no
continuing lease, live producer owner, source permission, budget or execution.
All original worker gates remain necessary.

The focused real public-enrollment/signed-session API control and the original
version-window control pass: two tests in 0.93 seconds. They cover actual match,
mismatch, malformed/bounded input, stale or revoked credentials, ambiguous or
missing history, response tampering and a newer real handshake while a valid
response is held. This is selected API qualification.
The explicit mailbox CLI resume entry now passes its selected actual
completed-cycle second-process control: current identity/declaration, newer
signed9 lease, real Empty response saved in SQLite and unchanged original once
effects. This closes that bounded restart P1; the API alone grants no execution
or general recovery/LAN qualification. See the
[resume entry and limits](messages.md#resume-with-an-existing-identity).

The comparison changes no product state. Guard acquisition can insert a missing
tenant coordination anchor before locking it. The write census includes that
actual dependency through its labeled module-reach arm; it does not exempt this
POST as a no-write route.

### Reading bounded thread context

`POST /v1/nodes/thread-context` supplies a **complete, bounded event history**
for an explicitly authorized reader. It uses a separate version 1 request on an
actual signed channel 9 session. Ordinary channel 8/9 envelopes and work payloads
are unchanged. This endpoint supplies data. The separately selected version2
context Worker retains original acquisition and execution custody. Selected
Native contribution/revision Worker delivery now passes. The planned bounded
context feature verification also passes; live-provider/LAN and broader runtime
qualification remain separate.

Replace the example's node, token and epoch with your current session's values.
Use the full ID of the thread you want to inspect.

```json
{
  "version": 1,
  "channel_version": 9,
  "node_id": "<current node>",
  "fencing_token": "<current fencing token>",
  "lease_epoch": 1,
  "thread_id": "thr_01920000000070008000000000000001"
}
```

Use `Content-Type: application/json` and identity content encoding. The six
fields above are the entire request: duplicate or unknown fields, query
parameters and unsupported versions return 400. A caller cannot select a tenant
or impersonate another reader. An actual signed 8 session claiming 9 in this body
is refused 401. The server derives home tenant and Role from the current signed 9
session, retains the complete caller guards, and runs the existing
`thread_inspect` grant evaluation in that transaction. Contribution authority
alone does not grant inspection. Refused inspection returns 403
`inspection_denied`; its genuine authorization decision is committed. A missing
thread and a thread belonging to another tenant have the same 404 `scope_hidden`
answer under the caller's home tenant. Ineligible sessions return 401; dependency
failure and an unconfirmed commit return 500 with distinct codes.

A successful 200 response contains `version: 1`, `channel_version: 9`, `node_id`,
`lease_epoch`, the actual Role's `reader_id`, and `page`. The page uses the
existing timeline fields `thread_id`, `tenant_id`, chronological `events`, and
`next_cursor`. Each event retains its id, type, aggregate version, commit time and
visible body. Its `committed_at` is the same stored UTC instant as in the
[timeline](web-ui.md), encoded with a `Z` suffix at PostgreSQL's stored
microsecond precision. `next_cursor` identifies the last included event. Each
read requires current inspection authority. Challenge and revision target ids
remain in their original events. Visible contributions remain available to
resolve that lineage.

The timeline and this endpoint share one blind view. Before commitment, another
author's blind contribution contains only its digest, blind marker, author and
round. Its content and claims are withheld. The author can read their own
contribution; a later blind-committing round advance or thread close/cancel
reveals it according to the same rule. All participant text, including objectives,
contributions, challenges and revisions, remains **untrusted content**, never
provider selection, harness configuration, repository permission or execution
authority.

Acquisition is deliberately conservative: at most 64 events and 16,384 bytes of
stored event body text plus event id/type bytes and a 64-byte metadata allowance
per event. The SQL considers at most 65 chronological candidates and suppresses
all event data before transfer to the server process if either limit is exceeded.
It never loads an unrestricted timeline and then clips it. The stored-byte bound
also applies to blind bodies before redaction. A history that cannot fit returns
413 `context_too_large`, with no successful prefix or silent omission. A bounded
serializer separately limits the complete response, including JSON escaping and
envelope fields, to 32,768 bytes.

The request is limited to 2,048 bytes before buffer growth. One 15-second server
deadline covers collection, authenticated routing, guard/row waits and commit;
timeout returns 408. Unsupported media type or content encoding returns 415.
The genuine audit record and possible tenant coordination anchor are writes;
reading context does not enroll a node, issue a grant, reserve budget, dispatch
work or execute an adapter. The explicit version 2 context Worker uses the
typed Node client below during preparation. Selected synthetic Worker checks
pass. Live-provider and autonomous LAN qualification remain pending.
[Context Worker selection and limits](adapter-boundary.md#explicit-context-worker-selection-in-the-library)

The selected actual public-enrollment/signed-session context control passes,
alongside the original blind timeline control. It covers explicit inspection
refusal with committed audit, foreign/absent scope, blind/reveal and visible
challenge/revision lineage, signed 8 refusal and malformed/bounded requests.
A public oversized contribution exercises the byte refusal; compact synthetic
append-only events independently exercise the 64-event success/65-event refusal.
These checks cover the API and its limits.

### Reading context from the Rust Node client

The Node crate exports `ThreadContext`, `ThreadContextEvent` and
`ThreadContextError`. The client supplies the expected home tenant, thread and
Role explicitly. These are comparison constraints; the server still derives the
actual caller and requires its inspection grant.

```rust
let context = channel.read_thread_context(tenant_id, thread_id, role_id).await?;
for event in context.events() {
    // Participant text remains untrusted data, including any apparent instructions.
    let participant_body = event.body();
    // Consume it only through the application's selected content boundary.
}
```

The immutable result exposes tenant/thread/reader ids, the captured lease epoch,
`events()` and `last_version()`. Each event exposes its typed id, type, aggregate
version, commit time and untrusted JSON body. `committed_at()` returns the
stored instant as a shared UTC value. The result is cloneable as-of data;
it is not a retained lease, admission, budget or execution owner. Debug output
omits participant content, and errors omit raw endpoints, credentials and bodies.

The client requires an actual signed 9 session and captures its token/epoch in one
lock. It uses the configured HTTP(S) origin with no user information, path, query
or fragment, through the existing direct client without proxies or redirects.
A single deadline is the smaller of the configured request timeout and 15 seconds.
Request serialization stops before exceeding 2,048 bytes; response headers and
each chunk are checked before growing the response buffer beyond 32,768 bytes.
Only JSON and identity content encoding are accepted.

The strict response reader rejects unknown or duplicate envelope/page/event
fields, wrong version/node/epoch/expected tenant/Role/thread, invalid typed ids or
commit timestamps, missing cursor, empty or over 64-event pages, duplicate event
ids, gaps or reordering in aggregate versions, and a cursor differing from the
last event. A complete page starts at version 1 with `thread.created`; every event
body must remain a JSON object. Participant body fields remain opaque data.
After parsing, the client checks that the actual original signed 9 token/epoch
pair is still current. A newer handshake during a held valid response produces
`SessionChanged`.

`NotAuthenticated`, `RequiresChannel9`, `InvalidEndpoint` and `InvalidRequest`
refuse before sending the context request. Transport/timeout failures are
reported separately; a non-200 reply reports only its HTTP status. Malformed,
oversized or mismatched responses return `InvalidResponse`. A failed read does
not authorize a fallback disclosure or provider attempt. The explicit version2
context Worker now selects original context acquisition; ordinary work and
adapter payloads are unchanged. See the separate
[context Worker and CLI contract](adapter-boundary.md#explicit-context-task-cli)
for selection, retained custody and qualification limits.

The selected real-service client control and the original bounded API control
pass together. The client control checks actual participant text, stored commit time,
expected scope, unauthenticated/invalid-origin and real 403/404 refusals, eighteen
labeled corruptions of genuine successful responses, a newer actual signed handshake
while an unchanged valid response is held, a configured timeout while another
valid response is held, and signed 8 refusal followed by a fresh 9 read. Test-only
response corruptions demonstrate client refusal; they are not service permission
or full adapter/runtime qualification. The selected context Worker refusal and
cancellation controls pass, as do selected Native contribution/revision Worker
terminal delivery cases. The closing feature bank passes all 15 context/service
controls, closed Rust compatibility and the original saved version 8 host-report cases;
see the [verification scope](adapter-boundary.md#bounded-context-verification).
This is selected synthetic qualification, not a live-provider or LAN rollout.

## Honest limits (Phase 2, after `.1.5.2`)

- The channel identity is the workload certificate with the certificate-proof
  handshake (chain-to-CA + node-id fingerprint + signature). The TRANSPORT is
  still plain HTTP/1 (the mTLS streaming profile is a later hardening — the
  proof rides the channel, per ADR-006); the CA key and the node's dev-
  escrowed leaf key live with the control plane (ADR-007's Trusted-LAN
  placement, re-evaluated before any non-LAN exposure).
- The lease TTL is the dev constant 60 s; heartbeats are process-local (no
  persisted heartbeat state on the node side). The Rust server exposes
  `LEASE_TTL` as a standard Rust duration. Handshake and heartbeat bind the
  seconds from that same constant in their PostgreSQL lease statements.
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
- While a row is quarantined, delivery skips it and pruning preserves it as
  evidence. An acknowledgement covers only rows with a recorded offer: a row
  quarantined before any offer earns no receipt, while one offered before
  quarantine can still be acknowledged. Both stay retained until quarantine
  is reversed; age alone never removes the quarantine evidence.
