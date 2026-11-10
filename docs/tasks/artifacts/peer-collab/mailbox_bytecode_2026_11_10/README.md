# Controlled Python bytecode lookup

Owned by `PEER-COLLAB.4.4.6.2.3.3.2.2.2.3.3.2.1` (REPAIR-1316).
Reproduce from within the repository:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/mailbox_bytecode_2026_11_10/probe.py
```

Each run keeps a fresh capture below `target/mailbox-bytecode_2026-11-10/`.
It compiles a synthetic `old` helper, changes its source to equal-length `new`
and restores the source mtime. Both source versions, timestamp-valid old cache,
current source, exact result/status/stdout/stderr and hashes remain owned there.
No participant, provider, VM or product entrypoint runs.

The native Python children use the current installed interpreter's public CLI.
The `-I -B -S` child prints `old`; adding a fresh private cache prefix prints
`new` without creating that cache. This establishes that disabling writes does
not disable cache reads. It does not qualify an actual worker or a complete
loader, dependency tree or confinement boundary.

The first native result is retained at
`target/mailbox-bytecode_2026-11-10/capture-3okgk4cm/result.json`. A later run
uses a repository-relative diagnostic code filename in the compiled fixture;
its result is reported by the command. Neither run rewrites or deletes the
original evidence. Actual launcher/cache isolation is P1 under sibling
`PEER-COLLAB.4.4.6.2.3.3.2.2.2.3.3.2.2`, before activation or renewed
source-origin qualification of affected fixed Python launchers.
