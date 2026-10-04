# Ordinary failure outlives central accounting

- **Type:** `decision` + defect qualification
- **Date:** `2026-10-04`
- **Status:** `historical qualified baseline` — durable offer retention repaired
  by REPAIR-0720; authoritative failure settlement and atomic journal remain owned
- **Owner / source:** `PEER-COLLAB.4.3.2.2.2.3.6.2.1`, REPAIR-0719;
  parent `6e6095fb22b09d371194da0c1982d6c90d84be4c`

## Measured behavior

This is the pre-REPAIR-0720 baseline. The successor repair is recorded in
`docs/decisions/2026-10-04_offered-work-retains-central-allowance.md`: offering
work now retains its potentially consumed central allowance beyond expiry.

The actual Rust node, worker, SQLite journal and server run against a supervised,
disposable PostgreSQL database. The adapter is synthetic: it produces output,
then SDK1's reason-only `FailedKnown`. The worker dispatches exactly once,
records one `failed_known` attempt, and emits no result or contribution. On its
next tick the retry gate refuses the terminal attempt and emits one
`work_dead_lettered` with reason `the attempt is terminal`.

The server-owned reservation remains `active`, with `usage = NULL` and
`outcome_unknown_at = NULL`. Through the public `create_reservation` function,
a request for the entire existing ceiling is denied at `expires_at - 1s`, then
accepted at `expires_at + 1s`: all 10 calls, 10,000 input tokens, 10,000 output
tokens and 600 wall-clock seconds are lent again. These are supplied ledger
clock instants; ten minutes did **not** elapse in real time. No database surgery,
live provider dispatch, price or billing measurement is involved.

The consumed run returns rc101: 25 existing controls pass, the desired-denial
control alone fails, zero ignored or filtered. Compilation takes 25.16s and
test execution 48.78s. Its 9855-byte complete log has SHA256
`ab6b1f6758256ebe2ea65a08c03efd5b9a701c0edc6e5d23e6cc79d1759763c4`.
The actual operator control passes both explicit zero-charge release and
full-hold settlement; those authority-bearing decisions remain distinct.

## Root cause

`crates/reasonbraid-node/src/worker.rs` builds an event only for completion.
The failure is terminal in the local journal, but its next-tick dead letter
carries no usage. `crates/reasonbraid-server/src/api.rs` stamps a dead letter's
reservation only for `retry_requires_authorization`, not an ordinary terminal
failure. `crates/reasonbraid-server/src/budget.rs` counts an active hold only
while unexpired or stamped `outcome_unknown_at`; after expiry this unstamped
row contributes no usage. The local repair in REPAIR-0718 retains unmeasured
tokens, but its in-memory ledger cannot replace durable central accounting.

The book also incorrectly said that an already-stamped hold lapses if the node
never reports again. The holding predicate preserves that active stamp, and
operator settlement waits for an applied verdict. This leaf corrects the distinction between
the stamped hold and the unreported or ordinary-failure gap measured here.

## Bounded repair sequence

1. `.6.2.2`: durably retain potentially consumed allowances **before offering
   work**, including older nodes and lost receipts. Preserve unoffered expiry,
   cumulative inspection/breaker agreement, and explicit operator adjudication.
   Serialize the exposure boundary against admission; returning a response
   must never precede its durable protection. An offer is conservative evidence
   of possible consumption, not proof the provider ran. Qualify upgrade/backfill,
   expiry, delivery/replay and concurrent admission through actual PostgreSQL.
2. `.6.2.3`: add a strict authoritative failure report with server-owned
   reservation binding and conservative unknown-usage settlement. ADR-036
   requires a channel version bump for a new message: freeze version6, move
   to7 with6 served unchanged, retain6's extension/range/enrollment vocabulary
   and legacy report reads, and qualify schemas plus independent exchanges.
   The SDK1 failure contract stays reason-only; a failed result is not the
   operator's zero-charge adjudication.
   First, `.6.2.3.1` qualifies a source-derived late-receipt risk: possible-
   duplicate authorization replaces the reservation on the same inbox command,
   while settlement reads its current payload. Inspect original/new holds when
   an old receipt arrives after authorization; the runtime effect is not yet
   qualified. Own and repair a confirmed mismatch before implementing the report
   at `.6.2.3.2`.
3. `.6.2.4`: journal terminal failure and its outgoing receipt in one SQLite
   transaction, then deliver/replay its original id without retrying the provider.
   Qualify direct/proven failure, lost delivery, restart, duplicate receipt and
   actual worker/central expiry end to end before closing the parent. Recover
   pre-upgrade terminal journals conservatively when no failure receipt exists;
   do not fabricate measured historical usage or retry the provider.

A new receipt alone leaves older nodes and missing receipts exposed; it is not
the first protection boundary. Do not promote these planned behaviors as built.

## Evidence integrity and limits

Temporary instrumentation is append-only. The exact original 135546-byte module
is retained with SHA256
`6e1bcf1836e101ccfb4ed457e7d1ab296ccb03cff8c560823f4bb4106f0a102b`;
the qualified 142215-byte instrument has SHA256
`1b37a6c874808623ec6818e50330087fb18578aac80503136d735309e9018066`.
Restore only that owned append byte-for-byte before this documentation commit;
do not commit a failing regression or encode unsafe expiry as desired behavior.
Strict lint, final restoration, book/path/page gates and evidence pins are
recorded in the owning leaf and `target/peer_central_failure_final_proof.json`.

Earlier attempts are not qualification: one was cancelled before execution
(rc130, supervisor stopped); the next passed 25 existing controls but failed
the evidence formatter's crate-directory assumption (rc101). That compilation
took 26m33s, its tests 49.89s. The public runtime `repository_root` API repairs
the formatter. Two read-only diagnostic attempts found compiler children exiting
(rc255/1); no process sample or kernel-root-cause claim was obtained.
Their inputs, logs, stopped-cluster/closed-endpoint proofs and private failed
journals remain under `target/peer_central_failure_baseline_`.

Each runner reaps its test command and stops its owned database; failed clusters
are retained for diagnostics. Later controls clear suite tables, so a retained
cluster is **not** a preserved snapshot of the ordinary failure's ledger rows.
The qualified complete log, exact sources and private SQLite fixture are the
evidence for this control. Raw generated artifacts are not committed.

Final restoration is verified byte-for-byte with no net Rust/Cargo diff. Strict
all-target server clippy passes (rc0,38m06s) on the frozen instrument; formatting,
book, derived pages/anchors, path and ledger gates pass. LIVE_STATUS rotation34
retires8 entries/keeps67, with every retired full body verified in the predecessor
and the standing table unchanged. Its55000-byte threshold is unchanged; the
footer is bound to this executing leaf after correcting the tool default owner.
Before/after and final pins are in the final proof.
