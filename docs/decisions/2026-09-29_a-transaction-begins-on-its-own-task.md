---
answers:
  - Why does the server start PostgreSQL transactions through `db::begin` instead of `pool.begin()`?
  - What happens when a request is cancelled while its BEGIN waits for the database?
  - How was the cancelled-BEGIN defect reproduced without a seam in product code?
  - Does the node's SQLite journal have the same defect?
---
# A transaction begins on its own task

- **Type:** decision
- **Status:** active. Enforced by `POOL-BEGIN` (`scripts/check_pool_begin.py`, project slot).
- **Owner:** `SIGNOFF-REPAIR.11.2.12`
- **Date:** 2026-09-29
- **Work unit:** `REASONBRAID-REPAIR-0584`

## The defect

SQLx 0.8.6 counts a PostgreSQL transaction only once its `BEGIN` is acknowledged
(`sqlx-postgres-0.8.6/src/transaction.rs`, `PgTransactionManager::begin`), and the
guard that rolls back a dropped transaction rolls back only a counted one. A caller
dropped in between, such as a request handler whose client disconnected, therefore
queues no rollback. The pool's return path (`sqlx-core-0.8.6/src/pool/connection.rs`,
`return_to_pool`) only pings, and a ping succeeds inside a transaction block. The
next caller receives a connection that is still inside the abandoned transaction.

The harm was measured, not inferred. The next caller's ordinary write is
acknowledged and belongs to no transaction that will commit, so an unrelated
request's rollback on the same connection undoes it.

## How it was reproduced

`a_begin_cancelled_before_its_acknowledgement_leaves_no_transaction_behind`
(`crates/reasonbraid-server/tests/atomic_transaction.rs`) holds the window open
with no hook in product code: it pauses the connection's own PostgreSQL backend
with `SIGSTOP`, lets the caller give up on `BEGIN`, and resumes the backend.
PostgreSQL then reports the backend `idle in transaction`, and the acknowledged
write is gone after the unrelated rollback. Two earlier runs of the same test
passed, and each pass was a flaw in the test, not evidence:

- the pool's default acquire-time ping hung on the paused backend, so no `BEGIN`
  was ever sent;
- the connection's asynchronous return ping had not been answered when the pause
  began, so the connection was not yet back in the pool.

The test skips the acquire ping and waits for the connection to be idle before
pausing. The window it measures opens after the ping that the production pool
performs.

## The decision

`crate::db::begin(pool)` runs `pool.begin()` on its own task. A caller that gives up
abandons the task, not the `BEGIN`: the task finishes, the transaction it returns
is counted, and dropping it queues the driver's own `ROLLBACK` before the connection
is reused. The normal path costs one task spawn and no extra round trip.

Rejected:

- **A pool `after_release` check.** It would cover every path, but it costs a
  round trip on every release, and the driver exposes no transaction state to
  test without one. A timestamp comparison looked like a free test and is wrong
  under the extended query protocol: `transaction_timestamp()` and
  `statement_timestamp()` differ even outside a transaction.
- **The guarded runner's lease at every site.** `authority::transaction` closes a
  leased connection unless its commit is confirmed. That fits a runner that owns
  its whole transaction. The 27 ordinary sites hold an owning transaction that
  borrows nothing.

All 27 PostgreSQL transaction starts in product code moved onto `db::begin`, and
`POOL-BEGIN` refuses a new one outside it. The one other sanctioned start is the
guarded runner's leased `begin_with`.

## What it does not cover

- **SQLite is not affected.** The node's journal uses `sqlx-sqlite`, whose worker
  rolls back a `BEGIN` it could not deliver (`sqlx-sqlite-0.8.6/src/connection/worker.rs`,
  `Command::Begin`).
- **A runtime shutting down** cancels the spawned task itself. The pool closes with
  the runtime, so no connection is reused.
- **`POOL-BEGIN` reads text.** A transaction started through a macro, or through a
  re-export under another name, is not seen.
