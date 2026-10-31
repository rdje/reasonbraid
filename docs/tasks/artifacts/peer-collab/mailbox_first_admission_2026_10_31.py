#!/usr/bin/env python3
"""Exact original first-admission control through the supervised PG owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::first_admission::first_candidate_uses_original_transaction_and_rolls_back_after_waits"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_first_admission":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_first_admission"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_first_admission"]
    raise SystemExit(owner.main())
