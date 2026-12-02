# December 2 legacy compiler cleanup

`GENERATED-ARTIFACTS.5.8` owns the director’s request to reduce the local
`target/` directory safely. This operation reuses the November 5 selective
compiler predicates, controls, full manifest validation, native process
and handle checks, no-follow removal, and exact residue verification.
It only selects uncited, single-link compiler outputs from
`target/debug/deps/` and `target/debug/incremental/`. Preserve the active
prepared binaries and the launcher-managed `target/cargo-build/`
intermediates for qualification. PostgreSQL, browser and native fixtures
and the managed mutation-test worktree stay outside this retirement scope.

Run through `python3 -B scripts/project_env.py` with assertions enabled.
Use a fresh attempt and keep the committed source and compiler populations
fixed from controls through qualification. The following uses attempt 2
after the initial controls-only attempt was used to verify this wrapper.
Each action's full native status and output must be consumed before its
dependent action starts.

```bash
recipe=docs/tasks/artifacts/peer-collab/cleanup_2026_12_02/compiler.py
python3 -B scripts/project_env.py python3 -B "$recipe" controls --attempt 2 &&
python3 -B scripts/project_env.py python3 -B "$recipe" freeze --attempt 2 &&
python3 -B scripts/project_env.py python3 -B "$recipe" review --attempt 2
```

Authorize retirement only after reviewing the frozen classification,
honoring the shared-host work window, and confirming the native
process/handle census. The operation revalidates the manifest and protected
data before removing the first file. If an action is interrupted, reconcile
its durable intent from its own receipt. Keep every generated report in
ignored `target/cleanup_2026-12-02/`.

```bash
python3 -B scripts/project_env.py python3 -B "$recipe" protect-before --attempt 2 &&
python3 -B scripts/project_env.py python3 -B "$recipe" retire --attempt 2 --confirm &&
python3 -B scripts/project_env.py python3 -B "$recipe" residue --attempt 2 &&
python3 -B scripts/project_env.py python3 -B "$recipe" protect-after --attempt 2 &&
python3 -B scripts/project_env.py python3 -B "$recipe" qualify --attempt 2
```

Measure allocated KiB before and after with identical one-pass
`du -xk -d 1 target` commands, with no build or other cleanup running.
Compare the same rows and credit only the observed decrease. The manifest's
logical file lengths and the volume's free space are separate measurements.
Regenerate retired outputs through the canonical locked Cargo build if needed.
