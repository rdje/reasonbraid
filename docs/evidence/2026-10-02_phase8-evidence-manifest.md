# Phase 8 evidence manifest (`PHASE-8.6.8.2`)

The gate package's evidence: the guard of record and what each lane's evidence
is. Every number re-derives from the receipts named below: re-run the command
and compare (`docs/CLAIM_VERIFICATION.md`). The receipts live under the
untracked `target/`; the command that produced them is tracked.

## The guard of record

`python3 -B scripts/run_checkpoint.py` (`PHASE-8.6.8.1`), the eight commands of
`docs/ci.md` in order on a clean tree, at **`7b21f9616da3210995b9cdd5651822510fdb5ff0`**,
2026-10-02 11:38:57Z → 13:11:57Z: *"CHECKPOINT PASSED"*, nothing skipped
(`target/checkpoint/20261002T113857Z-7b21f961-ykdmx0cu/summary.json`,
`receipts.jsonl`, one log per command).

| Command | rc | Seconds | What it shows |
| --- | --- | --- | --- |
| `01-build` — `cargo build --workspace --bins --locked` | 0 | 1.4 | every binary builds from the lockfile |
| `02-check` — `make check` (fmt, strict clippy over all targets and features, the workspace's tests through the pinned browser runtime) | 0 | 789.5 | 123 test binaries: 1,364 passed, 0 failed, 9 ignored |
| `03-python` — the Python controls (`unittest discover -s scripts/tests`) | 0 | 23.6 | 109 tests |
| `04-pg-demo` — `run_pg_tests.sh --demo` | 0 | 4,662.4 | 52 live PostgreSQL suites: 615 passed, 0 failed; the two-host demonstration *"ALL acceptance checks passed"* |
| `05-gate` — `make gate` | 0 | 97.2 | *"all doctrines green"* |
| `06-deny` — `cargo deny check` | 0 | 1.0 | *"advisories ok, bans ok, licenses ok, sources ok"*; the advisory database was refreshed during the run |
| `07-secret-scan` — `gitleaks detect --redact` | 0 | 4.6 | *"1183 commits scanned … no leaks found"* |
| `08-book` — `make book` | 0 | 0.3 | the HTML book written |

Re-derive the counts: `python3` over `02-check.log` and `04-pg-demo.log`
summing each `test result: … N passed; N failed; N ignored` line, and `grep -c
'pg-tests: running' 04-pg-demo.log` for the suites.

## The runs that did not count, and why

A checkpoint that stops is a failed one, never a partial pass. Two did, each on
a control that failed while the code it controlled was correct; each was
repaired before the run above.

| Run | At | Stopped at | Cause, and its repair |
| --- | --- | --- | --- |
| 1 | `7d5a3bb5` | `02-check`, after 3,169.1 s | a browser worker control waited on a process group holding an unreaped zombie, which Darwin reports as denied; repaired by `SIGNOFF-REPAIR.11.83` (`REASONBRAID-REPAIR-0665`) |
| 2 | `88b36d32` | `03-python`, after 20.4 s | eight task-acceptance controls failed, broken since `REPAIR-0605`, because the checker read leaves through the checked repository's reader; repaired by `SIGNOFF-REPAIR.11.84` (`REASONBRAID-REPAIR-0667`), with `SCRIPT-CONTROLS` (`.11.84.1`) so a script's change runs its controls |

A launch before run 1 (`…-ecm28eq0`) was stopped by hand within seconds: started
under the background tool's two-hour limit, it was relaunched detached.

## G8's evidence, line by line

| Line | Evidence |
| --- | --- |
| Upgrade | `crates/reasonbraid-server/tests/migration_upgrade.rs`, in `04-pg-demo` |
| Rollback | `PHASE-8.6.6.1`–`.6.6.5`; `scripts/rehearse_rollback.py`, `scripts/rehearse_release.py`, `MIGRATION-EXPAND` in `05-gate`; the CI job `rollback-rehearsal` |
| Old-node window | `PHASE-8.6.4`; ADR-036; the version-5 and `reasonbraid/0.4` clients in the server suites |
| Adapter conformance | `PHASE-8.6.7`; `crates/reasonbraid-adapter/tests/` (`adapter_conformance`, `third_party_certification`, `harness_bounds`, `conformance_map`) in `02-check` |
| The published protocol | `PHASE-8.6.3`; the schema tests in `02-check` |
| The independent implementation | `PHASE-8.6.5`; the suite `independent_node` in `04-pg-demo`; `INDEPENDENT-NODE` in `05-gate` |

## What this manifest does not show

- **The remote run.** The authoritative pre-push gate
  (`docs/decisions/2026-09-12_checkpoint-gate-authority.md`) runs at the next
  push, and the `rollback-rehearsal` job has never run remotely. Both are
  consumed then.
- **A signature.** The record is unsigned; `ROADMAP.md` §19.7's machine-produced,
  signed gate manifest is partly built (this file is written from the receipts by
  hand), and its signing is owned by `PHASE-9.6.1`.
- **Documentation commits after the evidence revision.** The subtraction and gate
  records that follow `7b21f961` change no code.
