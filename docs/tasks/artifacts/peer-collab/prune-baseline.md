# Prune caller-lifetime checkpoint instruments

Owner: `PEER-COLLAB.4.3.2.2.2.3.20.6.4.4.1` / DOC0299.
Named original: `7ed2424c397d5a3c2c771961148aa58404a900c1`.
Generated custody: `target/peer_prune_r0757/`.

The immutable R0747 producer remains unchanged. This checkpoint selects only
its four prune orders: live, already retired, retirement committed while the
request waits, and an earlier admitted action held at its effect INSERT.
The stored inbox has one old acknowledged row to delete and one old acknowledged
quarantined row to retain. No node dispatch, provider, journal or billing result
is established. The original's two unsafe orders are expected failures, not a
qualified repair.

The narrowed producer is
`docs/tasks/artifacts/peer-collab/admin_prune_retirement_baseline.patch`.
Apply only at the named original in an owned workspace of this same project,
after committing the current task. Never apply it over later promoted controls.
Retrieve the archived artifact before selecting that original:

```bash
git apply --check docs/tasks/artifacts/peer-collab/admin_prune_retirement_baseline.patch
git apply docs/tasks/artifacts/peer-collab/admin_prune_retirement_baseline.patch
RB_DEMO=0 bash scripts/run_pg_tests.sh administrative_effects
git apply --reverse --check docs/tasks/artifacts/peer-collab/admin_prune_retirement_baseline.patch
git apply --reverse docs/tasks/artifacts/peer-collab/admin_prune_retirement_baseline.patch
```

Consume the public runner and preserve its complete raw logs and stopped failed
fixture before restoration. An expected assertion failure is accepted only when
all exact native names/outcomes and complete bounded states agree.
`docs/tasks/artifacts/peer-collab/prune_baseline_expected_results.json` freezes
the original population separately from any future repaired checkpoint.

For a fresh producer replay, copy this checkpoint's Python instruments into a
clean task-owned workspace at the named original, leaving the new narrowed
archive and temporary module absent. Run through `scripts/project_env.py`:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_baseline_setup_from_git.py
```

This re-derives the recorded input membership from named Git crate/migration
paths and fourteen explicit root/runtime inputs. The exact executed legacy
initializer, `docs/tasks/artifacts/peer-collab/prune_baseline_setup.py`, remains
pinned separately; it used retained earlier input banks. The Git-based replayer
has identical producer logic apart from that discovery and self identity.
Its scope/source inverse is checked against the frozen original bank. Both
refuse existing custody rather than overwriting it. Setup reconstructs the
original through public Git apply/reverse in same-project proof directories,
keeps seventeen common helpers exact, formats the four-case projection and
checks the narrow archive before installing only its registration and module.

`docs/tasks/artifacts/peer-collab/prune_readbacks.py` independently checks all
before/during/after fields, caller/parent/receipt/effect, deletion classes,
quarantine retention, cutoff clocks and every unaffected stored target field.
It reuses the existing pure foreign-caller foundation reader.
`docs/tasks/artifacts/peer-collab/prune_historical_controls.py` reconsumes four
retained R0747 states and refuses copied state/protocol faults; those are not
new native tests.

`docs/tasks/artifacts/peer-collab/prune_run_and_collect.py` captures public runner
output through held descriptors and records a sampled native cohort. After
consuming the tool result, write its actual exit to the custody's
`driver_tool_result.json`, then run the qualifier and native closure instruments
before the public restore/replay/restore. The restored verifier checks fresh
Git identities, all receipts, archive/source/raw pins and public handoff.
A pending actual result must refuse qualification. Preserve the failed fixture;
no manual PostgreSQL/cache cleanup is part of this checkpoint.

The separate large-window input finding is owned by the prune parent's `.4`
child. It does not change this frozen caller baseline or qualify an HTTP outcome.
