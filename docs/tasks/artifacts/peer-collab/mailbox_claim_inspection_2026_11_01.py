#!/usr/bin/env python3
"""Exact historical claim selector control on the supervised PostgreSQL owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::claim_inspection::historical_claim_selector_preserves_empty_and_original_epoch_without_admission"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_claim_inspection":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_claim_inspection"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_claim_inspection"]
    raise SystemExit(owner.main())
