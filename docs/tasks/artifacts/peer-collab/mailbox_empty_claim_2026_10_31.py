#!/usr/bin/env python3
"""Exact private empty-claim control through the supervised PG owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::empty_claim::once_empty_requires_current_h_after_actual_request_wait"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_empty_claim":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_empty_claim"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_empty_claim"]
    raise SystemExit(owner.main())
