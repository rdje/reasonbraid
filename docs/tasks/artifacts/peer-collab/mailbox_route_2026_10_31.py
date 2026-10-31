#!/usr/bin/env python3
"""Exact prepared mailbox-route control via the supervised PostgreSQL owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "mailbox_caller::discovery_uses_actual_local_node_and_rechecks_after_coordination_wait"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_route":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--test",
                "node_channel", CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_route"] = ("reasonbraid-server", "node_channel")
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_route"]
    raise SystemExit(owner.main())
