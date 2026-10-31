answers: does clock_timestamp inside SELECT FOR UPDATE run after its row-lock wait; why can an expired lease pass a volatile clock predicate; how do I prove fresh lease admission after unchanged-row contention

# A locking SELECT can project before its row lock

- **Type:** `knowledge`
- **Date:** `2026-10-31`
- **Owner / source:** `PEER-COLLAB.4.4.4.1.1`, REASONBRAID-REPAIR-1124

The clock source and the point where it is evaluated are separate properties.
A database clock that advances within a transaction is insufficient if the
predicate runs before the wait it is meant to outlive.

The original `NodeChannelState::verify_fencing_in_tx` selected
`lease_expires_at > clock_timestamp()` with matching node/token/epoch and
`FOR UPDATE`. The observed PostgreSQL plan placed that comparison in the
`Index Scan` output below `LockRows`. A control acquired the lease row without
updating it, observed the verifier blocked on that exact holder, waited for the
issued lease to expire on the database clock, and released the lock. The
verifier returned success. The row's unchanged `xmin` ruled out a replacement
tuple forcing a fresh evaluation. A separate immediate call refused expiry.

A row-rotation control does not establish this property: updating the row can
force re-evaluation and hide the unchanged-row timing defect. Nor does a wait
before this SQL statement establish the order inside its plan.

The repair reads the matched expiry under `FOR UPDATE`, then samples
`clock_timestamp()` in a separate statement on the same transaction. Retaining
the row lock prevents token/epoch rotation between those operations. Compare
the stored expiry with that database-derived time; do not introduce a process
clock, pool checkout or new transaction. The actual caller retains commit and
rollback. Later admission points after other waits need their own current checks.

Reverify the actual helper through the owned cluster runner:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/lease_row_wait_2026_10_31.py
```

The owning leaf holds the original failures, redacted plan and repair result.
This is a measured counterexample to a timing assumption, not a claim that all
PostgreSQL versions or all locking plans evaluate every projection identically.
The timestamp-binding census measures stored Rust instants and precision; it
does not prove SQL evaluation order. Review of other relevant projection
candidates is separately owned by `PEER-COLLAB.4.4.9.1` after feature completion.
