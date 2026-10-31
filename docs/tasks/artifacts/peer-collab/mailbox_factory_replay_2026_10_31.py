#!/usr/bin/env python3
"""Exact original factory-replay control on the supervised PostgreSQL owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::factory_replay::factories_reconcile_original_data_before_any_new_selection_or_callback"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_factory_replay":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_factory_replay"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_factory_replay"]
    raise SystemExit(owner.main())
