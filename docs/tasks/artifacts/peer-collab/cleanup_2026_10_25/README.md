# Daily cleanup observers — October 25, 2026

Owner: `PEER-COLLAB.4.3.2.2.2.3.35` / DOC0306.
Named predecessor: `42f4523c4230b50311725671749488bc6b2067c6`.
These are read-only checkpoint observers with exclusive output under
`target/cleanup_2026-10-25/`. The prior day's producers and proof are immutable.
Only the published PostgreSQL guard may remove a qualified cluster. Compiler
components and logs have no deletion disposition in these observers.

Run from the repository root through `scripts/project_env.py`:

```bash
python3 -B scripts/project_env.py python3 -B scripts/census_pg_test_clusters.py --self-test
python3 -B scripts/project_env.py python3 -B scripts/census_pg_test_clusters.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_25/population.py freeze
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_25/protection.py before
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_25/cache_inventory.py
```

Keep complete public output in `clusters_dry.log`. The population observer
requires an empty eligibility set; audit a nonempty set before proceeding. It
independently compares the public table with main/owned-worktree cluster
identities, receipts, counts, bytes and tracked citations. Prior protected pins
and FIFO metadata come from the previous day's qualified freeze. FIFO contents
are never opened. The protection observer also preserves every entry under the
current adjudication proof and complete archived API/book, plus the manifest,
current observer sources and public guard. It follows no links and reads no
special-file contents.

After the independent frozen population and protected content qualify:

```bash
python3 -B scripts/project_env.py python3 -B scripts/census_pg_test_clusters.py --retire --confirm
python3 -B scripts/project_env.py python3 -B scripts/census_pg_test_clusters.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_25/population.py residue
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_25/protection.py after
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_25/verify.py
```

Retain full operation/after-census output in `retire.log` and `clusters_after.log`.
The final verifier requires actual consumed tool results, unchanged frozen
identities/content and copied-fault controls. The cache inventory independently
compares rg/scandir `.bin` and `.log` populations in release, debug incremental
and debug deps, and records top-level logs. It removes nothing. Record the
latest dated outcome only after actual qualification; preserve existing proof
rather than overwriting an earlier attempt.
