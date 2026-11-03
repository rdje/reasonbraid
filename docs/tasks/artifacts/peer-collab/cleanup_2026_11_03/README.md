# Daily read-only artifact review — November 3, 2026

Owner: `PEER-COLLAB.4.4.11.4` / REASONBRAID-CLEANUP-0008.
Source revision: `2e3da508e9955a9951053b29da2f58352c031241`.
Fresh custody: `target/cleanup_2026-11-03/`. Never overwrite this historical
custody during a future review. Results belong in the owning change record.

The main checkout's target/release, target/debug/incremental and target/debug/deps
roots and their target/debug ancestor are checked as real directories on the
repository device. Ripgrep does not follow child symlinks. Lists measure names,
not cache obsolescence or payload integrity. Retain every listed artifact.
The PG census requires native read-only OS process visibility; all generated
project output remains on the repository volume. Other repositories are read-only.

Commands, from the repository root:

```bash
python3 -B scripts/project_env.py python3 -B scripts/census_pg_test_clusters.py > target/cleanup_2026-11-03/clusters-dry.log 2>&1
python3 -B scripts/project_env.py rg --files --hidden --no-ignore -0 -g '*.bin' -g '*.log' target/release target/debug/incremental target/debug/deps > target/cleanup_2026-11-03/cache-paths.nul
python3 -B scripts/project_env.py rg --files --hidden --no-ignore --max-depth 1 -0 -g '*.bin' -g '*.log' . target > target/cleanup_2026-11-03/top-level-paths.nul
```

NUL-delimited lists preserve path names. `listing-receipts.json` records actual
commands, statuses and counts. PG results cover only its published main/registered
worktree and printed depth2 stray scopes. No blanket Cargo clean, compiler
retirement, manual PG deletion, submodule or other-repository write occurs.
A suffix, age or count grants no disposal authority. Full feature verification
and publication remain separately owned by PEER-COLLAB.4.4.13.
