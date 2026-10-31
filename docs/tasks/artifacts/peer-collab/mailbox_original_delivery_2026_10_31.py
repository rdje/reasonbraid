#!/usr/bin/env python3
"""Exact original command projection/delivery control on the supervised PG owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::original_delivery::only_original_delivery_projects_exact_command_and_rechecks_after_callback_wait"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_original_delivery":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_original_delivery"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_original_delivery"]
    raise SystemExit(owner.main())
