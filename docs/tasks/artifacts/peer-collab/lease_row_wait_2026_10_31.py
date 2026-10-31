#!/usr/bin/env python3
"""One exact lease-row control using the unchanged supervised PostgreSQL owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "lease_row_wait::live_verification_samples_time_after_actual_lease_row_wait"
original_command = owner.cargo_command


def command(suite):
    if suite == "lease_row_wait":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--test",
                "node_channel", CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["lease_row_wait"] = ("reasonbraid-server", "node_channel")
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "lease_row_wait"]
    raise SystemExit(owner.main())
