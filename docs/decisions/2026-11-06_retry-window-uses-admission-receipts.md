---
answers:
  - Why can clock-estimation error block replay or renew the retry bound?
  - What proves that a fresh admission may retire prior refusal attempts?
  - How will stale or duplicate admission deliveries avoid renewing retries?
  - What is the legacy-journal rule for causal retry-window adoption?
---
# Retry-window membership uses admission receipts

- **Date:** 2026-11-06
- **Status:** accepted repair design; implementation and qualification pending.
- **Owner:** PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2.
- **Delivery:** journal schema/API2.2, Worker/regressions2.3, then full clean3.6.

## Independent cause evidence

The current Worker converts a server decision date with the latest measured
clock offset and compares that cutoff with local attempt dates. A valid
asymmetric RTT estimate can move this cutoff across prior attempts in either
direction. Two independent same-clock histories demonstrate the defect:

| Valid ten-millisecond RTT sample | Current result | Required result |
| --- | --- | --- |
| Nine milliseconds outbound, one inbound; measured+4ms | New replay still has3 attempts and dead-letters | Fresh admission permits attempt4 |
| Later sample one outbound, nine inbound; measured-4ms | Unchanged admission permits attempt4 | Its already-used three-attempt bound remains exhausted |

With the same histories and symmetric five/five samples, both controls pass.
The control dates are independent of ClockCorrection and lie in consistent
receipt/attempt order. The fake adapter demonstrates counting, not paid provider
spending. Exact logs, fixture identities and source variants are in the owning
leaf. The regression patch is stored with the checkpoint artifact README.

## Selected contract

Retry membership follows locally observed authorization changes, rather than
an estimate of cross-clock temporal order. The existing authenticated channel
already supplies ordered, nonnegative i64 inbox cursors. Plain administrative
replay advances that cursor and refreshes decision date/epoch. The host still
trusts the same delivered admission metadata; a stored row is no new permit.

An additive schema16 stores admission observations and refusal retirements.
Observation kinds distinguish an actual delivery from a conservative legacy
cursor floor. Each actual observation retains its delivered cursor, cached
admission fields and caller-supplied local record time. The transaction's
observation order establishes membership; that annotated date is not an
independent wire-arrival or permission proof. A legacy floor is explicitly not a
claim that this command was delivered at that cursor.

| Input | Cache/retirement result |
| --- | --- |
| First admitted delivery | Record its observation; grant no historical credit merely from initialization |
| Higher cursor, distinct valid cached admission | Save the new observation, refresh allowed authorization fields, and retire prior completed failed_before_dispatch attempts in one write transaction |
| Same cursor, identical facts | Idempotent; no history retirement or renewed retry bound |
| Higher cursor, same admission | Record transport progress without renewing retry rights |
| Older cursor | Preserve the latest authorization and retry window |
| Same actual cursor with conflicting facts | Refuse the inconsistent delivery; no partial authority change |
| Incomplete or malformed admission | Never retire attempts as a newly valid allow; preserve fail-closed admission behavior |

Valid here means structurally valid delivered admission metadata; TTL/epoch
applicability still has to pass independently before dispatch. Admission
equality normalizes the decision instant and preserves the policy/epoch
identity used by CachedDecision. Authz references remain recorded as
provenance. Work intent remains immutable; only the existing explicitly allowed
authorization payload fields may refresh. A usable admission cursor must be
nonnegative i64, as on the published channel; it is not a wall-clock value.

Retirement facts reference the actual new admission observation and original
attempt. They are append-only and do not delete, redate, or rewrite attempt,
transition, usage or outgoing-event history. Only completed pre-dispatch refusal
states may be retired. Prepared, dispatched, unknown and paid/known-terminal
states receive no unused-work or retry credit from this mechanism.

The Worker counts remaining attempts through a coherent journal retry context
and then applies the existing retry verdict. It continues to use checked clock
correction for admission TTL and reservation windows, and retains epoch,
schedulability, reservation/local-cap and unknown-outcome duplicate-risk gates.
Changing an offset alone cannot reset this count. This design changes no
central budget, refund, hold release, SDK profile or operator authority.

## Atomicity and legacy adoption

A single IMMEDIATE SQLite transaction owns command insertion/authorization
refresh, the observation, any refusal retirements and cursor progress. A failed
write rolls back all of them. Read retry context observes cached admission and
count from one database snapshot. Audit facts and original physical history
must survive reopening and remain visible to independent readers.

For an existing command without observation history, initialize a conservative
floor from its original numeric delivery cursor and the journal's durable ACK
high-water mark. This is a local legacy observation, not manufactured delivery
authority, and retires no attempt. A genuinely newer delivered admission must
cross that floor and differ from the held admission before receiving credit.
Already-held legacy facts and duplicate redelivery cannot invent a fresh grant.
Malformed cursor/history refuses rather than guessing. Plain unadmitted
journal traffic retains its existing non-dispatch behavior.

The migration is additive under ROADMAP17.6. It preserves old rows and records
schema16. Earlier readers' expansion tolerance preserves storage readability;
the repaired counting guarantee belongs to the updated Worker. No old binary
or broader runtime qualification is inferred from a data migration.

## Verification owners

Journal slice2.2 covers schema/legacy floors, fresh/same/stale/conflicting
receipts, bounded counting, unknown/foreign-operation preservation, immutable
audit facts, reopen/independent-reader visibility and rollback under a write
fault. It updates affected schema-version expectations without claiming their
whole collections ran. Worker slice2.3 activates both archived independent
controls and the directly affected retry/refusal controls. Complete CI and
broader native qualification remain explicitly scheduled in3.6 after the
feature is implemented. Both original Python causes remain open.
