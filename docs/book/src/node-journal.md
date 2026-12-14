# The node journal

## In short

Every ReasonBraid node keeps a durable local journal in SQLite. It records what
the node observes locally: commands received, local operations, provider
attempts, emitted events and acknowledgements. Its central rule is that a fact
is saved before the boundary it describes is crossed, above all before work is
dispatched to a provider. So after a crash, an attempt that may have reached the
provider becomes `outcome_unknown`, and the node neither guesses nor retries
silently. Operators can inspect the journal with the read-only `rb-journal`
tool.

## What the journal owns

Every ReasonBraid node keeps a durable local journal in SQLite
(`ROADMAP.md` §11.4, §17.1, §17.4). The journal owns **locally observed facts** —
received commands, local operations, provider attempts, emitted events, and
acknowledgements — while the PostgreSQL control plane owns desired commands and
delivery attempts. This chapter describes the Phase 0 journal: what it records,
the durability it enforces, how a crash is recovered honestly, and how operators
inspect it.

## What it records

| Record | Purpose |
| --- | --- |
| `commands` | A command received from the control plane, deduplicated by command id (transport redelivery records nothing new) |
| `operations` | The local execution unit; keyed 1:1 on the command, so a duplicated command never creates a second local operation |
| `attempts` | One supervised provider attempt and its state (`prepared` → `dispatched` → `completed`/`failed_known`/`outcome_unknown` → …) |
| `attempt_transitions` | The before/after boundary ledger has one row per state change in the same transaction. Each row stores its UTC instant with a `+00:00` suffix. |
| `outgoing_events` | Original event body/operation and intended channel context, with acknowledgement state and the server cursor at acknowledgement |
| `host_budget_scopes` | Original physical-attempt, command, authorization and reservation binding with finite host limits and a frozen local deadline |
| `host_call_holds` | One immutable original maximum per proposed inner provider call |
| `host_call_facts` | Append-only dispatch, unknown, measured terminal or proven-unused facts; effective charges preserve every original hold |
| `host_budget_closures` | Durable stop gate preventing new holds or dispatch markers, without erasing outstanding charges or late evidence |
| `host_turn_finalizations` | First counted terminal receipt linked atomically to its closed scope and outgoing event, with original outcome/duration/time |

## Durability

The journal runs SQLite in **WAL** mode with **`synchronous=FULL`** — the
conservative development profile (`ROADMAP.md` §11.4: WAL alone is not a
power-loss guarantee). The profile is verified on the live connection at open and
recorded in the journal's `journal_meta` table, so an operator can always see
which durability the writer actually enforces (connection pragmas are otherwise
invisible to other readers). `PRAGMA quick_check` is surfaced by the inspection
CLI for integrity checks.

Source builds use bundled SQLite 3.54.1 from `libsqlite3-sys 0.39.1`. The
workspace supplies the SQLx 0.8.6 SQLite driver from `vendor/sqlx-sqlite/`
with a source patch for the bundled bindings and explicit migration timing
conversion. The journal's reported schema version tracks ReasonBraid's
applied migrations.

## Prepared mailbox journal data

Schema11 adds a separate typed mailbox store. It keeps the ordinary thread
`commands`, `operations`, `attempts` and event path intact; it creates no dummy
thread or WorkItem. The current worker/channel still follows that existing path.
These new data APIs do not enable automatic mailbox execution.

| Record | Meaning |
| --- | --- |
| `mailbox_claims` | Original request intent and immutable tenant/recipient/node/issuing-epoch context, recorded before a future RPC. |
| `mailbox_controller_claims` | Schema19 keeps at most one active controller Claim and immutable first checked Empty decisions. Schema20 atomically moves an accepted terminal cycle to its separate marker; scheduling DATA supplies no receive/producer custody. |
| `mailbox_controller_retirements` | Schema20 keeps the immutable first terminal event and retirement time after actual joined-host or never-hosted closure/report/acceptance checks; canonical claim and accounting history remains. No hold credit or native owner is reconstructed. |
| `mailbox_commands` | Complete original command, canonical JSON and source-body SHA256 digests, original source/root/reservation/policy/window and first local receipt time. |
| `mailbox_transport_receipts` | Fixed server exposure/receipt instants, saved only after the complete local command is durable. |

The current writer opens and migrates journals through schema20. Six selected
current-schema controls pass for mailbox data, attempt recovery, fixed reports,
receipt paging, local budget admission and ordinary retry history after reopen.
Their rollback, corruption refusal, immutable replay, conservative uncertainty
and retained-hold assertions remain intact. This is focused SQLite verification;
installed older binaries, deployment rollback and full runtime qualification
remain separate.

The complete thirteen-test mailbox journal family also passes on schema20,
including controller Claim/Empty history, local Call maxima, boundary rechecks,
and known, unused and unknown settlement cases. The run executes all thirteen
tests with no failures or ignored tests in 6.58 seconds. The earlier 5.94 GiB
admission refusal started no build/test; this later run was freshly admitted at
11.22 GiB against the unchanged 6 GiB floor. These are current library/storage
results; installed-old-binary compatibility and full runtime remain unqualified.

For example, the journal can first record a request intent, then save the full
original command in one serialized SQLite transaction. A second read-only
connection can observe that complete data before the node acknowledges command
transport. The write transaction binds the claim marker and full command together:
if insertion fails, neither a marker nor a partial command is committed.

The data-only Rust entrypoints are `prepare_mailbox_claim`,
`record_mailbox_original` and `record_mailbox_transport_receipt`. Historical
reads are `mailbox_claim`, `mailbox_command` and `mailbox_transport_receipt`.
`MailboxClaimContext` restricts expected tenant, recipient, node and issuing epoch;
it is not proof of a current authenticated node. Recording New or reading a
snapshot creates no original host, provider-call owner or current permission.
The command snapshot's Debug output omits participant data.

Rust exposes the claim creation and original-command recording dates as
`UtcTimestamp` values. SQLite writes the same UTC offset `+00:00` and
fractional precision. A replay of either write retains the first date.

The original body frame does not contain an exposure timestamp. The journal
therefore leaves the transport receipt absent until an actual server receipt
supplies it; it never substitutes the reservation's issue time. A first receipt
may arrive after the dispatch window. Its receipt instant is bookkeeping and
never renews that window, changes a hold or acknowledges the input message.

Rust exposes the original exposure, receipt and first local recording as
`UtcTimestamp` values. SQLite keeps their existing UTC text, such as
`2026-12-04T18:35:12.123456789+00:00`. Reopening an existing journal reads the
same dates at their stored precision.

Exact duplicate context/command/receipt data preserves the first instants. A
changed key, scope, payload or receipt conflicts. Once the claim marks a complete
body as recorded, a missing child or invalid digest is incomplete history;
re-presenting data does not repair it. Reads retain expired original data, with
no inferred present eligibility. Canonical JSON preserves full bounded participant
text and u64 policy/resource values without SQLite numeric coercion. The core
413049-byte command allowance also bounds the stored UTF-8 JSON.

The new records contain no credential or profile/path selector. WAL/FULL and
foreign-key enforcement still come from the existing journal open contract.
Local recorded times remain in the local clock domain; original command windows
remain server data. Fresh clock/policy/current-node checks belong to later
admission, not these historical read methods.

Remote Empty/known-without-BODY outcomes and dedicated inspection/CLI delivery
are owned by the prepared client slice. Existing `rb-journal` counts remain the
ordinary thread/host views. Protected local
opt-in, local root budgets, original pending lifetime, host integration and
production channel9 activation remain separate implementation owners. No provider
is invoked by these storage methods.

## Prepared mailbox attempt boundaries

Schema12 adds `mailbox_operations`, `mailbox_attempts` and
`mailbox_attempt_transitions`. They bind one fixed original local attempt to each
complete mailbox command. They remain separate from thread operations and do not
invoke a provider. No second attempt can replace the original after failure,
uncertainty or a changed session.

The data APIs are `prepare_mailbox_attempt`, `record_mailbox_dispatch`,
`close_mailbox_before_dispatch`, `mailbox_attempt` and
`recover_mailbox_attempt`. Preparation requires the complete original command.
Each write acquires BEGIN IMMEDIATE before reading its binding and history.
An immutable operation marker preserves the attempt identity even if a child
row is missing. Exact duplicate preparation or dispatch keeps the first times;
a changed attempt identity conflicts.

Rust exposes the original creation, last update and transition instants as
`UtcTimestamp` values. SQLite keeps the existing UTC text and precision. For
example, a dispatch recorded at `2026-12-04T18:35:12.123456789+00:00` keeps
that time on replay and after reopen.

The original host uses `record_mailbox_budget_dispatch` to commit the guarded
possible-dispatch boundary before it starts a producer. A committed marker
classifies the provider as **possibly contacted**. The host can supply further
evidence of contact, output or usage. The transition and its status projection
commit together. Another read-only connection can observe the committed boundary
before external work begins.

```rust
// Storage illustration only. Current admission and actual producer custody
// are independent requirements of the later Node/host integration.
journal.prepare_mailbox_attempt(command_id, attempt_id, prepared_at).await?;
journal.record_mailbox_dispatch(command_id, attempt_id, dispatch_at).await?;
// The original caller may cross its external boundary only after this commit
// and after all actual current policy, budget and custody gates permit it.
```

Recovery reads and validates the complete original command, fixed operation
binding and canonical ProviderAttemptState transition chain. It changes
`dispatched` to `outcome_unknown` once, retaining the original attempt id.
Repeated recovery preserves that first uncertainty instant. A still-prepared
record remains unchanged. These are historical boundary classifications; neither
reading nor cloning a snapshot creates a producer, admission or retry permission.
Even an expired command can be inspected and classified without renewing it.

Only a still-prepared record can close through
`close_mailbox_before_dispatch`; a repeated close preserves its first instant.
Once possible dispatch was recorded, this API refuses that closure. Actual proof
of unused work after the boundary belongs to the later original-host path. No
classification releases a hold, fills missing usage with zero or ACKs an input.

The reader checks every sequence, state-machine edge, identity and final status/
time projection. The current acyclic machine allows at most four history rows,
including creation; the query reads at most five and refuses an excess. Missing
attempts, missing history or a terminal projection without its chain are
incomplete history. Re-presenting the same or a new attempt does not repair it.
Native storage errors retain their underlying cause; outward domain diagnostics
omit participant text.

The focused SQLite control covers rollback of preparation, dispatch and recovery
when a real history trigger refuses an insert, durable boundary visibility,
reopen, sticky uncertainty, prepared closure and corrupt-history refusal. Generic
thread counts stay unchanged. Actual host completion, paid admission, retained process custody, client delivery, production
activation and full feature qualification remain separately owned work.

## Prepared fixed mailbox reports

Schema13 adds `mailbox_report_bindings` and `mailbox_outgoing_reports`.
The new immutable binding table keeps the fixed original command/attempt/event
marker without adding constraints to existing tables. The report writer commits its complete payload, event
id, intended version9, delivery disposition, state and transition history in one
BEGIN IMMEDIATE transaction. An insertion failure rolls all those writes back.
One physical command freezes one report; another event id or changed payload,
attempt or disposition conflicts instead of creating another paid attempt.

`record_mailbox_report` accepts a typed MailboxReport with independent optional
u64 usage counts. It preserves a full65536-byte valid answer, zeros, absent
counts and counts above a hold exactly. It stores bounded canonical report JSON
and its SHA256 digest. The core393524-byte allowance bounds stored UTF-8 JSON;
unknown dimensions never become zero through this storage path.

Delivery disposition is explicit and immutable:

| Disposition | Stored attempt classification |
| --- | --- |
| `Ordinary` answer or completed nonpublishable output | Completed; the actual original producer must independently establish completion. |
| `Ordinary` named failure after possible dispatch | FailedKnown; the actual producer must independently establish that known failure. |
| `Ordinary` named local refusal before dispatch | FailedBeforeDispatch; an execution-failed reason cannot stand for work that never began. |
| `Ordinary` unknown outcome | OutcomeUnknown. |
| `CompletionUncertain`, including an archived answer | OutcomeUnknown; retaining valid text never supplies missing completion proof. |

For example, an original producer with retained answer data but uncertain
completion can freeze its conservative intent:

```rust
journal.record_mailbox_report(
    event_id, &report, MailboxReportDisposition::CompletionUncertain, now,
).await?;
let saved = journal.mailbox_report(report.command_id).await?;
// The exact event, report and disposition are retained for later reconciliation.
// Reading saved data never creates a host, completion or delivery owner.
```

This API stores assertions, not authenticated provider telemetry or an original
host proof. It invokes no provider, publishes no reply, releases no hold and ACKs
no input. Actual host integration must independently establish original
completion before choosing ordinary known success/failure. An uncertain saved answer cannot become
ordinary success merely because it survived a restart. The private prepared
`report_uncertain` wire operation archives this immutable report under unknown
accounting, including exact saved Answer data. It does not publish or credit
zero counts. An explicit Admin+Send correction can publish saved data while
original execution stays unknown. Per-command Node outbox transport is described
below; original host proof and complete controller integration remain independent. The DATA journal creates
no producer or completion owner.
See [uncertain delivery](messages.md#conservative-uncertain-report-delivery).

Exact replay preserves the first event, payload, version, disposition and local
recorded instant. A prepared-only closure may receive its first named no-dispatch
report later; an already-recovered unknown may receive its first unknown intent.
Neither refreshes the original terminal/uncertainty time. Completed/failed-known
records without their fixed report are incomplete history and are not repaired
into new intent.

Rust exposes the report's first local recording date as `UtcTimestamp`.
SQLite keeps the existing date text, for example
`2026-12-04T18:35:12.123456789+00:00`. When a retained host intent retries
an interrupted settlement, it uses the first recording date. The server
acceptance has its own timestamp.

`mailbox_report` returns checked historical DATA even after original expiry.
Attempt readers also validate a marked report's full payload, digest, identities,
version, disposition and state relationship. A missing marked payload or invalid
digest refuses reads, recovery and resubmission without repair. Debug for the
saved report omits participant text. Original scope comes from the complete
command and attempt binding, with no new tenant/node/reservation selectors.

The focused SQLite control covers actual report-insert rollback, atomic visibility
from a second read-only connection, full answer/count preservation, exact replay,
identity/body/count/disposition conflicts, reopen, conservative uncertain answers,
predispatch refusal and missing/corrupt report refusal. Fixed server acceptance
receipts and bounded pending enumeration are described below; actual network
handling, current session/policy/budget gates, process custody and full feature
qualification remain separate. Ordinary8 transport remains unchanged in the current9/8 window.

## Prepared mailbox report receipts and pending pages

Schema14 adds immutable `mailbox_report_acceptances`. It stores the actual first
server acceptance's event, command, version9, positive accepted lease epoch,
closed state and server acceptance instant, plus a separate local recorded time.
It adds no constraint to an older table. `record_mailbox_report_acceptance`
serializes the complete original command/attempt/report/receipt checks before
writing. Exact replay preserves the first receipt and local time; a changed
accepted epoch, state or instant conflicts.

The accepted epoch belongs to the first server receipt. A later delivery under
a replacement lease must retain that old value; it must not substitute the
current outer lease. Server acceptance time and local recorded time have distinct
clock domains. Neither is used here to infer current permission or usage.

Both dates use `UtcTimestamp` in Rust and keep their existing SQLite text. For
example, a server acceptance at `2026-12-04T18:35:12.123456789+00:00` can be
recorded locally at `2026-12-04T18:35:13+00:00`. A later replay returns the
original pair even when the journal has reopened.

Receipt state must agree with the fixed original intent:

| Saved intent | Permitted server acceptance state |
| --- | --- |
| CompletionUncertain, including a saved answer | OutcomeUnknown only. |
| Ordinary unknown outcome | OutcomeUnknown only. |
| Ordinary answer | Answered or ClosedNoReply; a wire-verified replay can preserve earlier OutcomeUnknown. |
| Ordinary known failure or nonpublishable output | ClosedNoReply; a wire-verified replay can preserve earlier OutcomeUnknown. |

`mailbox_report_acceptance` returns historical checked receipt DATA. Recording it
marks that fixed report delivered locally; it authenticates no provider result,
changes no original report/disposition, releases no hold and ACKs no input. An
unknown accepted report leaves its original uncertainty intact. Actual transport
must independently verify the expected event/command and current authenticated
session before giving these values to the journal.

`pending_mailbox_reports(after, limit)` scans **1 through16 event markers** per
page in ascending event-id order. The limit counts scanned markers, including
acknowledged entries, rather than the number of returned pending reports. The
page validates every scanned original chain and receipt before omitting an
acknowledged entry. It starts from immutable binding markers, so a missing full
report cannot disappear from the pending view. A malformed stored receipt or
missing marked report returns incomplete history without a partial successful
page.

An empty pending page can still have `next_after`. Always follow that cursor:

```rust
let mut after = None;
loop {
    let page = journal.pending_mailbox_reports(after, 16).await?;
    after = page.next_after;
    for saved in page.reports {
        println!("{}", saved.event_id); // inspect fixed pending identities
    }
    if after.is_none() { break; }
}
```

This cursor is correlation DATA, with no authority or execution-owner semantics.
The page API bounds each read, not the total size of a caller's full traversal.
Its coherent read transaction and saved context do not themselves permit a
network send. Ordinary8 remains unchanged in the current9/8 window; automatic Node integration,
actual host completion/custody, protected policy, local root budgets, rollout and
full qualification remain separately owned work.

The focused SQLite control covers first/repeated/conflicting receipts, invalid
version/epoch/event/command/state, insert fault, read-only refusal, second-reader
visibility and reopen. It also covers empty-page continuation, unknown receipt
restrictions and corrupt-receipt/missing-report refusal before omission. Generic
thread counts and fixed report payloads stay unchanged. No network or provider
is invoked by these methods.

## Deliver a frozen mailbox report

`Node::deliver_mailbox_report(command_id)` sends only an existing immutable
journal report. The caller supplies no body, counts, event, disposition, tenant
or recipient. The checked original command supplies scope and issuing node;
another node refuses before network I/O. This is explicit mailbox9 transport on an original signed9
session. The
production9/8 route is mounted; ordinary8 vocabulary is unchanged. Normal
`Node::reconcile` also delivers this outbox after ordinary cursor synchronization
and before becoming schedulable. Retained-controller automation remains separate.

```rust
match node.deliver_mailbox_report(command_id).await? {
    MailboxReportDeliveryProgress::Recorded(receipt) => {
        println!("{}", receipt.acceptance.event_id); // transport history only
    }
    MailboxReportDeliveryProgress::Deferred => {
        // Offline: the same fixed report remains pending.
    }
}
```

Node clones serialize these deliveries. A pending report needs a schedulable
Node for this public method and its actual current channel capture; the channel rechecks the token/epoch
pair before send and after the bounded strict response. Ordinary intent sends
`report`; CompletionUncertain sends `report_uncertain`, preserving a saved full
answer and unknown accounting. Reopening can resend that same fixed event,
payload, version and mode under a newer carrier lease. It restores no producer,
known-completion owner, reservation or cutoff.

Only the actual returned first acceptance is recorded. A receipt originally
accepted under epoch7 keeps epoch7 and its server time even when resent under
carrier8. Once local acceptance is recorded, replay returns that historical DATA
without another RPC, including while Offline. Local recorded time stays separate
from the server acceptance time. Cancellation, an uncertain exchange, refusal or
an acceptance-write failure leaves the immutable intent available for same-ID
reconciliation; no new execution obtains a lost acknowledgement. Missing marked
history refuses without repair.

An ordinary known report may replay an earlier conservative archive. The strict
wire reader requires `replayed: true` for its OutcomeUnknown acceptance; the
journal now records that conservative transport history without changing the
local report, disposition, attempt or budget. Storage DATA alone authenticates
no response: the actual transport owns replay/session checks. Uncertain reports
still cannot accept a known Answered or ClosedNoReply result. The receipt DATA
promotes no execution or local resource credit. Delivery issues no separate input
ACK: the real server report service owns guarded reply/quota/central settlement
and ACK effects; those effects are outside these loopback client controls.

Four focused controls pass, including actual loopback HTTP/SQLite canceled send,
reopen/new carrier/old first receipt, full65536-byte body, ordinary/uncertain/
unknown modes, clone one-RPC replay, wrong actor/event/new-unknown/refusal/pair,
SQL failure and missing-history refusal. These use seeded report DATA and qualify
no signed server, TLS, host/VM/provider completion, central reply or full feature.
Bounded page delivery is described below; the selected actual retained-controller
composition is recorded separately under PEER-COLLAB.4.4.6.5.4.

## Deliver one pending report page

`Node::deliver_pending_mailbox_reports(after, limit)` scans one checked page and
uses the same per-command delivery for each pending identity. `limit` must be
**1 through 16 markers**, including already accepted reports. It returns a
`MailboxReportDeliveryPage` with `recorded` receipts, `deferred` command IDs and
`next_after`. Receipts are observed transport history; concurrent delivery may
have recorded one before this call reaches its command. There is no promise of
one new RPC per returned receipt.

```rust
let mut after = None;
loop {
    let page = node.deliver_pending_mailbox_reports(after, 16).await?;
    for receipt in page.recorded {
        println!("{}", receipt.acceptance.event_id);
    }
    if !page.deferred.is_empty() {
        // Offline: stop this sweep; restart from None after reconnecting.
        break;
    }
    after = page.next_after;
    if after.is_none() { break; }
}
```

An empty page can still have a continuation: accepted markers consume the scan
bound, so follow `next_after` even when both vectors are empty. The whole scanned
page is checked before the first send, including accepted entries that will be
omitted. Corrupt acceptance or missing marked report history fails the page
before network I/O.

Each acceptance is committed before the next exchange. If a later delivery
fails, no successful page is returned, but earlier receipts stay durable. Retry
with the **same input cursor**; those earlier accepted reports are omitted and
remaining reports reconcile their exact saved intents. Caller cancellation has
the same durable-progress rule. Failed or canceled transport never creates a
replacement event, body, mode or execution.

`next_after` describes this marker scan, not delivery completion. An Offline
page can have deferred IDs and `next_after: None`. Start from `None` on a new
sweep or reconnect to revisit deferrals and newly inserted earlier event IDs;
never persist a scan cursor as an all-delivered watermark. One call is bounded;
a caller's full traversal has no total-page bound. This explicit method starts
no background worker and reconstructs no original host or producer. The normal
reconnect path uses a private delivery phase while actually `Reconciling`,
following every continuation before admitting new work. It starts at `None` each
time and serializes reconnects across Node clones. A response or journal failure
returns the Node to Offline; cancellation leaves it unschedulable. Neither case
changes the fixed report, grants credit, nor reconstructs a producer. A later
replay retains the peer's first acceptance even when its delivery lease is newer.
Signed-service and whole-feature qualification remain later owners.

Two additional focused paging controls pass across runs: accepted-marker empty
continuation, invalid limits, Offline reopen, later refusal with durable earlier
receipt, same-cursor retry and missing accepted history before send. These
seeded loopback DATA checks remain separate from original completion and full
feature qualification. PEER-COLLAB.4.4.5.6.5.2.2 owns this result.

A separate two-case Native controller control now connects actual
`start_mailbox_host`, original Call/source/worker completion and root joins to
these outbox APIs. It passes full65536-byte Answer and sticky prior-unknown
report delivery, canceled HTTP, acceptance INSERT failure, fixed retry/first
receipt and Offline replay. Original local accounting and native custody stay
unchanged by delivery. This uses a loopback report responder and qualifies no
signed-service reply/quota/central settlement/ACK or whole feature. See
[the composed controller](messages.md#deliver-the-original-controller-result)
for the flow, command and limits; PEER-COLLAB.4.4.6.5.4 owns the result.
Current Native known/prior-unknown verification after unused-host
implementation is owned by PEER-COLLAB.4.4.6.3.3.2.2. Focused prepared grammar and
actual bounded HTTP compatibility also pass under PEER-COLLAB.4.4.6.6.1, closing
only the selected single-Call host scope. Ordered Calls, independent channel8
preparation/drain, signed service effects and full feature qualification remain
separate; no terminal row or report DATA supplies the next Call's authority.

## Ordered local request custody

The actual Python producer can retain a successor through
`call.prepare_next_inputs()` after its original private reply and local guest
write. The root derives the next slot from its actual retained request chain,
keeps all predecessors and preserves the first cutoff. Direct predecessor close
follows root order and remains pending while later I/O borrows source files.
This supplies local custody, with no Node reservation, paid admission, source
completion, known charge or release. See
[the ordered request example](messages.md#prepare-the-next-original-request).

The fixed coordinator now selects `source.run_calls()`, which retains one
actual VM job and every ordered request. It watches the original VM FIFO and
requires the actual VM join plus a final FIFO check to end that local flow;
body-exit flags and empty polls alone do not suffice. Its focused diagnostic
controls are owned by PEER-COLLAB.4.4.6.4.2.3.2.2.1. See
[the ordered controller](messages.md#run-ordered-original-calls).

Aggregate answer/lifecycle publication now checks every retained original
producer and uses the actual last Call's terminal labels. Answer writes retain
all private reply/delivery bindings and every typed-label snapshot; cleanup
lifecycle inspects all operations without reopening closed files. The fixed
coordinator follows this path for multiple Calls. These remain local DATA.

Node known accounting now has a bounded all-original consumer entry, owned by
PEER-COLLAB.4.4.6.4.2.3.2.2.2.2. It requires the complete ordered receive registry,
every budget allocation exactly once, private accepted source/native joins and
actual final worker/current root authority. Public usage and terminal DATA grant
no credit. The single-Call entry remains compatible, and an earlier unknown
still keeps all original holds.
PEER-COLLAB.4.4.6.4.2.3.2.1 owns the underlying native-pipe custody controls.
Child3 actual Native multi-Call verification remains pending after the complete
aggregate implementation. Earlier composed Native results apply to their
recorded worker inputs; these changed worker sources have no renewed Native
qualification yet. Schema18 and ordinary8 remain unchanged; current9 admission is separately guarded.

## Prepared local mailbox budget ledger

Schema15 adds `mailbox_local_roots`, `mailbox_local_holds` and a nullable local
budget marker on mailbox attempts. Old-field-only writes leave that new marker
alone; no old field or unique key is narrowed. The root/hold tables are separate
from ordinary thread budgets. These library APIs reserve local ledger headroom;
they return DATA and create no original Node, authenticated session or host owner.
Actual Node/host custody remains independent of these DATA APIs; the original
known-settlement integration is described below.

`reserve_mailbox_local_budget` takes a complete prepared mailbox command and an
operator-selected repository-relative policy file. It begins IMMEDIATE before
reading original command/attempt/root history or loading the actual protected
policy. A missing policy or recorded server-clock correction refuses new local
admission. Input consent, tenant/recipient, sender/kind and whole-body capacity
must match. The clock correction is a measured estimate, not a secure clock or
credential; actual Node/session checks remain independent.

Rust's `ClockCorrection::server_time_at` and `local_time_at` accept and
return shared `UtcTimestamp` values. A measured offset of `+5000` ms maps
`2026-12-04T18:35:12.123456789Z` in the local clock to
`2026-12-04T18:35:17.123456789Z` in the server clock. The reverse projection
returns the original local instant. Out-of-range projections return a typed
journal error. Journal writes record the sampled local instant, and server
applicability checks use its corrected evaluation time.

```rust,ignore
let (recorded, hold) = journal.reserve_mailbox_local_budget(
    command_id, "target/mailbox-operator/policy.json",
).await?;
// Both New and Existing are ledger DATA. Neither authorizes a provider start.
```

The local ledger reserves the **complete original central envelope**. Local
per-attempt/root limits must cover it; the ledger never silently reduces the
original amounts to make a message fit. Resource values use bounded JSON and
checked core arithmetic, preserving complete u64 values without SQLite signed
integer coercion. Overflow refuses the new admission without a partial hold.

The first admitted command freezes a root keyed by tenant, recipient and exact
original root message reference. Its effective per-attempt/root limits, reply
depth and slots are the narrower original-central and founding-local values.
Its local cut is the earlier converted original root expiry and local policy
expiry. Later commands must retain the original central root data. Current local
policy may narrow admission; it cannot raise the founding ceiling, reset depth
or extend the stored cut.

Local time is sampled after acquiring the write lock and reading policy/history.
The original server window is checked using the recorded clock correction;
local policy and frozen root cuts are checked in the local domain. The hold's
cut also includes original reservation expiry and its finite wall envelope.
Unknown/missing correction or an unrepresentable/closed window refuses. No caller
can supply an evaluation instant to this admission method.

Adding the held whole seconds preserves the sampled local time's fractional
precision. For example, a three-second wall envelope starting at
`2026-12-04T18:35:12.123456789Z` contributes
`2026-12-04T18:35:15.123456789Z` to the cutoff. The earliest applicable time
becomes the stored deadline. An envelope outside the supported UTC range
refuses before the hold is recorded.

The original reservation opens at issue and closes at expiry. For an expiry
of `2026-12-04T18:35:15.123456789Z`, the immediately preceding UTC instant is
`2026-12-04T18:35:15.123456788Z`. In Rust, use
`expiry.checked_sub_duration(std::time::Duration::from_nanos(1))` to compute
that boundary in the same clock domain. The method returns `None` if the
result would fall outside the supported calendar.

A root counter, original attempt markers, full hold set and founding command
must agree. Each hold is checked against its complete original command/attempt,
source scope/root, full amount, captured policy bytes/digest, clock/window and
fixed deadline. The reader scans hold metadata in pages of at most16, validates
one original chain at a time and aggregates without retaining all participant
bodies. The total scan still depends on retained root history. A missing marker,
hold or founding history refuses rather than reconstructing or resetting budget.
Marker/root/hold writes commit together; an insertion failure rolls back the new
marker and provisional root/counter change.

`mailbox_local_hold` and `mailbox_local_root` inspect checked historical data.
Root creation, hold admission and the stored deadline are shared UTC
timestamps. The journal keeps their existing storage spelling, such as
`2026-12-04T18:35:12.123456789+00:00`, and reports the same instants after
reopening a database written by older Nodes. The retained host exposes
that local deadline and uses the captured offset to map it to the server
deadline for the run.
An exact existing reservation returns its original hold and times, including
after expiry or policy-file removal. Its stored policy is a bounded snapshot of
that original read, never a continuing claim about the present file. A new call
with current policy data cannot turn this replay into a paid-launch owner.

Unsettled attempts retain their full resources and slot. Expiry, a saved
terminal report, an accepted receipt or reported zeros supply no completion
proof and earn no credit. The original known-completion path below can settle
once after its native owners join. The actual never-hosted closure below can
also settle proved unused work. Ordinary DATA reports, including reports
saved before schema18, keep the full original hold and slot. Ordinary8 stays
unchanged; rollout and full feature qualification remain separate.

The selected SQLite control verifies full hold/root persistence, rollback after
a real hold-insert fault, competing connections for one remaining envelope,
founding ceilings after policy widening, u64max storage and checked overflow.
An actual unchanged write transaction crosses an original expiry and refuses
admission after the wait. Unknown/zero-report/expiry retains holds, historical
replay/reopen is fixed, old-field-only updates remain accepted, and missing hold
history refuses. This is focused ledger evidence, not actual old-binary,
producer, authenticated Node or full feature qualification.

## Settle an original known mailbox completion

Schema18 adds immutable `mailbox_local_settlements` and a nullable immutable
attempt marker. The record binds the original command, attempt, event, first
report time and conservative charge. The full original hold and per-Call maxima
remain historical records. Old-field-only writers leave the new marker alone.

`Node::record_mailbox_host_known` and the bounded
`Node::record_mailbox_host_known_calls` choose the first report under the original
custody lock and join all retained native owners. Only that path can create the
private joined-completion borrow required by the journal's accounting writer.
It commits the terminal transition/history, fixed report/binding, settlement and
marker together in one immediate transaction. Failure rolls them all back;
cancellation retains the original intent for exact retry. A known replay must
find the same complete settlement, never manufacture one from a saved report.
Neither a reopened journal nor a copied report/hold can construct the borrow.

The aggregate entry borrows1..8 actual consumers and requires an exact match to
all original receive slots and budget allocations. Each earlier completion must
already be privately accepted with source0/reader/Dispatch joins; the final
consumer supplies current worker/root authority and the final answer. An expired
earlier cutoff grants no renewed source/key use. Checked sums preserve
independent unknown dimensions, including checking known subtotal overflow after
an unknown appears. For `(1, Some(2), Some(3))` plus `(1, Some(5), None)`, the
saved usage is calls2/input7/output unknown/wall unknown. The ordinary atomic
writer charges calls/input, retains full output/wall and releases the completed
slot once; full hold and admission history stay unchanged.

The Node test binary now compiles in release mode, and the selected usage test
passes under P1 child3.1. This checks type integration and arithmetic, including
independent unknowns and overflow. The selected actual Native two-Call positive
also passes under child3.2.1: two distinct public CLI requests and original
source completions, final full answer/worker/VM/root joins and closed keys precede
one calls2/input2/output2 settlement. Wall remains unknown and held; full hold,
per-Call maxima and cutoff remain history, and Offline replay adds no charge.
The physical terminal reader derives the last actual Call from the complete
bounded received sequence. The six-list original-consumer control now compiles
and passes one complete selected Native run: all exact refusals preserve the
original first-choice/attempt/root state and absent report/settlement, then the
same correct list settles once and replays Offline. Two earlier worker-EOF and
final-current failures remain unattributed/P1 under child3.2.2.1.2.2; a later
pass does not establish stability or close their causes. New private bounded
fixed-worker type/location diagnostics and Rust cause/cut observations support
any attributable recurrence. The final capture-only directory-identity guard
has seven passing entrypoint controls and now participates in R1479's selected
current-Main Native pass (one test in 29.56 seconds). Neither older failure recurred; their P1 remains
before affected runtime qualification. The selected nullable/cut and
first-choice/fault/cancel/retry proofs are described below; these focused
controls do not establish stability or full qualification.
The omitted-earlier-usage composition now also passes one current Native
control in 25.97 seconds, alongside its 17 TLS controls. Despite known final
usage, missing earlier input/output remain unknown: their full original holds
and the wall hold remain, token charges stay zero, and calls2/slot release/
settlement occur once. All native joins, closed keys and exact Offline replay
pass. The earlier test-only mode equality is fixed and verified. The separately
owned earlier-cut, final-cut and fault/retry results follow; older unknown
causes still retain their qualification gate.

The accepted-earlier-cut control also passes a final Native run in 29.49 seconds.
After accepted source0, the same earlier budget/input checks refuse `Expired`
and its retained credential refuses `Source(InvalidData)`. They grant no new
use; the original accepted completion still contributes to one aggregate while
the final consumer/root remain current, followed by all joins/closed keys/once
accounting and Offline replay. This earlier-cut proof does not imply closure of
older unknown causes or full qualification.

The final-consumer expiry control now passes one Native run in 23.63 seconds.
After actual worker0 acceptance, crossing the same final cut refuses a first
known report with `Source(TimedOut)`, preserving attempt/root/phase and absent
report/settlement. Honest unknown recording retains full holds and the slot,
without charges; original cleanup closes all keys/joins all native owners and
both terminal entries replay the exact unknown report Offline. This control
uses compact normal input with the full final answer and unchanged deadlines;
its initial maximum-input EOF was captured as publication deadline expiry.
Older lost causes and full qualification remain separately owned.

R1484's ordered first-choice control passes both sequential Native fixtures in
29.92 seconds. Unknown wins while the final completion is current and remains
exact through known entry, cleanup and Offline, retaining full holds and the
slot with zero settlements/charges. The known-first fixture uses the real
settlement-abort trigger and a canceled SQLite-blocked retry: report/accounting
roll back, original intent/event/time survive, and unknown entry while Offline
persists the exact known choice. Calls2 settle once; missing earlier usage keeps
token/wall holds full. All native joins, closed keys, immutable original history
and exact replay pass. See the linked owner contract for the focused command
and limits. Independent node8 preparation/drain integration is next; full9 and
older unknown-cause qualification gates remain separate.

See [the complete owner contract](messages.md#retain-a-known-ordered-host-outcome).

Each root exposes `held` and `charged`. Their checked sum is the effective
resource burden used by new admission and current paid-boundary checks:

| Original maximum | Known completion reports | Retained `held` | Measured `charged` |
| --- | --- | --- | --- |
| calls1, input10, output10, wall3 | calls1, input2, output unknown, wall unknown | calls0, input0, output10, wall3 | calls1, input2, output0, wall0 |
| Same | All dimensions explicitly0 | All0 | All0 |
| Same | All dimensions unknown | Full original maximum | All0 |

The stored conservative charge equals known observations with each missing
dimension charged at its original held amount. The root view keeps unknown
amounts in `held`; zero in the measured view for an unknown dimension is never a
zero measurement. The original report preserves that unknown. Above-hold values
are preserved, never clamped; checked aggregate overflow refuses the transaction.

An actually joined known completion releases its concurrency slot even when
some resource counts remain unknown. Admissions are cumulative and never reset.
An unknown outcome keeps every original resource amount and its slot; a late
answer cannot change it. Prepared-only refusal remains separate and earns no
credit through its ordinary report DATA API. Marked missing, conflicting or
noncanonical settlement history refuses without repair or renewed execution.

Six focused SQLite budget controls pass. The previously recorded optimized original Node
composition passes all four cases: full exact answer, absent token usage,
explicit zero, and an immutable prior unknown. They verify original source0/
worker0 and all native/root joins, once-only held/charged totals and correct slot
release versus retention. Detailed result: PEER-COLLAB.4.4.6.5.3.2.2. Composed
known-write recovery now also passes an actual settlement-insert failure followed
by cancellation of an independently SQLite-blocked retry while Offline. The
pending original keeps its exact known event/report/time and full budget until
the original unknown-report entry commits that same known choice. No token count
is defaulted and confirmed replay settles once. This selected sequence is owned
by PEER-COLLAB.4.4.6.5.3.3; broader fault/full feature qualification remains
pending. Selected controller composition is described above. No report delivery, server settlement,
reply, quota or input ACK follows from local accounting.

## Release a never-hosted original

`Node::close_mailbox_original_before_dispatch` now atomically records known-unused
local accounting for an actual original that has no host. Under its original
preparation mutex, it fixes the named refusal and explicit zero counts, verifies
the exact optional hold and lends a private nonconstructible proof to the journal.
No copied report, terminal flag or reopened history can create that proof.

The strict transaction admits only Prepared/FailedBeforeDispatch and a named
nonexecution failure with all four dimensions explicitly zero. A held original
gets one immutable schema18 settlement and marker together with its terminal,
binding and report. Its root view becomes `held=0`, `charged=0`, `slots=0` for
that attempt, while the full original hold, deadline and cumulative admission
remain unchanged. New competing admission can use the released local capacity.
No schema/version change or central settlement is involved.

A no-hold original can close without inventing a reservation, but refuses an
unexpected hold or accounting marker. Exact retry requires the same timestamp
and complete first settlement; a saved DATA report without it cannot be promoted.
Unknown/missing usage, execution-failed reason, possible dispatch, malformed or
missing marked history refuses. Public `record_mailbox_before_dispatch_report`
remains a DATA-only writer and releases nothing, including when counts are zero.

The focused Node control and four settlement controls pass rollback at report
and settlement insertion, canceled blocked-write/Offline retry, exact replay,
reopen, unchanged full hold, public DATA refusal and competing headroom. Native
joined-completion mechanics keep their directly affected ledger controls; no new
VM or whole-feature qualification is claimed here. Attached-host unused proof
uses the separate actual-host operation described below. See
[actual pre-dispatch closure](messages.md#close-an-actual-original-before-dispatch)
for the API example; PEER-COLLAB.4.4.6.3.3.1 owns this result.

## Resolve an attached host before dispatch

`Node::record_mailbox_host_unused(&host, reason)` uses a separate private original
host borrow. It holds the original mutex and requires actual host/original/hold
identity, strict Prepared history and the private unreturned-intent lifecycle,
with no startup or Call registration. All those factories require the sealed
local intent returned only after Dispatched. No phase/absence/row DATA alone
creates this proof.

The first private Unused choice fixes its ordinary named refusal, event/time and
all explicit zero counts. It closes new work and commits through the strict
unused report/settlement transaction above. Repeat and Offline retry verify the
same first intent and accounting; the unknown entry point can replay that choice
without converting it into unknown or bypassing its original evidence. Known
completion retains a separate kind and still joins actual native owners first.

A possible Dispatch, a different terminal kind or an already-saved public DATA report
refuses unused credit. Root resources and slot stay held for unknown work.
HostClosedBeforeDispatch is checked inspection DATA after actual confirmation;
HostTerminalPending remains pending even if a write's commit is uncertain. No
live host is reconstructed after reopen.

Implementation and two focused HTTP/SQLite controls pass under
PEER-COLLAB.4.4.6.3.3.2.1. Child2 now passes the affected selected Native
known/prior-unknown composition: actual startup and all root joins precede known
credit; prior unknown retains its first report/full hold; fixed outbox retry and
receipt-write failure preserve local accounting. No source changes were needed.
This is single-Call synthetic evidence; broader9 remains deferred. See
[the actual-host API](messages.md#record-a-never-started-attached-host) for the
example and exact conditions. Schema18, ordinary8 and central effects are unchanged.

## Prepared local mailbox boundary records

`record_mailbox_budget_dispatch` records one first budget-checked possible-
dispatch intent. It begins IMMEDIATE before reading the complete original
command/attempt/root/hold or the actual protected policy. The supplied expected
hold must match every frozen field. Only prepared state can transition through
this API; a dispatched/unknown/repeated call refuses instead of returning an
idempotent success that could be confused with another first start.

```rust,ignore
journal.record_mailbox_budget_dispatch(&original_hold, policy_file).await?;
// This wrote journal DATA. It did not create a Node/host owner or invoke work.
journal.check_mailbox_budget_startup(&original_hold, policy_file).await?;
// Actual original Node/session/custody and producer checks remain mandatory.
```

The gate loads current policy and the required recorded server-clock correction,
then samples actual local time after the write wait and history/file reads.
Original server/local windows, frozen root and per-hold cuts, depth, the complete
original envelope, aggregate retained amounts plus charges and active slots
must still fit. Runtime/provider names stay bound to the original policy. A smaller current answer cap refuses
this frozen context; a larger cap cannot enlarge the original source restriction.
No referenced profile or credential file is opened by these journal operations.

The transition uses the canonical attempt state machine. Status and history
commit together; a later history-insert failure rolls the provisional status
back. Competing connections cannot both record the same first transition.
Repeated intent and recovery unknown leave the original time/history/hold intact.
No supplied result or reported count alone gives headroom credit.

`check_mailbox_budget_startup` performs the same fresh serialized local checks
for an already-dispatched record without writing another boundary. It observes
current revocation, missing policy or expired original cut after the marker.
It is an as-of-data check, with no continuing permission to act later. Actual
Node/host startup must check again at its real boundary, using the original
private retained owner, current identity/session and exact qualified producer.
The current repository still has no enabled mailbox producer.

Before Node ownership is added, a current server Handle+Send conjunction is
required. Prepared claim/inspection checks Handle; the conjunction currently
exists in publication. The missing pre-producer check is owned by
PEER-COLLAB.4.4.5.5.1 before any producer can be enabled. Historical audit IDs,
local budget success or participant-supplied permission flags cannot replace
that actual authenticated context. No no-Send live paid path is claimed observed.

A copied hold, a successful check or a generic dispatch record supplies no
original custody. The later Node layer must combine genuine current context
with its private one-shot owner, retain that owner through cancellation/errors
and give the actual host its original input. An unconfirmed commit cannot be
interpreted as safe to start another producer or retry a paid attempt.
Already-started report bookkeeping keeps its separate delivery path.

The selected SQLite control covers exact-context and policy/profile/answer/slot/
clock refusals, read-only writes and a real history-trigger rollback. Two
connections race one prepared transition; one succeeds and the other refuses.
Startup sees revoked/missing policy, and unknown/replay never creates another
first success. During an actual unchanged write-lock wait, policy revocation is
observed after acquisition. Another wait crosses a frozen local cut while a
newer policy widens its own window; the original cut still refuses the marker.
These are local data-gate results, with no provider, Node/session/host proof or
actual commit-fault qualification. Those remain separate implementation/full
verification owners. Schema15 and ordinary8 are unchanged.

## Checked cached-admission metadata

Handshake replay and Worker polling write the server's decision timestamp as
UTC text with a `+00:00` suffix. The journal's shared UTC reader accepts stored
RFC3339 offsets and preserves nanosecond precision. For example,
`2026-11-05T17:26:09.191673-05:00` and `2026-11-05T22:26:09.191673+00:00`
describe the same decision instant. Retry observations retain the original
text, and the same delivery cursor still rejects a decision changed by one
nanosecond.

The journal's `cached_decision(command_id)` decodes the original durable
admission columns. Missing command/decision metadata yields `None`; it never
creates an implied allow. A malformed or unsupported RFC3339 timestamp returns
`JournalError::CorruptState` for `commands.decided_at`. A negative stored epoch
now returns the same typed error for `commands.revocation_epoch`, before Worker
creates an attempt, emits a refusal or contacts an adapter. It no longer wraps
into a large unsigned epoch and enters ordinary decision evaluation.

Valid nonnegative signed epochs preserve their exact value and the existing
core TTL/evaluation rules. A shared private reader can use a caller's SQLite
connection/transaction, avoiding reentry into the journal's one-connection pool
when future host admission composes a scope. This reader does not itself check
freshness, current tenant epoch, node schedulability, local budget or producer
identity; those remain the issuer's independent gates.

The Rust `CachedDecision::allow` constructor takes a `UtcTimestamp` and
returns `None` when the sixty-second expiry would fall outside the supported
UTC range. The reader reports an invalid decision timestamp under
`commands.decided_at`. A representable allow is fresh before its exact expiry
and stale at the expiry. Its JSON still carries `decided_at` and `expires_at`
as UTC strings.

A stale-decision refusal includes the decision, expiry and corrected server
times, the measured offset in milliseconds and both revocation epochs. The
Worker and clock-disagreement diagnostics display dates in the existing form,
such as `2026-12-04 22:20:30.123456789 UTC`. The journal and JSON keep their
respective timestamp formats.

The selected control verifies valid/missing rows, an extreme timestamp already
refused by the existing parser, and negative-epoch typed refusal through Worker
with no provider calls or attempt/event writes. The initial timestamp-overflow
hypothesis was not reproduced and no expiry-arithmetic repair is claimed.
See `docs/decisions/2026-10-26_checked-cached-admission-decoding.md`.

## Event identity and delivery context

Schema9 adds optional `outgoing_events.channel_version`. New generic emissions,
atomic terminal receipts and recovered failure receipts record this writer's
intended channel version with their original payload. Delivery confirmation
comes from the server acknowledgement. Current Rust writers record9 and
preserve the recorded version for replay. Older rows and older-writer INSERTs
without an explicit version retain their unknown state.

`record_outgoing_event` is idempotent for the same event id, operation and JSON
value. Replaying that value returns `already_known` without changing the first
time, original text, context or acknowledgement. Reusing the id with a different
operation or JSON value returns `JournalError::EventConflict`. R0790 fixes the
earlier silent acceptance of a changed emission; `Node::emit_event` propagates
this error before its send. Simultaneous conflicting writers serialize so only
one original emission succeeds.

Ordinary outbox emission and acknowledgement accept `UtcTimestamp`. They
keep the existing SQLite UTC spelling and record the first successful date
for each boundary. For example, an event emitted at
`2026-12-04T21:15:12.123456789Z` retains
`2026-12-04T21:15:12.123456789+00:00` after replay.

```rust
let now = reasonbraid_core::UtcTimestamp::now();
journal.record_outgoing_event(event_id, operation_id, &payload, now).await?;
let saved = journal.outgoing_event(event_id).await?;
assert_eq!(saved.channel_version, Some(9)); // current Rust writer
let later = reasonbraid_core::UtcTimestamp::now();
let replay = journal.record_outgoing_event(event_id, operation_id, &payload, later).await?;
assert!(replay.already_known);
assert_eq!(journal.outgoing_event(event_id).await?, saved);
```

`outgoing_event` reads the original record even after acknowledgement.
`pending_events` and `emitted_events` expose the same optional context. An exact
replay of an unversioned older record leaves that context unknown. The read
surface cannot mint missing provenance, alter accounting or grant delivery
authority. The CLI's serialized summary includes known context and omits an
unknown version.

R0791 now uses saved context for actual delivery. Before sending or deferring a
journaled event, the supplied operation and JSON value must match its saved
record; otherwise it returns `EventConflict` without sending. Supported delivery
uses the original payload/id/operation and saved version. Both the node's current/
previous window and the peer's latest advertised window must permit that version.
The peer window travels with its handshake lease in one snapshot. If an older
peer advertises no range, only the current version accepted by the handshake is
permitted. A receipt with a different version is an error, not an acknowledgement.

An unsupported version remains pending, without a permanent payload refusal or
local acknowledgement. An unversioned unsent event returns
`NodeError::UnversionedEvent`; reconciliation stays offline and schedules no new
work. No version is guessed, payload rewritten or accounting relabeled. A valid
matching event offered while already offline can still be deferred without a
send. If the server independently reports the original operation/event pair in
`known_events`, reconciliation acknowledges it before looking for delivery
context. This records the existing server receipt; it does not prove domain
acceptance or provider consumption, and missing context stays missing.

The focused SQLite control
covers conflict/replay, concurrent writers, generic/atomic completed/failed
context, older SQL defaults, acknowledgement and reopen. The recovered-failure
writer records context in source; its actual recovery path and old-binary/real-server HTTP
qualification remain in the later integration batch. The selected R0791 HTTP-
stub control checks actual saved-version transmission, mismatch rejection,
window/unknown refusals and the known-receipt bypass. It runs no real server
fold, authorization/PG or provider. See
`docs/decisions/2026-10-26_immutable-event-channel-context.md` and
`docs/decisions/2026-10-26_saved-context-event-delivery.md`.

### Upgrade with unversioned pending events

The context-aware component intentionally stops on an unsent receipt whose
original version was never recorded. Prepare the upgrade while its original
writer and peer still share a supported window:

1. Preserve the original qualified writer and a recoverable journal backup.
   Quiesce new work through the existing role drain control, and let the
   supported writer finish and deliver its already-started work.
2. Inspect that journal with the read-only CLI:

   ```bash
   rb-journal pending .project-data/node/journal.db --json
   ```

   Substitute the journal's actual repository-relative path. Pending event
   summaries omit `channel_version` when it is unknown. Resolve/deliver those
   receipts with the original compatible writer before upgrading; do not edit
   their stored payloads or metadata.
3. Stop the old writer, recheck the pending view so no late old write is missed,
   then start the upgraded component. Preserve the journal and original event ids.

If this prerequisite was missed, retain the journal for historical binding
reconciliation (`PEER-COLLAB.4.3.2.2.2.3.6.2.3.1.3`); that repair path remains
owned work, not an already-qualified migration tool. If the original compatible
writer cannot deliver the receipts, the upgrade stays blocked until a verified
reconciliation path exists. Do not delete the queue, invent a version or treat
the work as unused. Server-known receipts can
still be acknowledged by reconciliation as described above. Retired-version
receipts must drain before the server advances its compatibility window; a
newer server cannot be assumed to serve them. Actual old-binary/rollback
qualification remains required before live rollout. The current Rust node speaks9 and replays saved8 receipts unchanged. Pending7
receipts must drain with their original compatible writer during8/7 before the
server moves to9/8. Keep the saved delivery context intact.

### Upgrade the independent Python writer

The independent Python node uses its own `state.json` under `--state-dir`; it is
not a Rust SQLite journal and `rb-journal` does not inspect it. New8 report entries
save explicit delivery context. Older pending entries without that field stay
unknown; their body or the newly installed writer cannot identify their version.

Before advancing an8/7 server to9/8, quiesce new work and retain the original7
writer and a recoverable state-directory backup. Let that writer deliver its
already-started reports, stop it and inspect its actual state again. For example,
this read-only count prints no report bodies, certificate or key material:

```bash
python3 -B - .project-data/independent-node/state.json <<'PY'
import json
import sys
from pathlib import Path
state = json.loads(Path(sys.argv[1]).read_text())
pending = [entry for entry in state.get("operations", {}).values()
           if entry.get("state") == "pending"]
print("Pending operations:", len(pending))
print("Pending reports:", sum(bool(entry.get("payload")) for entry in pending))
PY
```

Use the actual repository-relative state path. Resolve pending original work
before replacing the writer or retiring7 at the server; a zero count is only a
local observation, not server consumption proof. Preserve operation/event ids
and payloads. Do not edit missing context into an old entry or run the older
writer against a state directory that has begun producing8 reports.

If an unversioned report remains after upgrade, the new writer refuses its send
and retains it. Only an actual server-known pair can acknowledge it without
resend. Restore the retained original compatible writer/state under the existing
supported window, or keep the upgrade blocked for verified reconciliation.
The focused [Python8 controls](node-channel.md#independent-python8-preparation)
use seeded historical state and an HTTP fixture; actual old-writer recovery and
rollback qualification remain in the post-feature batch.

## Terminal reports in one transaction

The ordinary Rust journal uses `UtcTimestamp` for attempt preparation, dispatch,
terminal transitions, proven outcomes, reconciliation and recovery. Each write
keeps the existing SQLite UTC text and subsecond precision. The Supervisor
records local time in the journal and uses the corrected server time to compare
the reservation window. It measures the remaining request deadline against the
local wall clock and waits using the runtime's monotonic clock.

The Worker adds the reservation's `wall_clock_seconds` to its local UTC sample
for the ordinary SDK request. A missing duration defaults to 60 seconds and a
duration above 3,600 seconds is capped at 3,600. Configured guest task and
system task routes use their configured lifetime. For example, a 250 ms
lifetime added to `2026-12-04T22:20:30.123456789Z` ends at
`2026-12-04T22:20:30.373456789Z`. Host admission still checks the original
parent window before the guest can start.

For example, after creating an operation, the SDK can prepare an attempt and
commit its dispatch record using the same sample. The dispatch record must be
durable before the adapter starts.

```rust,ignore
let at = reasonbraid_core::UtcTimestamp::now();
journal.prepare_attempt(&attempt_id, &operation_id, at).await?;
journal.record_dispatch(&attempt_id, None, at).await?;
```

If the process exits after that record and before it records a result,
`journal.recover(UtcTimestamp::now()).await?` records `outcome_unknown` with the
recovery observation time and retains the original dispatch history. A proven
result or an authorized adjudication can later resolve the attempt.

The journal can now commit a known failure and its outgoing receipt together,
using `record_failed_known_with_event`, just as completion already does. Both
`dispatched → failed_known` and a proven `outcome_unknown → failed_known` use
the same existing transition writer. The attempt's evidence, boundary history
and outgoing event share one SQLite transaction. If the event id collides, the
transition rolls back too; a failure is not left terminal without its receipt.

R0793 extracts that same guarded state/evidence/history/event write into a
private function which borrows the caller's SQLite transaction. Existing public
methods still begin and commit their own transaction at the same boundary.
Host finalization adds its accounting record in the same transaction, using
the canonical state machine and write predicates. The caller owns commit and
rollback. The shared UTC timestamp is written with the existing SQLite spelling
on the attempt, its history entry and the linked event. For example, a transition
at `2026-12-04T21:15:12.123456789Z` stores
`2026-12-04T21:15:12.123456789+00:00` in all three places. A focused SQLite
control verifies that these writes roll back together when a later caller write
hits a constraint.
See `docs/decisions/2026-10-26_shared-journal-transition-transaction.md`.

The supervisor's new `execute_attempt_reporting` takes `TerminalEventBuilders`
with separate optional callbacks for completion and known failure. The failure
callback receives the report and definitive reason; it does not infer token
counts from that reason. Elapsed time is measured before the atomic write, and
unknown metered usage retains its reserved charge.

| Caller choice | Terminal behavior |
| --- | --- |
| Completion callback supplied | A completion and its event commit together. |
| Failure callback supplied | A definitive runtime or proven-lookup failure and its event commit together. |
| Callback absent for a state | That state keeps its existing journal-only behavior. |
| Outcome remains unknown | No terminal report is invented, and no provider retry is authorized. |
| Refusal before dispatch | No known-failure receipt is invented for unused work. |

For example, a failed attempt `patt_A` and pending receipt `evt_A` become visible
in one commit. A restart can resend `evt_A`; it does not have to run the provider
again to reconstruct a receipt. The older `execute_attempt` and completion-only
`execute_attempt_emitting` APIs keep their previous behavior.

When a definitive failure supplies usage, the journal retains the normalized
receipt alongside its reason. Exact measured dimensions feed the terminal
callback and local settlement. For example, if the receipt proves 24 input
tokens and leaves output unknown, the ledger charges 24 input tokens and
the reserved output amount. An estimate can be inspected with the failure
evidence. The ledger charges the reserved token amount for an estimated count.

R0773 adds the journal/supervisor API; R0774 wires the Rust worker at channel7
with both terminal callbacks and the existing acknowledged delivery path.
R0795 advances the current Rust worker to8 with independent measured calls;
saved7 receipts retain their original body/context and old failure recovery
continues to omit every unmeasured dimension, including calls.
R0776 also recovers historical terminal failures that have no receipt. Before
retry/admission/dispatch decisions, the worker journals one `work_failed` event
for that durable attempt. The insert checks the terminal state and deduplicates
against all its failure events, including acknowledged or refused ones. It never
rewrites the attempt, evidence, timestamps or transition history.

For example, a three-day-old `patt_old` with a retained reason produces:

```json
{ "kind": "work_failed", "command_id": "work_old",
  "attempt_id": "patt_old", "reason": "old provider rejection" }
```

There is no `usage` field. Old timestamps are not elapsed measurements and a
reason is not a token receipt. If the explanation was not retained, the report
says that explicitly; malformed JSON evidence is a storage error. The ordinary
wire reason bound/NUL replacement still applies, with original evidence local.

A failed send leaves this event pending. After reopening the journal,
reconciliation sends its original id; re-processing after acknowledgement or
permanent refusal creates no second failure id and contacts no provider. A
permanent refusal retains the old dead-letter fallback. Upgrade the server first:
R0775 refuses fresh central settlement for unproved pre-upgrade bindings, keeping
those allowances conservative until independent historical reconciliation.
A durable local failure fact does not prove which overwritten central hold it
belonged to. See `docs/decisions/2026-10-26_historical-failure-receipt-recovery.md`.

The selected SQLite collision and direct/proven/legacy callback controls passed.
Source changed during their cold compilation, so this is bounded confirmation;
worker7 implementation uses the small syntax/format check, with final native
worker/server qualification in the later batch. The selected historical restart
control passes both retained/missing explanation cases, original-id replay,
unchanged attempt/history and zero provider calls. It uses a synthetic control
plane; central legacy binding/accounting and the real version window remain
for the later native batch.
See `docs/decisions/2026-10-26_atomic-known-failure-journal-and-reports.md`.

## Prepared node admission and local ownership

`Node::prepare_host_turn` now prepares one host scope against an existing
**prepared** physical attempt. The node must already be schedulable. While
holding that state read guard, an IMMEDIATE SQLite transaction reads the original
command and its own tenant's current epoch, checks the cached allow using the
checked server-clock estimate, and refuses stale or future-dated decisions.
The original parent must still be applicable and all four parent amounts and
local ceiling dimensions must be finite. The scope retains its existing six
finite caps and bounded deadline. The local ledger reserves the **original
parent**, even when the inner scope has smaller maxima.

For example, with an admitted prepared attempt whose original parent covers
these host limits:

```rust
let local = std::sync::Arc::new(LocalBudget::new(BudgetDimensions {
    calls: Some(6), input_tokens: Some(200), output_tokens: Some(200),
    wall_clock_seconds: Some(120),
}));
let limits = HostBudgetLimits::new(BudgetDimensions {
    calls: Some(2), input_tokens: Some(20), output_tokens: Some(20),
    wall_clock_seconds: Some(30),
}, 64, 64)?;
let deadline = reasonbraid_core::UtcTimestamp::now()
    .checked_add_millis(20_000)
    .expect("deadline within the supported UTC range");
let prepared = node.prepare_host_turn(attempt_id, limits, deadline, local.clone()).await?;
assert_eq!(prepared.node_id(), node.node_id());
let original_parent = prepared.parent();
let frozen_scope = prepared.scope();
```

There is no caller-selected command, reservation, usage, tenant or authorization
argument. The private-field `PreparedHostTurn` has no public constructor, Clone
or serialization. It retains its originating Node, original scope/parent and
exact local ledger. Its read-only snapshots can be copied as data; a modified
copy cannot create another owner.

A physical operation with an existing host scope or any non-prepared attempt
cannot obtain another prepared allowance. The ordinary SDK worker also defers
host-bound operations without an adapter invocation, new attempt or fallback
report. Its precheck is backed by the actual SDK paid boundary: one IMMEDIATE
transaction checks scope ownership, prepares the SDK attempt and commits its
Dispatch marker. Host preparation and SDK dispatch cannot both claim that
physical operation. If SDK dispatch wins first, later host preparation refuses;
if host preparation wins, the paid SDK gate returns
`SupervisorError::HostOwnedOperation` before inserting an SDK attempt and
releases only that invocation's known never-dispatched local reserve. The
original host hold/state/history remain. Generic low-level journal preparation/
`record_dispatch` data APIs keep their original behavior and grant no provider
permission. See `docs/decisions/2026-10-26_mixed-sdk-host-operation-ownership.md`.

 Concurrent exact preparations select
one first owner; the other refuses without a second debit. A low-level scope
created through `Journal::record_host_budget_scope` cannot be adopted as fresh
issuer proof: use the Node entrypoint directly for preparation. Refusals roll
back new scope insertion and create no attempt transition or outgoing event.
Dropping the owner or cancelling its future infers no unused work and gives no
automatic local refund. An explicit commit error on this no-dispatch path
releases that known never-dispatched local hold; commit-fault/cancellation
qualification remains in the later native batch.

**Preparation starts no producer, guest, adapter or dispatch boundary.** It is
an as-of admission/ownership step, not a permanent provider permit. Actual
per-call dispatch must recheck freshness/cancellation and bind the exact trusted
producer, request, lease and runtime. Startup/cleanup custody and terminal/local
settlement once remain separate work; the ordinary worker does not opt in.
The selected Node/SQLite/HTTP-stub control checks one original root hold,
concurrency/duplicate-operation refusal and fourteen invalid preparation cases
without partial scopes or attempt/event writes. It does not qualify real server
admission, producer provenance, PG, old binaries or live execution. See
`docs/decisions/2026-10-26_prepared-host-admission-ownership.md`.

### Starting the original bound host turn

`PreparedHostTurn::begin(self)` now consumes preparation and, on success,
returns a private, non-clone `ActiveHostTurn`. The originating node must still
be schedulable. An IMMEDIATE transaction re-reads the original frozen scope,
checks its unchanged snapshot, closure/deadline and prepared outer state, and
compares the current command's physical identity/parent/admission metadata to
the frozen binding. Fresh own-tenant cache/epoch/server-time checks run again;
a refreshed approval or replaced reservation cannot renew the old scope.
The parent must still be applicable. The canonical Dispatch marker then commits
without an outgoing event or another local debit.

```rust
match prepared.begin().await {
    Ok(active) => {
        let original_scope = active.scope();
        let original_parent = active.parent();
        let active_elapsed = active.elapsed(); // data, not settlement authority
        // Retain active custody for the later trusted producer and cleanup path.
    }
    Err(failure) => {
        let (cause, prepared_custody) = failure.into_parts();
        // Retain custody while resolving cause and the durable state.
        // No automatic refund, renewed scope or provider retry follows.
    }
}
```

The active owner retains the same Node, original scope/parent and exact local
ledger. Its monotonic start precedes the marker operation so later producer
startup/cleanup can be included in whole active-turn elapsed data. Starting
creates no inner call hold and starts **no runtime, guest, adapter or provider
request**. Fresh inner-call and exact producer/request/lease/runtime binding
remain separate gates. The ordinary worker does not opt into host execution.

A `HostTurnStartError` owns the original prepared custody and typed cause.
Known refusal changes no attempt/history/event and retains the full local root.
A commit error may leave the marker uncertain; returned custody is no retry
permit, and another begin always checks actual durable state. Dropping active
or error custody gives no automatic refund. A crash after the marker recovers
to `outcome_unknown`, preserving charges until independent proof or adjudication.

The selected Node/SQLite/HTTP-stub control verifies the committed original marker,
no second debit/event, retained refusal custody, stale corrected clock/own epoch,
changed decision/parent/snapshot, closure/state/readiness refusal and honest crash
recovery. Commit faults, exact expiry edges, actual producer/central/PG and
old-binary/live qualification remain in the later native batch. See
`docs/decisions/2026-10-26_bound-host-turn-start.md`.

### Fresh bound inner calls

`ActiveHostTurn::reserve_call(maximum)` now allocates one finite call hold under
that exact active turn. It checks Node readiness and, in one IMMEDIATE transaction,
the unchanged original scope/physical binding, current own-tenant admission,
closure/window and dispatched outer state. The canonical six-dimension allocator
requires exactly one call and enforces aggregate remaining room. The original
local parent stays held once; an inner allocation neither debits nor refunds it.

```rust
let maximum = HostBudgetLimits::new(BudgetDimensions {
    calls: Some(1), input_tokens: Some(10), output_tokens: Some(10),
    wall_clock_seconds: Some(10),
}, 32, 32)?;
let pending = active.reserve_call(maximum).await?;
match pending.record_dispatch().await {
    Ok(marked) => {
        let original_hold = marked.hold();
        let original_marker = marked.dispatch_fact();
        // Retain custody for exact trusted producer origin and cleanup.
    }
    Err(failure) => {
        let (cause, pending_custody) = failure.into_parts();
        // Retain custody; a commit error is no retry or unused-work proof.
    }
}
```

`PendingHostCall` borrows its exact active owner. Its consuming marker method
runs the fresh gate again, verifies the original hold's scope/maxima/tracked
state, and appends the canonical Dispatch fact. A copied/edited hold cannot
construct custody. `DispatchedHostCall` retains the original hold/fact and active
borrow; the typed error returns original pending custody. These types have no
public constructor, Clone or serialization. Repeated Dispatch is refused even
when low-level marker data already exists. Dropping any custody retains holds.

**The marker starts no producer and is no permanent provider permit.** The
actual producer must still bind/check its exact request, lease, runtime,
cancellation and current boundary conditions before I/O. Those steps remain
separate; the ordinary worker does not opt into host execution. No provider
receipt, transport completion or measured usage follows from a marker alone.

Freshness gates apply to new allocation/Dispatch, not late evidence. The original
public fact API can still record unknown then known proof after closure or
revocation, without silently settling the root. The selected control verifies
caps, bound markers, duplicate/changed/legacy/foreign-hold refusals, stale/epoch/
binding/closure/unknown-state refusal at both new-spend boundaries, retained
custody and late data proof. It runs isolated SQLite and a Node HTTP stub, no
producer/PG/VM. Commit faults, exact expiry, real origin and live integration
remain in the later native batch. See
`docs/decisions/2026-10-26_bound-host-call-ownership.md`.

## Finite host scopes and call holds

R0782 adds a storage foundation for a host that will later broker multiple
provider calls during an admitted agent turn. It uses this same journal and
its WAL/FULL durability, with additive local schema6; schema7 adds call facts. Existing journal records,
SDK1 and channel7 keep their contracts. No scope is inferred for old attempts.

`HostBudgetLimits::new` requires explicit finite calls, input tokens, output
tokens, active seconds, request bytes and response bytes. Missing metered
values refuse; they do not become zero or unlimited. Each value must fit the
exact nonnegative SQLite integer range, at most `i64::MAX`. A known zero limit
can disable spending in a dimension.

For example, a trusted host can describe the following envelope:

```rust
let limits = HostBudgetLimits::new(
    BudgetDimensions {
        calls: Some(2), input_tokens: Some(8_000),
        output_tokens: Some(2_000), wall_clock_seconds: Some(60),
    },
    64_000,   // aggregate request bytes
    128_000,  // aggregate response bytes
)?;
```

`record_host_budget_scope(attempt_id, limits, deadline, now)` derives the
operation, command, tenant, thread, authorization metadata and reservation from
that existing **prepared** attempt. The caller supplies no alternate command,
tenant or reservation selector. All four metered parent dimensions must cover
the envelope; a missing parent token dimension cannot authorize a finite child
token limit. Byte limits are additional host restrictions, not newly inferred
central permission.

The parent dispatch window is checked in server time through the stored clock
correction. The deadline is local, positive, within that window and no longer
than the envelope's active-seconds limit, including fractional seconds. A
one-second limit accepts an exactly one-second deadline and refuses one
nanosecond later. Only one scope can be recorded per physical attempt; another
registration cannot enlarge it, replace its binding or renew its deadline.
Later command authorization refresh leaves the original snapshot intact.

`record_host_budget_scope` takes `UtcTimestamp` for both the deadline and the
local observation time. `HostBudgetScope.deadline` exposes the recorded cutoff
in the same type. SQLite retains its UTC text with the original precision.
For example, `2026-12-04T23:04:30.123456789Z` is stored as
`2026-12-04T23:04:30.123456789+00:00`.

`reserve_host_call(scope_id, maximum, now)` holds exactly one call and all its
finite maxima, only while the outer attempt is `dispatched` and the frozen
deadline and parent window remain open. It obtains a SQLite `BEGIN IMMEDIATE`
transaction, sums existing holds, checks each dimension's remaining room and
commits the new hold before returning its generated call id. Concurrent journal
handles therefore cannot both consume the same last call or byte allowance.
A refusal inserts no partial debit.

`reserve_host_call` accepts a `UtcTimestamp` observation. The bound Node APIs
sample their local clock inside the write transaction, after waiting for the
lock. Original start and call checks compare that sample against the retained
local cutoff and use the measured correction for the server-issued parent
window.

For a two-call scope with 8,000 input tokens, a first 5,000-token hold leaves
3,000 tokens for the next hold even if there is still one call available.
A next 4,000-token maximum refuses. `host_budget_scope` reads the original
snapshot; `host_budget_held` reports held maxima, **not measured usage**.
Changing a returned snapshot does not change the stored envelope.

Every original hold remains after reopen, expiry, cancellation or missing
receipt. Recovery of a dispatched outer attempt to `outcome_unknown` closes
new holds while retaining the old maxima. No successful response, zero usage,
refund or retry permission is inferred. R0783 now adds separate lifecycle facts
and conservative effective charges, described below; original holds stay intact.

These are trusted-host storage APIs. They do not verify fresh caller admission
or acquire the local budget hold, expose a network route, launch a provider or
create a dispatch permit. The actual issuer must still complete those gates
and authenticate the exact producer. `budget_hint`, a Python credential lease,
a profile or a guest dictionary supplies none of that authority.

The focused control uses isolated SQLite, independent concurrent handles and
reopen/recovery; it launches no provider/channel/VM. Native CLI, migration
rollback and integrated host/central qualification remain in the later batch.
A source-derived integration requirement is also owned before the producer is
enabled: an ordinary SDK1 outer dispatch still counts one call and cannot stand
in for multiple inner model calls. Channel8 can carry measured host totals, but
aggregate call conservation and trusted issuer integration must be completed
before that path can run. Details and actual focused results:
`docs/decisions/2026-10-26_finite-host-scope-and-call-holds.md`.

## Host call facts and effective charges

R0783 adds `host_call_facts` in local schema7. These are trusted-host storage
facts; the exact producer and issuer are still separate integration work.
`HostCallUsage` contains independent optional input/output tokens, active
seconds, request bytes and response bytes. A missing measurement stays unknown.
A dictionary or this Rust data type does not authenticate a receipt.

The host must record `HostCallEvent::Dispatch` **before** starting the real
irreversible child boundary. The journal rechecks the outer attempt, original
parent window, deadline and effective scope charges at that point. Work already
held can therefore be stopped if another call has since reported an overrun.
A dispatch marker is not a permit and replaying it refuses: a lost return cannot
silently authorize a second producer start.

| Current fact | Allowed next fact | Accounting effect |
| --- | --- | --- |
| Hold only, tracking enabled | `Dispatch` | Retain all maxima; the boundary may now be crossed once. |
| Hold only, tracking enabled | `Unused` with a bounded reason | Compensate the unused maximum to zero; no dispatch marker may exist. |
| `Dispatch` | `OutcomeUnknown` | Retain all maxima, including the call. |
| `Dispatch` or `OutcomeUnknown` | `Completed` or `FailedKnown` with usage facts | Charge one call, actual known dimensions in full and original maxima for missing dimensions. |
| Terminal or unused | A different terminal claim | Refuse the conflict; preserve the original facts. |
| An identical saved receipt | Same receipt again | Return the original sequence and time; no second charge or rewritten history. |

For example, a call holds ten input and ten output tokens. A trusted completed
receipt measures two input tokens and leaves output unknown:

```rust
let event = HostCallEvent::Completed {
    usage: HostCallUsage {
        input_tokens: Some(2),
        ..HostCallUsage::default()
    },
};
journal.record_host_call_event(call_id, &event, now).await?;
```

Its effective token charge becomes two input and ten output tokens. Other
missing dimensions keep their maxima, and the call charge remains one. A
known failure with no usage retains the same conservative maximum; failure or
cancellation does not prove unused work. An unknown outcome can later receive
known completion/failure facts without erasing the earlier uncertainty.

`host_budget_charged(scope_id)` reports the current conservative charge used
for new reservations and dispatch checks. `host_budget_held(scope_id)` remains
an inspection of **all original maxima**, including compensated ones. Every
new fact appends a sequence; `host_call_facts(call_id)` returns that immutable
history. Exact stale receipt replay cannot change which fact is latest.

Measured overrun is never clamped. If the envelope allows 30 input tokens and
one call reports 40, all 40 remain charged and new work stops. A reported value
beyond the exact accounting range also remains intact in the saved usage fact;
charge inspection and new spending refuse rather than substitute a smaller
hold or zero. An aggregate that cannot be counted exactly likewise errors.
The original values remain available through fact history.

An older writer's holds have no per-call dispatch tracking. Migration7 defaults
the new marker to zero for existing/old-writer rows; only the current reserve
writer sets it to one. Such old holds refuse new dispatch and unused facts,
keeping their full maxima until independent reconciliation. Missing new-schema
history cannot prove a pre-upgrade child never started. Actual historical
reconciliation/rollback qualification remains in the later integration batch.

The focused SQLite controls cover concurrent receipt replay, unknown/partial
usage, unused release, forbidden retry/terminal changes, overrun and oversized
facts, deadline-at-dispatch, old-writer marker defaults and retained state after
reopen/recovery. They run no producer/channel/VM. Real receipt attribution,
fresh admission, both budget gates and aggregate local/central call conservation
remain prerequisites before live use. See
`docs/decisions/2026-10-26_host-call-facts-and-conservative-settlement.md`.

## Measured host usage

`host_budget_measured(scope_id)` reads the latest saved facts in one SQLite
snapshot. Its `HostMeasuredUsage` keeps each measured dimension independent:
calls, input tokens, output tokens, request bytes, response bytes and
`call_wall_clock_seconds`. It never fills a missing measurement with a held
maximum. Use `host_budget_charged` to inspect conservative accounting instead.

For example, one completed call measures two input tokens, leaves output
unknown and takes one second. Another known failed call measures five input
tokens, zero output tokens and two seconds. A third hold is proven unused.
The measured totals are:

```rust
let measured = journal.host_budget_measured(scope_id).await?;
assert_eq!(measured.calls, Some(2));
assert_eq!(measured.input_tokens, Some(7));
assert_eq!(measured.output_tokens, None);
assert_eq!(measured.call_wall_clock_seconds, Some(3));
```

The first call's unknown output keeps the aggregate output unknown even though
the second measured zero. Proven-unused holds contribute zero to every
dimension. A hold without a terminal fact, a dispatched/unknown call or an
older untracked hold keeps every aggregate dimension unknown. No recorded
holds total zero **as of that read**; this does not prove an active producer
cannot register more work. This getter does not close a scope or authorize a
terminal report, dispatch or provider receipt.

Call-wall time sums measured inner call durations. Whole-turn elapsed time
also includes startup, execution and cleanup and is measured separately by
the supervisor; overlapping calls also make these totals different. Do not
substitute the call-wall sum for whole-turn elapsed time.

`measured.turn_dimensions(whole_turn_seconds)` converts calls and token
measurements to the four accounting dimensions, using the separately measured
whole-turn duration. It preserves unknown calls/tokens and full-range counts;
it does not authenticate a receipt or establish closure/producer cleanup. For
example, three overlapping calls can sum to six measured call seconds while
their whole turn measures two seconds; the parent's clock uses the latter.
The caller must supply an honest whole-turn observation, including its overhead;
this pure conversion is no permission to run those calls or issue a report.

Measurements retain full `u64` values and overruns. A known subtotal exceeding
`u64::MAX` returns an error even when another call is unknown; it cannot wrap,
clamp or masquerade as an ordinary missing measurement. Original holds and
fact history remain unchanged. Conservative charges have their own exact
SQLite accounting range and can refuse a measurement this inspection can
represent. The focused SQLite control exercises partial/unknown/unused data,
old-writer defaults, full-range values, overflow and reopen. Scope closure,
counted node reports and actual issuer/producer integration remain separate
work. See `docs/decisions/2026-10-26_measured-host-usage-snapshots.md`.

## Accounting against the original parent

`host_turn_accounting(scope_id, whole_turn_seconds)` requires a saved closure
and reads the original scope/physical command/attempt/parent reservation and
latest measurements in one SQLite snapshot. `HostTurnAccounting` exposes that
binding, the measured four dimensions, a separate candidate parent charge and
typed `WorkUsageV8` data. The whole-turn duration comes from the caller's own
supervisor observation, including startup/cleanup; it is never replaced by the
sum of inner call durations. Read-only accounting remains possible after expiry.

Suppose the parent holds 100 output tokens. Two terminal calls measure seven
input tokens in total, but one leaves output unknown. Their inner conservative
output charge is ten tokens and their durations sum to three seconds. A
five-second whole-turn observation produces:

```rust
let view = journal.host_turn_accounting(scope_id, 5).await?;
assert_eq!(view.measured().calls, Some(2));
assert_eq!(view.measured().input_tokens, Some(7));
assert_eq!(view.measured().output_tokens, None);
assert_eq!(view.measured().wall_clock_seconds, Some(5));
assert_eq!(view.charge().output_tokens, Some(100));
let usage = view.report_usage(); // counted contract data; no publication
assert_eq!(usage.output_tokens, None);
```

Publishing the inner ten-token maximum as an observation would invent a
measurement and understate the parent's conservative charge. This view uses
the immutable original parent, not caller-supplied reservation selectors or a
modified copy of a scope. Known overruns remain full; missing calls/tokens stay
unknown in report data and retain the parent's own hold in the candidate charge.
An aggregate beyond `u64` errors rather than wrapping or substituting a maximum.

This API **does not settle a ledger, freeze a final report or publish an event**.
Its private fields protect a consistent returned view, not issuer authority.
Late facts can refine a subsequent read; the earlier view remains unchanged and
no refund occurs automatically. Actual terminal integration must establish
producer cleanup, record its final event once and handle late proof through the
owned outcome/reconciliation path. The current Rust publisher supports8, but
this data conversion does not create a final receipt or a new host dispatch
permit. The real trusted issuer and conservation remain gated separately.

The selected SQLite control checks parent-versus-inner accounting, independent
unknowns, contract8 serialization, real `LocalBudget` charges/overrun refusal,
late views without implicit refunds, overflow and reopen. It does not exercise
the real server or enable a provider route. See
`docs/decisions/2026-10-26_bound-host-turn-accounting.md`.

## Closing host admission

Local schema8 adds `close_host_budget_scope(scope_id, now)`. It saves a durable
closure serialized against hold reservation and dispatch marking. Further
`reserve_host_call` and new `Dispatch` facts refuse. Closing again returns the
original `HostBudgetClosure`, including its first timestamp; no reopen API is
provided. `host_budget_closure` inspects that record. Its absence means no
explicit closure was saved; deadline, parent window and other gates still apply.

The closure writer takes a `UtcTimestamp` and reads the first value through
`HostBudgetClosure.closed_at`. A closure sampled at
`2026-12-04T23:21:30.123456789Z` keeps the SQLite text
`2026-12-04T23:21:30.123456789+00:00` on later reads and exact replay.

```rust
let now = reasonbraid_core::UtcTimestamp::now();
let closed = journal.close_host_budget_scope(scope_id, now).await?;
assert_eq!(closed.scope_id, scope_id);
let measured = journal.host_budget_measured(scope_id).await?;
```

Closure does not infer unused work or release an outstanding maximum. A hold
which won a reservation race before closure remains charged, and its later
dispatch marker refuses. A dispatch marker which committed before closure may
already have admitted an irreversible boundary. **The caller must separately
stop and collect actual producers before reporting.** This record is no proof
of process cleanup, receipt origin or fresh issuer authority.

Late unknown, completed, known-failed and proven-unused facts remain appendable
under their existing lifecycle rules. They can refine measured usage and charges
after closure without deleting history or opening new spending. Rust exposes
the first date of each retained fact as `HostCallFact.recorded_at`, a
`UtcTimestamp`. The measured getter reflects the facts available when read.
The original finisher freezes the report once when the call lifecycles permit
it. See [Prepared counted terminal receipts](#prepared-counted-terminal-receipts).
An untracked old hold still cannot gain an inferred unused fact.

Closure does not inspect charges, measured totals or the admission deadline.
Even expired scopes and unrepresentable usage can be closed. Later accounting
inspection still returns its error, with the closure and raw facts retained
after restart. An accounting error cannot roll back a previously saved closure.

SQLite INSERT triggers also reject holds and dispatch facts for closed scopes
when a writer lacks the new Rust checks. This matters because the existing
rollback window tolerates additive newer journals. The selected SQLite control
checks those older SQL shapes on expanded schema, concurrent reserve/close
ordering, late evidence, idempotence, errors and reopen. Actual old-binary
rollback, real producer custody and native channel integration remain in the
later verification batch. See
`docs/decisions/2026-10-26_durable-host-scope-closure.md`.

## Prepared counted terminal receipts

Schema10 adds `record_host_terminal_v8` and `host_turn_finalization`. This explicit
storage API binds a counted8 success or known-failure receipt to the original
physical scope/command/attempt. In one write transaction it reads the accounting,
checks the call lifecycles, writes terminal state/history and the version8 event,
then links the first receipt to that closed scope. A collision or later failure
rolls the whole transaction back.

The terminal API takes a `UtcTimestamp`. The terminal receipt, its attempt
history entry and its outgoing event use the same local sample and precision.
`HostTurnFinalization::recorded_at()` returns the original sample on replay.

```rust
let now = reasonbraid_core::UtcTimestamp::now();
let first = journal.record_host_terminal_v8(
    scope_id, event_id, 5,
    &HostTurnOutcome::Completed { content: "answer".into() }, now,
).await?;
let recovered = journal.host_turn_finalization(scope_id).await?.unwrap();
assert_eq!(first.event(), recovered.event());
assert_eq!(first.recorded_at(), recovered.recorded_at());
```

Admission must already be closed. Every tracked call must be completed,
known-failed or proven unused; a pending, dispatched, unknown or untracked hold
refuses finalization. No terminal event or released hold is invented. The caller
must keep the outer uncertainty visible, or let the existing crash recovery
classify the still-dispatched attempt. Later call proof can make the same scope
eligible without another provider dispatch. Missing **token measurements** in a
known terminal call are different: they stay absent from report usage and charge
the original parent's hold. No reason text implies zero consumption.

The caller supplies an honest, rounded-up whole-turn duration including cleanup;
zero or a value outside the signed exact range refuses. Original parent charges
and the inner ledger must also be representable. Known overruns within that
range remain full. Uncountable observations stay in raw facts and cannot be
replaced with a smaller hold or zero to finalize.

`HostTurnOutcome::FailedKnown { reason }` uses the same bounded, UTF-8-safe wire
reason projection as the ordinary worker. The full reason stays in the local
outcome/evidence. Completed content uses the existing lossless NUL replacement
and scalar-position runs; content beyond the existing output byte bound refuses.
Text is still untrusted and receives the server's normal domain validation.
Physical ids and measured usage come from the journal, not caller selectors.

Exact replay requires the original event id, outcome and duration and returns
the first payload/time. A different id, outcome or duration refuses. Concurrent
identical finalizers select one first write. Recovery reads the saved report,
not later facts or a newly normalized version of its text. `already_known()`
describes that deduplication; it is no local-settlement permit. The runtime must
settle a legitimately held local allowance once **after** the durable commit.
No ledger mutation or network send happens in this storage method.

**A compatible counted8 publisher is required.** The current Rust publisher
speaks9 and can deliver an explicit8 pending receipt unchanged. The ordinary worker does
not call this prepared API or activate host execution. Actual issuer admission,
aggregate conservation and real producer cleanup remain separate gates. Neither scope data nor a finalization
record authenticates a provider receipt or grants a fresh dispatch.

The selected SQLite control exercises success/failure, concurrent exact replay,
conflicts, collision rollback, unknown then late proof, missing measurements,
text/range refusals and reopen. It runs no real server/HTTP/PG/provider. Actual
9/8 rollout, old-binary/rollback and issuer/custody qualification remain in
the later integration batch. See
`docs/decisions/2026-10-26_counted-host-terminal-receipts.md`.

## Honest crash recovery

The rule is **boundary-before-boundary**: a fact is persisted before the
corresponding boundary is crossed. The critical boundary is the provider
dispatch — `record_dispatch` commits `prepared → dispatched` *before* the
adapter is invoked.

After a crash, recovery has exactly two honest answers:

- `prepared` — the dispatch boundary was **never crossed**: the attempt is
  reported `safe_to_redeliver`.
- `dispatched` with no recorded result — the provider **may** have been
  contacted: the attempt becomes `outcome_unknown`. The node does not guess and
  does not retry silently.

The only ways out of `outcome_unknown` are:

- **Proof** — the adapter proves the result (e.g. a provider status lookup),
  landing the attempt on `completed` or `failed_known` with the evidence attached
  (`ROADMAP.md` §11.3 provider-lookup recovery).
- **Adjudication** — an authorized reconciliation records `reconciled`.

## Inspecting the journal

Schema 16 introduced retry admission observations and pre-dispatch refusal
retirements. Command receipt, cached authorization refresh, observation and any
retirement commit together in an IMMEDIATE transaction. Original attempt rows,
transition histories and dates stay intact. A newer ordered admission cursor
can retire only already-completed `failed_before_dispatch` attempts; prepared,
dispatched, unknown and known terminal attempts continue to count. Same-cursor
retransmission grants no additional credit, stale cursors cannot roll back the
cache, and conflicting facts at one actual cursor refuse atomically.

The receipt, retry observations and refusal retirements use local shared UTC.
For example, an initial receipt at `2026-12-04T21:15:12.123456789Z` stores
`2026-12-04T21:15:12.123456789+00:00` on both the command and its first
observation. A replay keeps those first values. The recorded server
authorization date keeps its original spelling, and retry attribution uses
the delivery and floor cursors.

The command receipt, legacy high-water observation and ordinary operation
creation APIs accept `UtcTimestamp`. An operation keeps its first creation
date when the same command is delivered again.

```rust
let observed_at = reasonbraid_core::UtcTimestamp::now();
journal.record_command(&input, observed_at).await?;
let operation = journal.ensure_operation(input.command_id, observed_at).await?;
```

For example, after three refused attempts under cursor7, replay at cursor9 can
retire those three refusal facts. A fourth refusal then counts as one in the
new window. Receiving cursor9 again leaves that count at one. An offset update
does not alter the observations or count. This is retry accounting; TTL/epoch,
reservation and unknown-outcome dispatch gates remain separate.

`Journal::retry_context(command, operation)` returns the cached decision and
remaining count from one read snapshot. `establish_legacy_retry_floor` records
an authenticated channel high-water observation before replaying old journals;
it grants no initial retry credit. A later admission must cross the conservative
floor (including durable ACK/known cursors). Older binaries' cache writes,
including equal-value updates, create a new unobserved generation that needs
its own floor. Until attribution is coherent, counting is conservative.

The storage API has seven focused journal controls. Worker consumes the
coherent retry context; handshake and poll establish legacy floors before
journaling their batches. Six focused Worker controls pass, including both
independent clock-estimation regressions and both legacy ingress paths.
Complete verification follows in3.6. The full
contract is in `docs/decisions/2026-11-06_retry-window-uses-admission-receipts.md`.
Schema expansion preserves earlier readers' storage compatibility, not repaired
counting behavior in earlier binaries.

The original independent clock-estimation regressions have a source recipe:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/retry_clock_regression_recipe.py target/FRESH-retry-clock/regression.patch
```

It selects only the original helper/two controls from authored R1240, restores
reviewed layout and inserts the exact 146-line program into the restored R1238
source. All 7,136 historical diff bytes reproduce without reading the old patch.
Two actual Rust formatting commands accept both forms and produce identical
program text; six complete public Git states check bytes and extent. Six
unchanged current producer fingerprints, including loaded source-review helpers,
gate a fresh ignored target receipt and matching JSON stdout. Existing outputs
refuse overwrite and failures stay unqualified. The old generated archive is
removed and ignored, and exact regeneration passes with permanent absence.

This is source/format/archive verification only. It compiles or runs no Rust
test, changes no current Worker source and preserves every original assertion
and independent date. The controls are already integrated into the later Worker;
this historical diff is not applied over that implementation. Original failing
counterexamples, focused repair successes and deferred complete qualification
remain distinct. Current method and limits:
`docs/tasks/artifacts/peer-collab/checkpoint_2026_11_05/README.md`.

Schema 17 introduced mailbox-only per-call hold and
possible-dispatch DATA. Each call is bound to an existing mailbox command,
attempt and full local hold. Its calls, input/output tokens, wall time and
request/response bytes use exact finite SQLite integers; one hold covers exactly
one call. Input/output token and byte zeroes remain hard ceilings. Hold rows and
dispatch intent rows cannot be updated, deleted or replaced, and dispatch intent
is recorded at most once for a held call. Neither row proves provider execution,
joined cleanup, measured usage or current permission. The mailbox root remains
the existing reservation.

Focused SQLite controls check fresh and upgrade storage, original-pair
foreign keys, exact maxima, immutable rows and transactional rollback.
The historical schema 17 run at `6bde89fd` checked concurrent exhaustion,
policy and original-hold refusals, one possible-dispatch intent and unchanged
root accounting. The follow-up at `f76ca903` passed the Core identifier,
journal CLI, older-writer and retained older-binary journal-open checks.
The older process opened the migrated journal and reached its handshake.
The task record `PEER-COLLAB.4.4.6.3.2.2.3.2.2` keeps the scope of
that run. The current writer and CLI example below use
schema 20.

For a controlled ledger exercise, `reserve_mailbox_host_call` takes the exact
original full hold, a prechosen `reasonbraid_core::MailboxCallId` (`mcl_…`), the protected policy
path and a finite `HostBudgetLimits` value. The separate original lifecycle must
already have recorded its outer possible-dispatch intent. A call maximum covers
exactly one call and positive wall time. Its token/time maxima must fit the
original allowance; request and response bytes each have the dedicated2MiB
ceiling. Aggregate byte ceilings derive with checked multiplication from the
original call count. Zero token/byte amounts remain hard ceilings.

```rust
let call_key = reasonbraid_core::MailboxCallId::new();
let call_data = journal
    .reserve_mailbox_host_call(&original_hold, call_key, policy_file, maximum)
    .await?;
let intent_time: reasonbraid_core::UtcTimestamp = journal
    .record_mailbox_host_call_dispatch(&original_hold, policy_file, &call_data)
    .await?;
```

Both DATA operations use an immediate transaction and repeat the original
hold, policy and time checks after the bounded history reads. The call
hold and first intent use shared UTC while preserving the original SQLite
spelling, for example `2026-12-04T18:35:12.123456789+00:00`.
Every unresolved call keeps its full maximum. A repeat or foreign intent
refuses. Cancellation or an uncertain commit retains the original accounting.

The retained host's `record_local_intent` consumes the actual pending call
and binds the same journal timestamp to the first intent. A snapshot or
timestamp carries information about the record. Actual host and source
operations require their retained handles and current checks. The focused
call-ledger and retained-host checks exercise these paths.

The read-only `rb-journal` CLI inspects a journal without opening SQLite by
hand (it opens the file with SQLite's read-only flag, so inspection can never
mutate the journal, and WAL mode lets it run beside a live node):

```text
$ rb-journal inspect node.db
journal: node.db
journal_mode: wal (recorded profile)
synchronous: FULL (recorded profile)
foreign_keys: 1
busy_timeout_ms: 5000
schema user_version: 20
quick_check: ok
commands: 3 · operations: 3
attempts: prepared=1 dispatched=0 completed=1 failed_before_dispatch=0 failed_known=0 outcome_unknown=1 reconciled=0
outgoing events: emitted=2 acked=1
```

Use `rb-journal inspect node.db --json` in scripts. The report contains the
displayed `journal` path, a `health` object with the durability profile,
reader connection settings, schema version and integrity result, and a
`counts` object for commands, operations, attempt states and outgoing events.
For example, to extract the fields most useful before reconciliation, run:

```bash
rb-journal inspect node.db --json |
  jq '{schema: .health.user_version, integrity: .health.quick_check, ambiguous: .counts.attempts_outcome_unknown}'
```

New journals report schema version 20. This migration adds durable mailbox
controller retirement records tied to accepted original reports. Inspecting an
existing journal displays its stored version without running migrations.

Pending work and ambiguous attempts have their own views:

```text
$ rb-journal pending node.db
pending attempts: 2
  patt_...  prepared  op ...
  patt_...  dispatched  op ...  provider_request_id=prv_...

$ rb-journal ambiguous node.db
ambiguous attempts: 1
  patt_...  outcome_unknown  op ...
    provider_request_id=prv_...
    evidence={"reason":"crash recovery: dispatched with no recorded result"}
    prepared -> dispatched
    dispatched -> outcome_unknown
```

The boundary history is the evidence an operator needs to decide between a
status lookup (proof) and adjudication. Both list views also support `--json`
for scripting.

Use the attempt ID to inspect a recorded verdict after the attempt leaves the
ambiguous list. `rb-journal attempt` reads the provider handle, current state,
stored evidence and ordered transitions for that attempt.

```bash
rb-journal attempt node.db --attempt-id patt_... --json
```

The JSON response contains `attempt` and `transitions`. The `attempt` and
`ambiguous` views read their states and histories from a single SQLite
snapshot, including when a node is writing to the journal. An unknown attempt
ID exits with an error.

Use the command ID from `rb node inbox` to inspect the node's original receipt
and find the local operation.

```bash
rb-journal command node.db --command-id work_evt_... --json
```

The report includes the tenant, thread, first receipt time and original server
cursor. `operation_id` is `null` until the node creates a local operation for
the command. A missing command exits with an error.

Use the returned local operation ID to list its recorded provider attempts.

```bash
rb-journal operation node.db --operation-id op_... --json
```

The operation and its `attempts` array come from the same SQLite snapshot.
The array is empty until an attempt is recorded. An unknown operation exits
with an error. Pass an ID from the array to `rb-journal attempt` to read that
attempt's recorded transitions.

Use `rb-journal events` to inspect outgoing events, including acknowledged
events. When a delivery or reconciliation record names an original event,
look up that event directly by ID.

```bash
rb-journal events node.db --event-id evt_... --json
```

The JSON `events` array contains the selected event with its original
payload and emission metadata. A missing ID exits with an error. Omit
`--event-id` to list all emitted events.

## Honest limits (Phase 0)

- This is a development profile: disk-full behaviour, checkpoint policy,
  encryption and retention have no production policy, and no default is written
  down for them either. *Corrected 2026-09-30 (`SIGNOFF-REPAIR.11.74.4`): this said
  they were documented defaults owned by Phase 2's retry policy and the WP8
  decision set; both closed without them.* They are among the roadmap's unbuilt
  promises (`docs/decisions/2026-09-30_the-roadmap-promise-census.md`), owned by
  `SIGNOFF-REPAIR.11.72.4` until a profile needs them.
- The outbound channel, cursor resume, and the reconciliation handshake build
  on this journal (`PHASE-0.3.2`); the journal itself stores the ack cursor as
  reconnect evidence.
