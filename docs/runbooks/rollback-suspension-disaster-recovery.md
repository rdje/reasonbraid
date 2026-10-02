# Runbook: rollback / suspension / full disaster recovery

- Owner: the director (the accountable owner, `docs/decisions/2026-09-06_accountable-owners.md`)
- Leaf: `PHASE-7.4.2` · Date: 2026-09-08 · Profile: dev (trusted LAN)
- Scope: the whole system must step BACK (a bad release), STOP (a systemic
  incident), or come back from total loss.
- **Honest limit (stated, not hidden):** the dev profile's DR is the
  restore path (the database + the rebuildable binaries); a production
  RPO/RTO pair is the Phase-7 boundary, not invented here.

## Detection

- **The bad release:** the guard red (the doctrine gate, the suites, the
  demo) on the new build — the release-built proof is the check.
- **The systemic incident:** any of the runbooks above at the
  whole-tenant/whole-system scale.
- **The total loss:** the machine/volume is gone.

## Authority

- Suspending a tenant: `tenant_admin` (the boundary freeze — writes stop,
  reads stay).
- Rolling back: the operator (the versioned migrations + the restore).
- Declaring the incident: the accountable owner.

## Safe first actions

1. **Suspend, don't panic-delete.** The freeze stops the writes; the
   evidence stays (the quarantine-preserving rule everywhere).
2. **Freeze the picture:** the guard's last green state, the last dump, the
   release manifest (`release-manifest.json` — the signed record of what
   shipped).

## Diagnostic queries

- The SLO record's guard checks (the demo + the suites — which leg broke).
- `scripts/restore.sh` into an isolated database (the pre-mutation state).
- The migration status + the release manifest (what is running).

## Containment

- The tenant freeze + the breaker arm (nothing new starts).
- The rollback keeps the DATA: the schema rollback is the migration path,
  never a data delete.

## Recovery

- **Rollback (the bad release):** the previous binary (the manifest's
  digests name the artifacts — the signed manifest is the rollback target's
  identity) + the migration status it expects; the data survives (the
  versioned migrations are additive).
  ⚠️ **Measured false across a release that added a migration** (2026-10-02,
  `PHASE-8.6.6.1`, `scripts/rehearse_rollback.py`): the previous binary
  refuses to start on the database the new one migrated, with
  `Error: VersionMissing(121)`. `rb-server` applies its embedded migrations at
  boot, and refuses a database that holds one it does not know.
  ✅ **Since `PHASE-8.6.6.2`, a binary starts on a database a newer one
  EXPANDED**, and names the migrations it does not know in its log; it refuses
  one a newer binary CONTRACTED (a migration named `NNNN_contract_…`), saying a
  rollback across a contraction is a restore. Rehearsed on a synthetic next
  release: across one expansion the previous binary started and read the data;
  across one contraction it refused with that message. ⚠️ This reaches back
  only from the release that shipped it: a binary built before it cannot start
  on any newer schema, so rolling back to one is still a restore. So, for a bad
  release: if every migration it added is an expansion and the previous
  binary has the window, start the previous binary; otherwise roll forward with
  a fix, or restore the dump taken before the upgrade into an empty database and
  start the previous binary there. Writes since the upgrade are then lost.
  ✅ **A node binary rolls back the same way** (`PHASE-8.6.6.4`): its local
  journal migrates at start, and the previous node refused one a newer node had
  migrated (`Error: Journal(Migration(VersionMissing(5)))`, measured by
  `scripts/rehearse_rollback.py --node`). Now it opens a journal a newer node
  expanded, and refuses one a newer node contracted, with the same rule, both
  rehearsed. The same limit applies: only from the node release that shipped it.
  ✅ That restore path is rehearsed (`PHASE-8.6.6.3`, `scripts/rehearse_rollback.py
  --via-restore`) on the real pair, today's server and the release before it
  (`6efd034e`, which predates the window). The previous binary wrote a thread,
  `scripts/backup.sh` dumped the database, and the new binary upgraded it and
  wrote a second thread. `scripts/restore.sh` restored the dump into an empty
  database, and the previous binary started on that. The first thread read back
  whole, and the second was gone.
- **Suspension lift:** after the cause, the boundary re-issues (the freeze
  is reversible only by a superseding act — the recorded decision).
- **Full DR:** the database rebuilds from the migrations + the last dump;
  the binaries rebuild from the source (`make release` — the signed
  manifest re-verifies); the nodes reconcile (the journals' `outcome_unknown`
  paths); the replacement drill recovers the lost nodes.

## Evidence preservation

- The release manifest (the signed before/after identity).
- The last dump + the restore assertions.
- The incident's runbook outputs (whichever family triggered the DR).

## Communication

- The operator declares the incident (the scale, the chosen path) to the
  accountable owner; the closure is a recorded decision.

## Closure tests

- **The rollback rehearsal, every push** (`PHASE-8.6.6.5`): CI's
  `rollback-rehearsal` job runs `scripts/rehearse_release.py` against the
  release the push replaced. The restore path is always required. Rollback by
  binary is required whenever that release has the window and nothing was
  contracted since. Its receipt says which, and why.

- The restore suite + the migration-upgrade suite + the demo's kill points
  on every guard pass.
- The release-built demo proof (the debug AND release-built acceptance)
  before any rollback is undone.
