---
answers:
  - How do pre-upgrade terminal failed node journals recover a missing receipt?
  - Does recovery retry the provider or rewrite the original attempt?
  - Are historical timestamps or absent token receipts treated as measured usage?
  - Does restart or permanent refusal create a new failure event id?
  - Can historical failure recovery settle an unproved central reservation binding?
---
# Recover historical failed-journal receipts

Owner: PEER-COLLAB.4.3.2.2.2.3.6.2.4.3.2; REASONBRAID-REPAIR-0776.

Older failed_known attempts have no outgoing failure event. Before its retry,
admission or dispatch decisions, Worker::process now recovers a missing receipt
for the latest known-failed attempt. The journal's crate-private transaction
checks the operation/attempt is still failed_known and searches every matching
work_failed event, irrespective of acknowledgement/refusal. Only absence inserts
a fresh event. A collision errors, never silently discarding an intended event.
The existing single-writer pool serializes these decisions. No journal migration
or terminal transition, evidence, provider handle, timestamp/history edit occurs.

The worker uses strict WorkReportV7::WorkFailed with the physical command and
durable attempt ids. It reads retained textual reason from the evidence's reason
field or an evidence string. Missing explanation is stated explicitly; malformed
JSON evidence is a storage error, not a guessed provider fact. The existing
storable wire reason replacement/bound applies, leaving full evidence local.
All usage is omitted: neither old timestamps nor reason-only evidence establishes
measured elapsed time, token counts or zero-charge authority. A three-day-old
failure must not be reported as three days of measured provider execution.

Only a newly inserted receipt is delivered immediately via the existing Node
path. Transport failure leaves it durable/pending and calls for reconcile.
Restart/reconcile re-emits its original id. Re-processing accepted or pending
receipts creates no new failure event; refused receipts also deduplicate and
retain the existing dead-letter fallback without provider dispatch. New atomic
R0774 terminal receipts pass the same existing-event check without replacement.
No extra provider lookup or retry is performed to reconstruct historical facts.

Server-first upgrade includes R0775's binding guard. Existing central rows at
migration0129 stay unproved. Their fresh failure receipt is refused before
settlement/physical claim/quarantine, while its ordinary received-event fact and
local failure fact remain visible. Allowance stays conservative. Independent
retained-history reconciliation6.2.3.1.3 must establish missing bindings or reach
an authorized adjudication. This recovery does not infer overwritten generations
or expose a node-supplied reservation/marker override.

The selected synthetic worker control covers both retained/missing explanation,
old nonzero age with usage omitted, loss after durable insert, journal reopening,
original-id replay, unchanged original summary/history, repeated processing,
permanent-refusal dedup and zero provider invocations. Selected command:
cargo test -p reasonbraid-node --test worker_failures
historical_known_failure_receipt_recovers --locked. Actual e119ac returns0:
one selected test passed,0 failed,4 filtered; compile2m18s/test0.03s. Full output
consumed and receipt retained at
target/historical_failure_2026-10-26/run-1/result.json. No Rust source changed
after launch. Central migration/accounting/version-window and
other broader controls remain6.2.4.4/38.3; no live billing/provider, rollback or
macro qualification is promoted.
