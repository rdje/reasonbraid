---
answers:
  - Why can clock-estimation error block replay or renew the retry bound?
  - What proves that a fresh admission may retire prior refusal attempts?
  - How will stale or duplicate admission deliveries avoid renewing retries?
  - What is the legacy-journal rule for causal retry-window adoption?
---
# Retry-window membership uses admission receipts

- **Date:** 2026-11-06
- **Status:** schema/API and Worker integration implemented with focused controls; full qualification pending.
- **Owner:** PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2.
- **Delivery:** journal schema/API2.2, Worker/regressions2.3, then full clean3.6.

## Independent cause evidence

The original Worker converted a server decision date with the latest measured
clock offset and compared that cutoff with local attempt dates. A valid
asymmetric RTT estimate can move this cutoff across prior attempts in either
direction. Two independent same-clock histories demonstrate the defect:

| Valid ten-millisecond RTT sample | Original result | Required result |
| --- | --- | --- |
| Nine milliseconds outbound, one inbound; measured+4ms | New replay still has3 attempts and dead-letters | Fresh admission permits attempt4 |
| Later sample one outbound, nine inbound; measured-4ms | Unchanged admission permits attempt4 | Its already-used three-attempt bound remains exhausted |

With the same histories and symmetric five/five samples, both controls pass.
The control dates are independent of ClockCorrection and lie in consistent
receipt/attempt order. The fake adapter demonstrates counting, not paid provider
spending. Exact logs, fixture identities and source variants are in the owning
leaf. The historical diff now regenerates through
`docs/tasks/artifacts/peer-collab/retry_clock_regression_recipe.py` from authored
R1240 source and the restored R1238 base. It recovers the exact146-line original
helper/two-test program, checks source-format conservation and six complete Git
states, and writes only fresh ignored target output/JSON. No stored patch blob
is an input, no current runtime source changes, and no new Rust test/native
result follows. The original archive is removed/ignored under
GENERATED-ARTIFACTS.3.2.3.6.2; actual reconstruction passes with permanent absence.
Current command and original RED/focused-repair/full
verification limits are in the checkpoint artifact README.

## Selected contract

Retry membership follows locally observed ordered re-admission events, rather than
an estimate of cross-clock temporal order. The existing authenticated channel
already supplies ordered, nonnegative i64 inbox cursors. Plain administrative
replay advances that cursor and refreshes decision date/epoch. Its new cursor
identifies the new event even if decision dates happen to collide; the existing
authorization reference may stay unchanged. Ordinary retransmission retains
the original cursor (owned server authority/node_admin.rs replay contract). The host still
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
| Higher cursor for this command, valid cached admission | Save the new observation, refresh allowed authorization fields, and retire prior completed failed_before_dispatch attempts in one write transaction |
| Same cursor, identical facts | Idempotent; no history retirement or renewed retry bound |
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
count from one database snapshot. Existing retirement credits are used only
when the latest actual observation matches the cached facts and unobserved
generation; otherwise all attempts count conservatively. Audit facts and original physical history
must survive reopening and remain visible to independent readers.

Legacy refinement in the storage slice: older readers did not retain the last
admission observed for each attempt, so local rows alone cannot establish
which pre-upgrade grant was already used. The first authenticated modern
handshake/poll high-water observation establishes a floor for legacy commands
without modern initialization or a floor for their current unobserved-writer
generation. Include the durable local
ACK and known delivery cursor floors conservatively. It is a legacy floor,
not manufactured delivery authority, and retires no attempt.

Node integration records that high-water observation before journaling replay.
It establishes floors even for legacy cached commands absent from that batch,
so an operator's later fresh replay can cross the established floor. Repeated
observations do not raise an already-established command floor. Old readers
may add legacy rows or refresh existing caches during a rollback. Additive
command serial columns and a trigger detect old-style cache updates, even
byte-identical ones: modern writes advance a write serial; other updates
advance the unobserved generation. Each such generation needs its own floor
on the next modern observation. A stale observation cannot silently credit a
cache updated by another writer. These are attribution facts, not permissions. No full-history attribution is invented.

Before this bootstrap, generic journal writes may retain delivered facts but
grant no legacy retry credit. A genuinely newer admission must cross the floor
before retiring prior completed refusals. The newer cursor is the ordered
re-admission identity; descriptor inequality is not an additional requirement.
Initialization, already-held facts and duplicate redelivery cannot invent a
fresh grant. Malformed active cursors/history refuse rather than guessing;
plain unadmitted journal traffic retains its non-dispatch behavior. Record
times are annotations; ordering follows the observed transaction and cursor.

The migration is additive under ROADMAP17.6. It preserves old rows and records
schema16. Earlier readers' expansion tolerance preserves storage readability;
the repaired counting guarantee belongs to the updated Worker. No old binary
or broader runtime qualification is inferred from a data migration.

## Verification owners

Completed journal slice2.2 covers schema/legacy floors, fresh/same/stale/conflicting
receipts, bounded counting, unknown/foreign-operation preservation, immutable
audit facts, reopen/independent-reader visibility and rollback under a write
fault. It updates affected schema-version expectations without claiming their
whole collections ran. Completed Worker slice2.3 activates both archived independent
controls and the directly affected retry/refusal controls. Handshake and poll
establish legacy floors before journaling their batches, including cached
commands absent from an empty response. The six selected Worker controls pass;
that focused result does not establish the deferred complete checkpoint. Complete CI and
broader native qualification remain explicitly scheduled in3.6 after the
feature is implemented. Both original Python causes remain open.
