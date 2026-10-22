#!/usr/bin/env bash
# Repository-local environment and supervised disposable PostgreSQL runner.
# Usage: bash scripts/run_pg_tests.sh [--help|--list] [authority command_api ...] [--demo]
# PG_BIN selects installed PostgreSQL 16 tools. No suites selects the broad run;
# RB_DEMO=0 omits its demonstration. Caller DATABASE_URL is never used.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# SIGNOFF-REPAIR.11.34 — the collection needs the workspace BINARIES, not just
# the test binaries `cargo test` builds. `profiles`' two R2 joins abort on an
# absent `target/debug/reasonbraid-extract` (deliberately: a control closing a
# coverage gap must not be able to report neither way), and the `pg-tests` CI job
# is a separate runner that never inherits the workspace job's build — so those
# two had never executed there. Both local and CI runs request that preparation
# HERE, explicitly: direct Python callers retain their existing command list.
# The runner validates arguments before supervising the build, so help/list and
# malformed requests need neither a compiler build nor a PostgreSQL cluster.
exec python3 -B "$ROOT/scripts/project_env.py" python3 -B scripts/run_pg_tests.py --prepare-workspace-binaries "$@"
