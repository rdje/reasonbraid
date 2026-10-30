#!/usr/bin/env python3
"""Require exact private mailbox library controls in the owned PG bank.

The parent run_pg_tests runner owns PostgreSQL and this entire child process
group. This wrapper retains Cargo's native status separately from qualification:
an absent, ignored or skipped case must not turn a zero-test Cargo success green.
"""

from __future__ import annotations

import argparse
from collections.abc import Iterable
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from project_env import ROOT, local_directory, project_environment, toolchain_directory

CASE = "messages::send::tests::caller_composes_reply_quota_and_ack_before_commit"
WITNESS = "send composition witness:"
CONTROLS = {
    "private_release": (
        "mailbox::pending::tests::only_original_private_operation_can_release",
        "mailbox private release witness:",
    ),
    "send": (CASE, WITNESS),
    "admission": (
        "mailbox::reservation::tests::admission_creates_root_and_logical_identity_atomically",
        "mailbox admission witness:",
    ),
    "reservation": (
        "mailbox::reservation::tests::finite_reservation_counts_holds_and_serializes_contenders",
        "mailbox reservation witness:",
    ),
}


def cargo_command(control: str = "send") -> list[str]:
    case, _ = CONTROLS[control]
    return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib", "--",
            "--nocapture", "--test-threads=1", "--exact", case, "--color", "never"]


def qualified(native_exit: int, lines: Iterable[str], control: str = "send") -> bool:
    case, witness = CONTROLS[control]
    case_seen = witness_seen = summary_seen = False
    for line in lines:
        case_seen |= line.startswith(f"test {case} ...")
        witness_seen |= line.startswith(witness)
        summary_seen |= line.startswith("test result: ok. 1 passed; 0 failed; 0 ignored;")
    return native_exit == 0 and case_seen and witness_seen and summary_seen


def qualification_exit(native_exit: int, passed: bool) -> int:
    if native_exit < 0:
        return 128 - native_exit
    if native_exit > 0:
        return native_exit
    return 0 if passed else 1


def main(argv: list[str] | None = None) -> int:
    arguments = list(sys.argv[1:] if argv is None else argv)
    # The parent runner uses this terminal separator for its command label.
    # argparse with no positional arguments otherwise rejects even a sole --.
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--control", choices=CONTROLS, default="send")
    args = parser.parse_args(arguments[:-1] if arguments[-1:] == ["--"] else arguments)
    ambient = dict(os.environ)
    required = ("DATABASE_URL", "RB_TEST_CLUSTER", "RB_TEST_OWNER", "RB_TEST_DATABASE")
    if not all(ambient.get(name) for name in required):
        suite = {"send": "message_transactions", "reservation": "mailbox_reservations",
                 "admission": "mailbox_admissions",
                 "private_release": "mailbox_private_release"}[args.control]
        print(f"mailbox transaction control: use scripts/run_pg_tests.py {suite} for owned PostgreSQL", file=sys.stderr)
        return 2
    # These fields are routing hints, not ownership proof. The exact Rust case
    # validates the shared disposable-cluster receipt before any database write.
    env = project_environment(ROOT, ambient, toolchain_directory(ROOT, ambient))
    directory = Path(tempfile.mkdtemp(prefix="run-", dir=local_directory(ROOT, "target/mailbox-transaction-controls")))
    log = directory / "cargo.log"
    command = cargo_command(args.control)
    with log.open("w") as output:
        result = subprocess.run(command, cwd=ROOT, env=env, stdout=output, stderr=subprocess.STDOUT)
    with log.open(errors="replace") as output:
        passed = qualified(result.returncode, output, args.control)
    code = qualification_exit(result.returncode, passed)
    (directory / "result.json").write_text(json.dumps({
        "command": command, "control": args.control, "native_exit": result.returncode,
        "qualified": passed, "result_exit": code,
    }, indent=2) + "\n")
    with log.open(errors="replace") as output:
        shutil.copyfileobj(output, sys.stdout)
    print(f"mailbox transaction control: native_exit={result.returncode} qualified={passed}; evidence {directory.relative_to(ROOT)}")
    if not passed and result.returncode == 0:
        print("mailbox transaction control: Cargo succeeded but the exact case, completion witness or one-passed summary is absent", file=sys.stderr)
    return code


if __name__ == "__main__":
    raise SystemExit(main())
