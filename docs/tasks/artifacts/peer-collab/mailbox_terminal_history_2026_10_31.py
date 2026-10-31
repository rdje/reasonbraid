#!/usr/bin/env python3
"""Exact terminal original-offer history control on the supervised PG owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::terminal_history::terminal_original_offer_requires_complete_history_and_fresh_h_after_child_wait"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_terminal_history":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_terminal_history"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_terminal_history"]
    raise SystemExit(owner.main())
