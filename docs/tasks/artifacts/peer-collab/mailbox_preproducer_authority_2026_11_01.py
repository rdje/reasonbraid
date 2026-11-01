#!/usr/bin/env python3
"""Exact pre-producer current authority control on the supervised PostgreSQL owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::preproducer::current_preproducer_check_requires_both_own_actions_after_original_waits"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_preproducer_authority":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_preproducer_authority"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_preproducer_authority"]
    raise SystemExit(owner.main())
