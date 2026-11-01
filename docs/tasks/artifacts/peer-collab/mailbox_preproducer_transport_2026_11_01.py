#!/usr/bin/env python3
"""Exact private pre-producer transport control on the supervised PostgreSQL owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::prepared_start::private_start_check_is_strict_scoped_body_free_and_not_publicly_mounted"
original_command = owner.cargo_command


def command(suite):
    if suite == "mailbox_preproducer_transport":
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROL, "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    owner.SUITES["mailbox_preproducer_transport"] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], "mailbox_preproducer_transport"]
    raise SystemExit(owner.main())
