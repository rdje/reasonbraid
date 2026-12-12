# Budgets

## In short

ReasonBraid enforces budgets in several dimensions: calls, tokens in and out,
and wall-clock time. A dimension that is not metered is refused when requested,
never silently allowed. The central rule is that no work is dispatched to a
provider without a reservation. When it creates a reservation, the server checks
the budget's ceiling against everything currently held. Afterwards, settlement
records actual usage: using less frees the difference, and using more is an
overrun reported in full. A token count nobody measured is charged at the
reserved amount.

Central accounting protects offered work against expiry,
described [below](#offered-work-retains-its-central-allowance).

## The budget dimensions

The control plane enforces multi-dimensional budgets (`ROADMAP.md` §14):
calls, tokens in/out, and wall-clock — and a dimension that is not metered is
refused when requested, never silently allowed (fail closed, §14.6).

## Reserve before dispatch

The invariant is one sentence: **no provider dispatch begins without an
applicable reservation** — enforced at BOTH boundaries:

- **Server**: `create_reservation` checks the ceiling against everything
  currently held (active reservations + settled usage) in one transaction. A
  refusal is itself a recorded row.
- **Node**: the supervisor refuses to dispatch without a server-issued
  `ReservationReference`, and against its own `LocalBudget` headroom. A
  refusal is journaled `failed_before_dispatch` and the adapter is never
  invoked. The `LocalBudget` lives in the node process: a restarted node starts
  it empty, so the server's ceiling, which is durable, is the bound that
  survives a restart (`SIGNOFF-REPAIR.11.62`).

## Wall-clock time is spent, like tokens

The supervisor's `ExecutionReport.measured_usage` now carries independent
calls, input/output tokens and whole-turn elapsed seconds before conservative
charging. Ordinary adapter invocations count one dispatch as one call.
Missing or negative normalized token counts remain unknown, and a measured zero
stays zero. The original adapter `usage` is also retained. Before dispatch all
measured fields remain absent. Local settlement fills each unknown dimension
from that attempt's own hold, using these same report dimensions.

Local settlement happens **after the terminal journal write commits**. If a
completion event collides with an existing event id, the terminal transaction
fails and the full local hold remains charged. R0789 reproduces and fixes the
earlier direct-completion order, which reduced local usage before a failed
write. The selected SQLite/fake-adapter control also checks direct and proven
success/failure. This does not qualify a real provider or the central fold.

The current Rust worker emits measured channel9 usage with the counted8 payload,
including one call for each ordinary adapter dispatch. Aggregate host
conservation and the real trusted issuer remain separate work. See
`docs/decisions/2026-10-26_metered-terminal-reports-and-durable-settlement.md`.

Every dimension of a ceiling is cumulative: the server holds it against active
reservations **plus settled usage**. Wall-clock time is charged the same way
(`SIGNOFF-REPAIR.4.4.6.1`). The node's supervisor times each attempt from its
dispatch record to its end, rounds **up** to whole seconds (at least one, so an
attempt never costs less than it took), and charges its local ledger. It
reports the seconds to the control plane beside the tokens:

```json
"usage": { "input_tokens": 41, "output_tokens": 17, "wall_clock_seconds": 2 }
```

The settlement records them on the reservation, and later reservations meet
them against the ceiling's clock.

Before this repair every settlement recorded `wall_clock_seconds: null`. Each
attempt handed its reserved time back when it settled, so a ceiling's clock
limited only the attempts running *at the same moment*. However long the
thread's attempts took in total, its clock never ran out. The per-attempt
limit is a separate matter: that is the request's deadline, enforced since
`SIGNOFF-REPAIR.4.4.6` (the adapter chapter).

## The hold has a window, and the node reads it

A never-offered reservation without an unknown-outcome stamp holds its
dimensions until `expires_at`. Once that passes, its allowance returns to the
ceiling for other work. Offered work and unknown outcomes retain their holds
beyond that window, as the next two sections explain. A work item's reservation
is created with a ten-minute dispatch window.

Delivery is not instant. A node that is offline, slow to poll, or replaying a
backlog can receive a work item after its dispatch window has closed. Until
`SIGNOFF-REPAIR.11.24.1.1.2.2` the reference carried only `issued_at`, so the
node could not date that boundary. Whether the issuing ledger can release the
hold depends on its offered/unknown state; a late delivery grants no permission
to dispatch in either case.

The reference now carries **`expires_at`, the ledger's own instant** — read
back out of the row with `RETURNING`, not computed a second time in the server,
so the proof names the stored dispatch boundary. A node handed a work item
whose dispatch window has lapsed refuses it before the adapter is contacted and journals `failed_before_dispatch` with the reason — the
same shape a budget denial at dispatch already takes. That is §14.4's rule:
*surface partial result and missing work instead of consuming an unauthorized
overrun.*

Both `issued_at` and `expires_at` use the shared UTC representation and appear
as `date-time` strings in the work payload. The Rust reservation and its
reference carry the same stored UTC expiry. For example, a ten-minute hold
issued from `2026-09-20T08:55:40.449715310Z` stores its creation time as
`2026-09-20T08:55:40.449715Z` and its expiry as `2026-09-20T09:05:40.449715Z`.
The reference carries those exact stored values.
Issuance uses the caller's UTC observation and the signed reservation duration
to compute expiry. An expiry outside the supported UTC range is refused.
The server records when the ledger created the hold and
returns the dates PostgreSQL stored. A new dispatch needs a
reservation ID, a covered call and a corrected server instant strictly
earlier than expiry.

The supervisor now evaluates that server-clock expiry through the node's stored
server-time correction, just as the worker evaluates cached admission freshness.
Both use the same checked `Journal::clock_correction()` snapshot (R0781).
A missing offset keeps the existing zero-offset behavior. The correction changes
the applicability comparison only: attempt/history timestamps stay local and
elapsed provider time stays monotonic. An unrepresentable stored correction is
a journal corruption error before budget reservation or adapter contact. The
worker also checks the reverse conversion used to compare a server decision
with locally recorded retries. For example, an extreme stored integer or a
conversion past the supported date range returns `JournalError::CorruptState`
for `clock_offset_ms`; it does not unwind the worker or become a zero offset.

For example, with server time two minutes ahead, a window closing one minute
ahead of local time has already closed at the issuer. The node refuses it.
With the server two minutes behind, a window one minute behind local time is
still open at the issuer and can dispatch if the other gates allow it. The
expiry diagnostic says the **dispatch window lapsed**; it does not claim that
a potentially consumed hold was released or re-lent.

A host scope uses that same reservation. It converts the original server
expiry back into local time and requires its frozen deadline to fit both the
converted cutoff and the scope's wall-clock allowance.

This uses the same measured offset estimate as the channel, not a secure time
source. The focused fake-adapter/SQLite control drives both skew directions;
current native result and limits are recorded in
`docs/decisions/2026-10-26_reservation-window-uses-server-clock.md`.

The refusal is deliberately **not** a re-reservation at delivery. Minting a
fresh hold on a poll would make the delivery path a budget authority, creating
an allowance outside the transaction that admitted the dispatch and evaluated
the caller's grant.

> **Compatibility.** `reservation.expires_at` became required when
> `SIGNOFF-REPAIR.11.24.1.1.2.2` first added the field. The reservation object
> has a closed schema. Current stored and transmitted references keep the
> existing fields and their timestamp format.

> **Why `RETURNING` and not arithmetic** (`SIGNOFF-REPAIR.11.30`). The first
> version of this computed `at + held_for` in the server and put that value in
> both the insert and the reference. PostgreSQL `TIMESTAMPTZ` is
> **microsecond**-precision, so the row truncated it while the reference kept
> the nanosecond original — and the held-amount query stops counting an active
> reservation at `expires_at > $2`, reading the **stored** column. The ceiling
> therefore re-lent the capacity up to 999 ns before the node stopped honouring
> the proof: the same *two halves of one rule read different clocks* failure
> this section exists to describe, one precision further down. `issued_at` is
> read back for the same reason. The rule is general: **a value a node will
> verify against the ledger is read out of the store, never recomputed beside
> it.** The authority path reached the same conclusion independently — see
> *Expiry, suspension and revocation*, where windows are normalized to
> PostgreSQL microseconds before comparison.

## A hold whose outcome is unknown outlives its window

When a provider response is lost, the node records the attempt as
`outcome_unknown` and refuses to retry it without authorization. No result will
ever settle its reservation. The call may still have been charged, and §14.6
releases *only amounts not potentially consumed*.

Until `SIGNOFF-REPAIR.4.5.1` the window alone decided. Ten minutes after
dispatch the lost call's allowance went back to the ceiling and was lent again,
so a possible-duplicate re-run could fit under a ceiling that had room for one
call only.

Now the node's `retry_requires_authorization` dead letter is the server's cue.
In the same guarded transaction that quarantines the inbox row, the server
stamps that row's reservation with `outcome_unknown_at`. It uses the
reservation the server stored on the row, never one the node names. The rule
for "still held" lives in one place (`budget::holding!`), and admission, the
spend breaker and `GET /v1/admin/usage` all use it:

```sql
r.status = 'active' AND (r.expires_at > $2
    OR r.outcome_unknown_at IS NOT NULL OR r.potentially_consumed_at IS NOT NULL)
```

For `GET /v1/admin/usage`, `$2` is the server process's UTC clock sample
bound to the ledger query. The same cutoff applies to all thread holds in
that result.

`GET /v1/threads/{thread_id}/budget` shows the stored UTC stamp at microsecond
precision. When an authorized replay recovers a lost node, it uses the
replay transaction's database time to stamp the original hold. A hold whose
window had already closed when the report arrived is stamped anyway,
which can take the ledger over its ceiling. That errs toward counting a
possible charge, never toward lending it twice.

An operator's verdict settles a stamped hold (`SIGNOFF-REPAIR.4.5.1.1`). The
node's dead letter names the attempt it refuses, and the stamp records that
`(node, attempt)` in `outcome_unknown_node_id` / `outcome_unknown_attempt_id`.
The attempt is the key, not the operation: a node keeps one operation per
command, so after a possible-duplicate re-run two attempts share an operation,
each with its own hold. When the server prepares the handshake response that
carries the verdict, it closes the ambiguous-attempt row and settles exactly
that hold in the same transaction. The server records its settlement
observation as UTC at PostgreSQL's microsecond precision:

| Verdict | The hold |
| --- | --- |
| `failed_known`: the call provably did not charge | `released`, nothing spent |
| `completed`: it did, by an amount nobody measured | `settled` at its full held dimensions, the most it was allowed to cost |

This table describes an **authorized operator's explicit adjudication** of
whether anything was charged. An adapter's `FailedKnown` event supplies only a
failure reason; it does not supply that operator decision or a zero-usage receipt.

A recorded verdict awaits a handshake reporting the attempt. The node applies
the directive to its own journal after receiving the response. An already-stamped
active hold remains counted even if the node never reports again; its window
does not release it. An attempt for which no qualifying report reached the
server could previously have an unstamped hold that lapsed. The ordinary-failure
control in the next section qualified that gap before durable offer protection.

## Offered work retains its central allowance

Before REPAIR-0720, an ordinary failed attempt could outlive central accounting.
An actual worker/server/PostgreSQL control produced output, then a synthetic
reason-only failure. It dispatched once, journaled `failed_known`, and emitted
no result or contribution. Its next tick emitted a terminal dead letter; that
reason did not stamp the reservation as `outcome_unknown`. The row stayed
`active`, with no usage or unknown-outcome stamp. At a supplied ledger clock one
second after expiry, the entire ceiling could be lent again:

```json
{"calls":10,"input_tokens":10000,"output_tokens":10000,"wall_clock_seconds":600}
```

Delivery now stamps `potentially_consumed_at` on the server-owned reservation
**before returning work**. The mark and inbox offer commit together. A response
may arrive and cause a dispatch even if its acknowledgement or eventual result
is lost, including with older nodes. The mark therefore means *potentially
consumed*, rather than dispatched, measured usage, or an unknown provider
outcome. Replaying work preserves the first exposure and offer instants.

| Reservation fact | After its dispatch window expires |
| --- | --- |
| Active, never offered, no unknown-outcome stamp | Its allowance becomes available |
| Active, offered, no receipt | Its full held dimensions remain counted |
| Active, outcome unknown | Its full held dimensions remain counted |
| Settled or explicitly released | Settlement or release controls accounting |

The failed-worker control now requires the full-ceiling request to be denied
both before and after the original expiry. Its clock is supplied to the public
reservation function; it neither waits ten minutes nor changes the database
for that assertion. It measures repository accounting, with no live provider
billing involved. The original baseline is recorded in
`docs/decisions/2026-10-04_ordinary-failure-outlives-central-accounting.md`.

Handshake and poll share the guarded offer path. The guard set includes the
node/inbox tenants and the actual local/origin namespaces an imported role
resolves through. Tenant guards precede row locks; affected ceilings are locked in stable order before inbox and reservation
rows, then database time and the wake gate are evaluated. The shared
`role_execution` view now compares recruitment expiry at statement time, so a
guarded delivery does not use an instant cached before its waits. A budgeted command
with an expired, settled, released, missing, or foreign tenant/thread reservation
is withheld. Generic commands and work carrying a budget-denial/null reservation
remain deliverable, so the node can report its refusal. No node-channel or SDK
version changes for this protection. A node executing work for many tenants
receives a cursor prefix within the existing eight-tenant guard limit; a later
ACK cannot skip a deferred tenant's work. Fully evaluated empty prefixes may be
passed internally to reach the next eligible prefix.

`GET /v1/threads/{thread_id}/budget` includes `potentially_consumed_at` when
present and omits it otherwise. The budget response uses UTC date-time strings
with a `+00:00` suffix and preserves stored microsecond precision. It omits
optional dates when the ledger has no value for them. Admission, spend breakers
and usage inspection use the same holding predicate. Migration `0127` backfills active reservations
from bound work items with an existing `offered_at`, including expired or
quarantined rows; it leaves terminal, unoffered and misbound rows unchanged.
Possible-duplicate administration can replace a command's reservation without
resetting its command-wide offer instant, so that backfill conservatively
protects the current reference. It does not claim to date that reference's
first delivery. The backfill timestamp is bounded below by the current
reservation's creation. If work was offered at `2026-09-01T00:00:00Z` and
its replacement reservation was created at `2026-09-01T00:02:00Z`, the
backfill uses the latter instant. Reapplying the migration sequence retains
that date and the pre-existing fields. Missing historical
offer evidence is preserved: a pre-`0078` NULL is not proof of never having been
offered. Backfill may reveal allowance already lent before upgrade;
it retains the possible consumption rather than erasing it.

Channel7 introduced known-failure receipts bound to their own server-issued
physical command/reservation, settling unknown dimensions at the held amount
and emitting no thread answer. The current Rust worker emits channel9 receipts
with the unchanged counted8 payload and journals each known terminal failure with its outgoing event atomically.
Recovered historical failures omit unmeasured usage rather than inventing it.
Missing receipts keep the full allowance until authoritative settlement or
explicit adjudication. The
[node-channel chapter](node-channel.md#rust-worker8-and-saved-receipts) explains
current9, saved8 replay and upgrade limits; its
[known-failure section](node-channel.md#channel-7-known-failure-receipts) shows the
compatible7 shape. Explicit zero-charge adjudication has its own contract.
Selected worker/HTTP-stub controls do not qualify the actual server/PG/accounting
fold, rollout or billing; that broader verification remains in the later batch.

## Admission is serialized

Each admission check sums what is already committed and then records its own
row: the ceiling's held amount, the breaker's tenant-wide spend, and a quota's
uses in its window. Until `SIGNOFF-REPAIR.4.5.3` none of them locked anything.
Command paths hold the tenant's authority guard in shared mode, so two
admissions could interleave. Each would sum the rows committed so far, see room
for one, and both would record it: the ceiling, the breaker or the quota
overshot by one admission per race.

Each check now locks the row it decides against before it sums:

| Check | Lock |
| --- | --- |
| Ceiling (`create_reservation_in_tx`) | `budget_ceilings … FOR UPDATE` |
| Thread spend breaker (`check_spend_breaker_in_tx`) | `spend_breakers … FOR UPDATE`, after the ceiling |
| Private mailbox admission | Recipient/root/source/logical rows, then the same `spend_breakers … FOR UPDATE` before final current gates |
| Quota (`quota::check_in_tx`) | `usage_quotas … FOR UPDATE` |

A second admission waits on the lock. Under READ COMMITTED its later sum sees
what the first committed, so it decides on the first's hold or use. The breaker
lock is the one that matters across ceilings: two admissions against different
threads of one tenant share no ceiling, but the breaker sums both. Every
thread admission takes the ceiling first and the breaker second. The breaker's arm and
reset verbs run under the tenant's exclusive guard, which shared-guard
admissions already exclude.

The live controls watch the second admission wait in `pg_stat_activity`
rather than sleeping and hoping, then commit the first, and require the second
to refuse on it.

## Settle, release, overrun

A node's result settles the reservation the **server** stored on the work
item's inbox row. The `reservation_id` a node puts in its result is never read,
and a live control proves it: a result naming another tenant's reservation
leaves that hold untouched (`SIGNOFF-REPAIR.4.5.4`).

The first successful charge records `settled_at` in UTC at PostgreSQL's
microsecond precision. A repeat settlement preserves that time and the
original charge.

Settlement records **actual** usage: lower than the reservation frees the
difference; higher is an **overrun reported in full**, never clamped. §14.3
asks that estimate errors feed routing; nothing reads an overrun into routing
or capacity planning yet (*corrected 2026-09-30, `SIGNOFF-REPAIR.11.74.4`: this
sentence said they did*; the gap is listed in
`docs/decisions/2026-09-30_the-roadmap-promise-census.md`). Release returns the
unused hold and records its first UTC release time in `settled_at`. An active
reservation can be released once. A never-offered reservation without an
unknown-outcome stamp stops holding at expiry. Offered or **indeterminate**
work keeps its hold beyond expiry
(§14.6: release only amounts not potentially consumed).

**A count nobody measured is charged at the hold.** A completed attempt whose
receipt carries no token count, or one that is not a whole number of zero or
more, settles that dimension at the reserved amount, on the node and at the
server. That is the rule an operator's verdict already applies to *"completed,
by an amount nobody measured"*. Both real adapters report no counts when the
provider's receipt has no usage block. Until `SIGNOFF-REPAIR.11.62` such a
count settled as nothing spent, so every call handed its whole token hold back
and a thread's token ceiling never ran out; on the node, a negative count
wrapped to about 1.8 × 10¹⁹.

The Codex CLI normalizer also leaves output unknown when a present extra
reasoning count is invalid or its sum with output cannot fit the SDK. For
example, input12/output10/reasoning -5 settles known input12 and charges output
at its hold; it cannot settle output5. A measured zero still settles zero.
Receipt examples and the mapping's scope limits are described in
`docs/book/src/adapter-boundary.md`.

### Failed results and unmeasured usage

A dispatched call can produce output and then fail. The SDK's `FailedKnown` event
and failed status-lookup result can carry a measured usage receipt alongside the
reason. The node charges each unmeasured token dimension at its reservation and
preserves the failed result. The same rule applies when the supervisor stops an
attempt for exceeding its output bound. The node charges one dispatched call and
the measured elapsed seconds.

The Node work integration check runs a controlled provider failure through the
Worker and server. It verifies that the ledger still counts the charged
reservation when it evaluates observations one second on either side of the
stored expiry.

For a reservation of input100/output200 tokens:

| Result observed by the node | Local token charge | Measured usage |
| --- | --- | --- |
| Completed with input12/output7 | input12/output7 | the supplied counts |
| Completed without usage | input100/output200 | unknown |
| Failed after dispatch with a reason only, including a proven failed lookup | input100/output200 | unknown |
| Claude budget stop with complete per-model input20/output5 | input20/output5 | the validated per-model counts |
| Claude budget stop with complete output5 and unknown input | input100/output5 | only the output count |
| Typed Claude HTTP 400 after input20/output5 measured | input20/output5 | the validated per-model counts |
| Typed Claude HTTP 400 with empty per-model usage | input100/output200 | unknown |
| Proven refusal before any dispatch | no tokens; the unused hold is released | no provider work dispatched |

Claude budget-stop and typed HTTP 400 receipts retain the failed outcome.
Each validated token dimension settles separately from the other. See
the [Claude result fields and probes](adapter-boundary.md#the-second-real-adapter-the-claude-family-cli).

Charging the reservation is a conservative budget decision, not a provider bill
or proof that those tokens were used. Before REPAIR-0718, a reason-only failure
replaced the token hold with zero spent, letting later work borrow the same
headroom. Three supervisor/journal controls reproduced that loss; the repair
uses the existing unknown-count settlement rule for both failure paths.

The local node ledger keeps that conservative rule. Channel7 now implements
central failure settlement and Rust worker emission: a definitive failed attempt
journals `work_failed` atomically and delivers its physical command, attempt,
reason and measured elapsed seconds. Unknown token counts retain their reserved
charges. Historical journal failures without receipts now recover a durable
failure report with all unmeasured usage omitted, including elapsed seconds;
old channel6 nodes retain central holds. The operator adjudication path above remains
a distinct explicit decision. Native worker/server qualification remains in the
later batch; this implementation does not establish live billing accuracy.

Fresh channel7 failure settlement also requires the server's private immutable
command-binding provenance. Existing rows at migration0129 remain unproved,
because old in-place retries could overwrite their reservation. Such a failure
is refused without settling the latest JSON's hold. New commands acquire the
marker automatically. Prior finalized receipts retain their hash-checked replay;
historical binding reconstruction/adjudication remains separate. The node never
chooses the reservation or supplies the provenance marker.

### A usage too large to count

Settled usage is what a node *reported*, recorded in full, so the ledger can
hold numbers no honest provider produces. Nothing checks a report against the
provider's bill, in either direction: a node that under-reports spends less of
its tenant's budget than it used. A node is its tenant's own executor, so its
reports are trusted as that tenant's own (`SIGNOFF-REPAIR.11.48`). Until `SIGNOFF-REPAIR.4.5.2`, its sums
used plain `u64` addition, and the workspace declares no `[profile.release]`,
so a release build does not check for overflow. Two reports of 2⁶³ tokens
panicked a debug server's admission. In a release build they would have wrapped
to a small held sum, and the ceiling would have lent again. That last part
follows from Rust's release default; it was not run.

`BudgetDimensions::add` is now fallible, like `subtract` beside it. A sum past
`u64` is a typed `BudgetError::Overflow` naming the dimension; it never wraps
and never saturates. The unchecked form no longer exists. Every reader fails
closed:

| Reader | Answer on overflow |
| --- | --- |
| Admission's held sum | `Unavailable`: *the ceiling's held sum cannot be counted* |
| The breaker's spend, and spend plus the request | `Unavailable`: *the tenant's recorded spend cannot be counted* |
| `GET /v1/admin/usage` | `500 ledger_overflow`, naming the dimension |
| The node's `LocalBudget` | reservation refused; a settlement leaves the headroom spent beyond counting, so a later settlement cannot reopen it (a restart of the node does: the ledger is in memory, and the server's ceiling is the durable bound) |

Settlement itself does not reject a large report. The work happened, and
§14.3 records overruns without clamping. A usage too large to count now stops
the ceiling from lending, which is the safe reading of it.

## Administering the spend breaker

The per-tenant spend latch is armed and reset through two `tenant_admin` routes.
Since `SIGNOFF-REPAIR.3.3.4.9` each runs **one** transaction under the tenant's
exclusive authority guard — the admission, the breaker write and a durable record
of what the operation finally did share a single commit — so an arm is ordered
against every in-flight reservation in the tenant and changes to that tenant's
authority. R0746 also retains a Role caller's distinct identity/retirement scopes
through the administrative commit and rechecks eligibility before admission.
Both caller-retirement orders and same-tenant Exclusive waits are qualified. Routing and the final write share one
operation budget. The contract, the outcomes and what the `409` deliberately
does not tell the caller are in
[arming and resetting a spend breaker](authority.md#arming-and-resetting-a-spend-breaker).

The **trip** is a different thing and keeps its own path: it flips inside the
caller's reservation transaction the moment recorded spend plus the request
crosses the threshold, so the latch never lags the ledger it guards.
The trip stores the same UTC instant used to evaluate held spend, at
PostgreSQL's microsecond precision.

A breaker constrains **only the dimensions its threshold names**. Armed at
`{"calls": 100}`, it trips at the hundred-and-first call, whatever tokens those
calls use. Until `SIGNOFF-REPAIR.4.5.6` it compared with `covers`, which a
ceiling uses and which refuses any dimension it does not meter, so a partial
breaker tripped on the first work item, since every work item also asks for
tokens and time. It now compares the projection restricted to the threshold's
dimensions (`BudgetDimensions::restricted_to`). A threshold that names
**nothing** could therefore never trip, and the arm verb refuses it with
`400 invalid_command` (`SIGNOFF-REPAIR.4.5.6.1`).

## Honest limits (Phase 0)

- Reservation references are unsigned (dev profile); workload-identity
  signatures arrive with WP7.
- The node's local ledger is in-memory; the server's ceiling is the durable
  counterpart.
- `.5.1`'s grant evaluation precedes this engine: a reservation requires an
  applicable grant, and a dispatch requires both.

## Prepared aggregate host ledger

The node journal now records finite aggregate host scopes and one durable
maximum per proposed inner call (R0782). Scope limits are subsets of the
physical attempt's metered parent reservation; byte limits add host restrictions.
Independent writers reserve atomically, and reopen/unknown outcomes retain the
original maxima. Records grant no dispatch authority. Node preparation now
checks admission and local root ownership as described below; the actual
producer/dispatch issuer remains separate. R0783 now appends per-call dispatch,
unknown, known-usage and proven-unused facts. Effective charges release only
proven-unused work or the measured remainder; missing dimensions retain maxima,
and overrun is recorded in full. Compatible multi-call conservation across
local/central accounting and exact receipt attribution still precede live use.
R0787 adds a separate read-only measured snapshot: partial measurements stay
unknown rather than becoming held maxima, and known overruns remain visible.
Its inner-call duration sum is distinct from whole-turn elapsed time. The
snapshot does not close a scope or authorize final reporting; see
[measured host usage](node-journal.md#measured-host-usage).
R0788 adds a separate durable closure which stops new holds/dispatch markers,
including older SQL writers on expanded schema. Outstanding charges and late
evidence remain; real producer cleanup still precedes terminal reporting. See
[closing host admission](node-journal.md#closing-host-admission).
R0792 adds a read-only accounting view bound to the original parent. It keeps
observed contract8 usage separate from the parent's conservative candidate
charge; unknown inner maxima are never published as measurements. No budget
mutation or terminal publication is performed by that view. See
[accounting against the original parent](node-journal.md#accounting-against-the-original-parent).
R0794 adds explicit counted8 terminal storage: a closed scope with known call
lifecycles can freeze its original-parent receipt atomically with terminal state
and an outgoing event. Unresolved calls retain their holds; no SDK1 one-call
fallback is used. This storage API does not publish or settle a ledger, and the
ordinary worker does not opt into host execution. See [prepared counted terminal receipts](node-journal.md#prepared-counted-terminal-receipts).
See [finite host scopes and call holds](node-journal.md#finite-host-scopes-and-call-holds)
for examples, lifecycle gates and qualification limits.

R0784 prepares counted channel8 usage with independent optional calls/tokens/time,
so a future host turn can report multiple actual provider calls. Missing call
measurement retains the parent hold; explicit zero and overrun remain independent
of other dimensions. R0785 wires the shared server decoder and typed reported
dimensions into every existing result/refusal and failure settlement exit, while
retaining the version's accounting semantics. R0786 moves the server window to
8/7 and publishes counted8 with frozen7;7 retains its original one-call behavior,
while8 preserves unknown calls at the own parent hold. The focused publication
check passes; server type/runtime/native accounting stays in the later batch.
At that checkpoint Rust emitted8 and the independent writer emitted7. The
[channel chapter](node-channel.md#rust-worker8-and-saved-receipts) explains the
current reporting window, saved receipt replay and remaining qualification.

### Host-to-wire conservation

A controlled two-call host turn now crosses the prepared SQLite, local ledger
and current8 HTTP publication boundaries without becoming SDK1's one call.
The example uses a root parent larger than the inner envelope:

| Dimension | Original parent hold | Measured report | Conservative parent charge |
| --- | --- | --- | --- |
| Calls | 3 | 2 | 2 |
| Input tokens | 100 | 7 | 7 |
| Output tokens | 100 | unknown | 100 |
| Whole-turn seconds | 60 | 5 | 5 |

A third pending inner hold prevents finalization and retains the full local
parent. Explicit unused proof for that never-dispatched hold makes the two
known call lifecycles countable. The terminal success or known-failure receipt
commits before the test's legitimately held local allowance settles once.
The original8 event reaches the HTTP stub with the same physical command,
attempt, operation and event id; its typed measured dimensions survive intact.
A replay returns the first receipt without a send or another local settlement.
Aggregate cap/closed-scope refusal and exhausted local output headroom remain
in force; a partial token observation never refunds the parent's unknown100.

`WorkUsageV8::dimensions().unknown_charged_at(original_parent)` is the shared
arithmetic called by central own-row settlement and matches the local charge
in this control. This is **not an actual central settlement run**: the stub
has no real server/PG/authorization/accounting fold. The test supplies controlled
host facts and elapsed time; it starts no producer and grants no host authority.
Real server types/decoder/HTTP/PG, provider receipt provenance, issuer admission,
startup/cleanup custody and historical rollout remain separate native gates
before live activation. See
`docs/decisions/2026-10-26_host-to-wire-conservation.md`.

### Preparing the node's local host hold

`Node::prepare_host_turn` checks fresh cached admission/current own-tenant epoch,
schedulability, finite original parent/local ceiling and the scope's caps/window
before returning a private `PreparedHostTurn`. It holds the original root,
not the smaller host envelope, and refuses duplicate physical-operation scopes
rather than renewing allowance. A refused preparation leaves no partial scope
or local debit; dropping its owner does not infer a refund. This prepares no
actual provider dispatch. The [journal chapter](node-journal.md#prepared-node-admission-and-local-ownership)
explains the API, lifecycle limits and later producer/cleanup qualification.

The SDK paid dispatch gate shares the physical operation's ownership with
host preparation. The worker quietly defers host-scoped operations; an atomic
journal check also covers the direct supervisor and a late preparation race.
An explicit host-ownership refusal creates no SDK attempt/event and releases
only the SDK invocation's legitimately reserved, never-dispatched allowance.
The original host parent stays held. A journal/commit error still retains
conservative charge; a failed write is not an unused-work verdict. Ordinary
unowned SDK execution is unchanged. See
`docs/decisions/2026-10-26_mixed-sdk-host-operation-ownership.md`.

`PreparedHostTurn::begin` now preserves that same original local root while
committing a freshly checked, immutable-bound outer Dispatch marker. Its active
owner retains a monotonic turn start; its error retains original custody without
refund or renewed allowance. It starts no provider and creates no inner call.
The [bound start contract](node-journal.md#starting-the-original-bound-host-turn)
keeps per-call producer admission, cleanup and final accounting separate.

The active turn now reserves typed pending calls and commits their original
Dispatch markers under fresh admission again. Inner holds use the existing six
caps; they do not debit the original local parent a second time. Marker refusal,
custody drop and raw data proof give no automatic root refund. Late known facts
remain recordable after closure/revocation. The [bound call contract](node-journal.md#fresh-bound-inner-calls)
separates this accounting boundary from exact producer origin and actual I/O.


## Prepared mailbox command accounting

Mailbox automation now has separate immutable command/hold storage and a carried
accounting child. Its effective view counts every original command: missing,
invalid, open or unknown accounting retains the complete original hold even
after expiry; a known terminal uses measured dimensions with missing counts
charged at their own holds. Explicit zero and overrun remain exact. A valid
never-exposed release returns all four dimensions to zero.

Private recipient/root reservation, exposure, receipt, ordinary completion and
explicit saved-answer correction now use this accounting. The existing thread
spend breaker also includes the conservative tenant-wide mailbox amount, as
described below. New private mailbox admission also joins that latch before
final current gates. Mailbox usage inspection now uses the same amount rules. Authenticated node/
lease/host premises and activation remain required work. The current per-thread ceiling rules above stay in place. The [mailbox accounting section](messages.md#command-accounting-and-effective-holds)
shows states, observation/charge examples, missing-state behavior and the selected
native structural control's limits.

## Mailbox amounts in the tenant spend breaker

Before issuing a new thread reservation, an armed tenant breaker now adds all
of that tenant's mailbox command amounts to its thread holds and settled usage.
The thread path keeps its existing ceiling-then-breaker lock order; the mailbox
amount is read while that same tenant latch is retained. Mailbox commands stay
in their own ledger. They get no dummy thread, ceiling or thread reservation.

The tenant reader shares the exact per-command query and conservative amount
rules with recipient/root admission, across all recipient policy versions:

| Mailbox history | Amount counted |
| --- | --- |
| Open/unknown or missing/invalid accounting | Original full hold, including after expiry and saved-answer correction. |
| Valid known terminal with required receipt and answer child when applicable | Exact conservative charge: measured zero and overrun remain exact; missing counts retain their own held values. |
| Known terminal missing required children | Per-dimension maximum of original hold and known charge; incomplete history gives no refund. |
| Valid never-exposed release | Four explicit zeros. |
| Missing required original lineage/logical/source/root/policy parent | Refuse to compute available spend; never drop that command from the sum. |

For example, with two effective mailbox calls and no thread spend, a breaker
metering two calls refuses the next one-call thread reservation and commits its
trip. Other dimensions omitted from that threshold remain unmetered by the
breaker; the thread's own ceiling still applies. Known charge zero can free its
own amount, while an unknown report showing zero observations retains its full
original hold. Raw observations remain separate from conservative charges.

Mailbox and combined thread/mailbox additions use checked arithmetic. A
malformed amount or unsigned overflow refuses the new reservation through the
existing unavailable path; no wrapping, clamping or guessed room. Breaker
inspection and refusal change no original mailbox accounting or receipt.

Both existing thread reservations and new private mailbox admission now join
the same tenant latch, with observed queueing in both directions. Mailbox locks
its recipient/root/source rows before the latch and final advancing permission/
window decision, then projects its complete next envelope only after local
eligibility. A true threshold crossing can commit the trip without new mailbox
admission rows; actual storage errors abort the entire caller.

The usage endpoint now includes mailbox effective amounts and independent
reported observations, as described below. Focused native controls are
implementation evidence; provisioning, authenticated dispatch and full feature
verification remain required before mailbox automation is enabled.

### Logical breaker refusal and storage failure

A logical threshold crossing can commit the breaker trip while refusing a new
reservation. It does not create a thread reservation row. A per-ceiling budget
denial can create its own denied row; missing or malformed data need not create
one. These outcomes must not be inferred from the presence of a reservation row.

The private detailed checker preserves actual SQL/storage errors separately
from logical unavailability. A caller composing other work on that transaction
must roll everything back on a storage error, including earlier provisional
writes. It cannot relabel a failed trip write as a committed logical refusal.
The existing public budget API retains its original error type; new mailbox
composition uses the detailed result.

An actual transaction prelock is available so a mailbox caller can retain the
tenant breaker row before sampling its final advancing permission/window time.
The operation returns no permit, lock flag or cached admission. The later check
runs on the same retained transaction and latch. Mailbox reservation preparation
uses this path and its cross-domain queueing controls. The
[explicit Node Claim workflow](messages.md#orchestrate-an-explicit-node-claim)
describes the signed entry point and its limits.

## Inspecting mailbox amounts and reported observations

`GET /v1/admin/usage?tenant_id=…` still requires an actual tenant-admin inspection
admission before any ledger read. Its authorization header names that separate
read receipt. An unauthorized role or foreign principal receives no aggregate or
mailbox data. Malformed stored dimensions return an error instead of a panic or
a guessed total; a sum too large for unsigned 64-bit counts returns
`500 ledger_overflow` with the checked dimension and addends.

The response now includes:

| Field | Meaning |
| --- | --- |
| `aggregate.held` | Holding thread reservations plus mailbox open/unknown/incomplete holds, including conservative larger known amounts while children are missing. |
| `aggregate.settled` | Thread settled amounts plus complete known mailbox conservative charges, preserving zero, missing-at-own-hold and overrun. This is not a provider invoice. |
| `aggregate.overrun` | Sum of positive counted-charge-minus-original-hold differences. Original charge is not clamped. |
| `aggregate.denied`, `denial_reasons` | Existing actual thread denied-reservation rows. A mailbox breaker refusal creates no such row; its trip is inspected through breaker state/audit, not guessed as a denial count. |
| `threads` | Existing per-thread breakdown only; no dummy mailbox thread. |
| `mailbox.command_counts` | Total commands, holding/settled/released partitions, and missing/invalid accounting counts. Unknown remains holding even with a published correction. |
| `mailbox.held`, `settled`, `effective`, `overrun` | Mailbox-only subtotals using the same per-command classifier as admission/breaker. `effective = held + settled`; each command contributes once. |
| `mailbox.observations.reported_sum` | Sum only the values actually present in original stored observations, including explicit zero. It does not replace conservative charge. |
| `reported_commands`, `unreported_commands` inside observations | Independent counts per dimension. An absent/null observation remains unreported; it is never claimed as measured zero. |

For example, seven mailbox commands can include four known completions, two
unknown outcomes and one offered command with no observations. Suppose one known
completion reports eleven input tokens against a hold of one, while the other
known completions leave some input counts unknown. With one active thread call,
a corresponding response excerpt is:

```json
{
  "aggregate": {
    "held": {"calls":4,"input_tokens":3,"output_tokens":3,"wall_clock_seconds":3},
    "settled": {"calls":0,"input_tokens":14,"output_tokens":3,"wall_clock_seconds":3},
    "overrun": {"calls":0,"input_tokens":10,"output_tokens":0,"wall_clock_seconds":0}
  },
  "mailbox": {
    "command_counts": {
      "total":7,"holding":3,"settled":4,"released":0,
      "accounting_missing":0,"accounting_invalid":0
    },
    "effective": {"calls":3,"input_tokens":17,"output_tokens":6,"wall_clock_seconds":6},
    "observations": {
      "reported_sum": {"calls":0,"input_tokens":11,"output_tokens":4,"wall_clock_seconds":4},
      "reported_commands": {"calls":6,"input_tokens":2,"output_tokens":6,"wall_clock_seconds":6},
      "unreported_commands": {"calls":1,"input_tokens":5,"output_tokens":1,"wall_clock_seconds":1}
    }
  }
}
```

The eleven reported input tokens remain eleven, and their known overrun is ten.
The remaining five commands' input observations remain unknown even though their
conservative amounts are counted. Reported calls can sum to zero while unknown
and offered commands still hold calls. Publishing an archived unknown answer
changes neither its original hold nor its reported observations.

The CLI's JSON usage inspection includes the same `mailbox` object; its existing
human aggregate reads the combined totals. Empty mailbox history preserves the
original thread-only null/unmetered representation. Inspection changes no
original command, accounting or report row. These are stored ledger facts and
reported values, not new authority, physical execution proof or billing receipts.
