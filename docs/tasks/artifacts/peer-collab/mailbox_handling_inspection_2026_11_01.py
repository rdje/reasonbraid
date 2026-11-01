#!/usr/bin/env python3
"""Exact scoped historical handling inspection control on the supervised PostgreSQL owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::handling_inspection::own_historical_handling_inspection_is_body_free_and_rechecks_handle_after_waits"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_handling_inspection":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_handling_inspection"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_handling_inspection"]
    raise SystemExit(owner.main())
