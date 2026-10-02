# A release rolls back by binary across expansions, and a contraction says so in its name (`PHASE-8.6.6.2`)

- **Type:** decision
- **Status:** accepted
- **Owner:** `PHASE-8.6.6.2`
- **Work unit:** `REASONBRAID-REPAIR-0654`
- **Date:** 2026-10-02

## Context

ROADMAP §17.6: *"Use expand/migrate/contract schema changes. New binaries first
tolerate old and new representations; backfill is resumable and observable;
destructive contraction occurs only after compatibility windows and rollback
points."* The runbook (`docs/runbooks/rollback-suspension-disaster-recovery.md`)
rolled a bad release back by the previous binary. Nothing had run that.
`PHASE-8.6.6.1` built `scripts/rehearse_rollback.py` and ran it. The previous
release's `rb-server` refused the upgraded database with
`Error: VersionMissing(121)`, because the boot applied its embedded migrations
with sqlx's defaults, which refuse a database that holds a migration the binary
does not know. There was no rollback window at all. A census of the 121
migrations found 33 that drop, rename, retype, narrow or delete, so the
history would not have allowed one either.

## The decision

1. **A binary tolerates a database a newer binary expanded.** The boot reads the
   applied migrations first. If none it does not know is a contraction, it runs
   its own with `ignore_missing` and names the ones ahead of it in its log
   (`crates/reasonbraid-server/src/schema_window.rs`).
2. **A contraction is named.** A migration that removes or narrows something is
   `NNNN_contract_<what>.sql`. sqlx records its description as `contract …`,
   and a binary that does not know it refuses the database. The refusal says
   that a rollback across a contraction is a restore.
3. **A gate keeps the rest additive.** `MIGRATION-EXPAND` refuses, in any
   migration after `0121` not named a contraction: dropping or renaming,
   changing a type or making a column `NOT NULL`, adding a `NOT NULL` column
   without a default, adding a constraint or unique index to a table the file
   did not create, and deleting rows. A statement the rule cannot see is safe
   may carry `-- expand-safe: <why>`, which the gate prints.

Rehearsed on a synthetic next release, with the current binary as the previous
one. Across one expansion it started, named `0122 rehearsal expand note`, and
read the data back. Across one contraction it refused with the restore message.

## What it does not do

- **It reaches back only from the release that ships it.** A binary built
  before this cannot start on any newer schema, so rolling back to one is a
  restore.
- **It checks the schema, not the data's meaning.** An expansion that writes a
  value an older binary misreads, such as a new enum word in a text column,
  passes the gate; only a rehearsal finds it. Making the rehearsal a release
  check is `PHASE-8.6.6.5`.
- ⚠️ **Since covered:** the restore path was rehearsed by `PHASE-8.6.6.3` on
  the real release pair. The node's journal is under the same rule since
  `PHASE-8.6.6.4`: the judgement moved to `reasonbraid_core::schema_window`,
  one definition for the server's PostgreSQL and the node's SQLite journal, and
  `MIGRATION-EXPAND` reads the journal's migrations from their own baseline,
  `0005`. The previous node had refused a newer journal with
  `VersionMissing(5)`; both cases were rehearsed with `--node`.

## answers:

- **Can a ReasonBraid release be rolled back by starting the previous binary?**
  Yes, when every migration the release added is an expansion and the previous
  binary was built with this window (from the release after 2026-10-02). Across
  a contraction, or to an older binary, it is a restore. `scripts/rehearse_rollback.py`
  answers it for any two binaries.
- **How do I remove a column or table?** Stop using it in one release; drop it in
  a later one, in a migration named `NNNN_contract_<what>.sql`.
