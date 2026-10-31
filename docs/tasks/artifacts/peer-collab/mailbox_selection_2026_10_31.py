#!/usr/bin/env python3
"""Exact bounded original-selection control through the supervised PG owner."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import run_pg_tests as owner

CONTROL = "node_channel::mailbox_caller::guarded::tests::selection::bounded_selection_retains_original_callback_only_across_confirmed_probes"
CONTROLS = {
    "mailbox_selection": CONTROL,
    "mailbox_selection_first": "node_channel::mailbox_caller::guarded::tests::first_admission::first_candidate_uses_original_transaction_and_rolls_back_after_waits",
    "mailbox_selection_empty": "node_channel::mailbox_caller::guarded::tests::empty_claim::once_empty_requires_current_h_after_actual_request_wait",
    "mailbox_selection_scan": "node_channel::mailbox_caller::guarded::tests::scan_position::scan_position_is_guarded_restorable_and_portable_after_real_wait",
}
original_command = owner.cargo_command


def command(suite):
    if suite in CONTROLS:
        return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib",
                CONTROLS[suite], "--", "--exact", "--nocapture", "--test-threads=1"]
    return original_command(suite)


if __name__ == "__main__":
    for name in CONTROLS:
        owner.SUITES[name] = ("reasonbraid-server", None)
    owner.cargo_command = command
    sys.argv = [sys.argv[0], *(sys.argv[1:] or ["mailbox_selection"])]
    raise SystemExit(owner.main())
