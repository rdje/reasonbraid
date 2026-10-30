#!/usr/bin/env python3
"""Require the private send/ACK library control to execute in the owned PG bank.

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


def cargo_command() -> list[str]:
    return ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--lib", "--",
            "--nocapture", "--test-threads=1", "--exact", CASE, "--color", "never"]


def qualified(native_exit: int, lines: Iterable[str]) -> bool:
    case_seen = witness_seen = summary_seen = False
    for line in lines:
        case_seen |= line.startswith(f"test {CASE} ...")
        witness_seen |= line.startswith(WITNESS)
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
    argparse.ArgumentParser(description=__doc__).parse_args([] if arguments == ["--"] else arguments)
    ambient = dict(os.environ)
    required = ("DATABASE_URL", "RB_TEST_CLUSTER", "RB_TEST_OWNER", "RB_TEST_DATABASE")
    if not all(ambient.get(name) for name in required):
        print("mailbox transaction control: use scripts/run_pg_tests.py message_transactions for owned PostgreSQL", file=sys.stderr)
        return 2
    # These fields are routing hints, not ownership proof. The exact Rust case
    # validates the shared disposable-cluster receipt before any database write.
    env = project_environment(ROOT, ambient, toolchain_directory(ROOT, ambient))
    directory = Path(tempfile.mkdtemp(prefix="run-", dir=local_directory(ROOT, "target/mailbox-transaction-controls")))
    log = directory / "cargo.log"
    command = cargo_command()
    with log.open("w") as output:
        result = subprocess.run(command, cwd=ROOT, env=env, stdout=output, stderr=subprocess.STDOUT)
    with log.open(errors="replace") as output:
        passed = qualified(result.returncode, output)
    code = qualification_exit(result.returncode, passed)
    (directory / "result.json").write_text(json.dumps({
        "command": command, "native_exit": result.returncode,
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
