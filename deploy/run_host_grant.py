#!/usr/bin/env python3
"""Run a trusted local workload under an exact coordinator grant."""

import argparse
import json
import os
import sqlite3
import subprocess
import sys
import time
from uuid import uuid4

from coordinate_host import (ROOT, STATE_DIRECTORY, change_grant, check_start, identifier, managed_launch,
                             native_boot_session, native_memory, pin_queue_identity, queue_database)
from harness_owned_child import available, exited_unreaped, kill_and_reap
from project_env import STORES, local_directory, python_cache_directory


def clear_claim(db, grant_id, claim_id):
    if db is None or db.execute("DELETE FROM managed_launch WHERE grant_id = ? AND claim_id = ?",
                                (grant_id, claim_id)).rowcount != 1:
        raise ValueError("The trusted launch claim is no longer current.")


def run(state_dir, grant_id, command, read_memory, read_boot, ticks, clock):
    with pin_queue_identity() as check_identity:
        return run_pinned(state_dir, grant_id, command, read_memory, read_boot, ticks, clock, check_identity)


def run_pinned(state_dir, grant_id, command, read_memory, read_boot, ticks, clock, check_identity):
    available()
    names = ("TMPDIR", "TMP", "TEMP", "XDG_CACHE_HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_STATE_HOME")
    env = dict(os.environ)
    env.update({name: str(local_directory(ROOT, STORES[name])) for name in names})
    env.update(PYTHONDONTWRITEBYTECODE="1", PYTHONPYCACHEPREFIX=str(python_cache_directory(ROOT)))
    claim_id = str(uuid4())
    with queue_database(state_dir, change=True, check_identity=check_identity) as db:
        gate = check_start(db, grant_id, int(clock()), read_memory, read_boot, ticks, clock)
        if gate["decision"] != "ready":
            return gate
        db.execute("INSERT INTO managed_launch (grant_id, claim_id, claimed_at) VALUES (?, ?, ?)",
                   (grant_id, claim_id, gate["pressure"]["memory"]["sampled_at"]))

    child = None
    recorded = False
    expired = False
    try:
        with queue_database(state_dir, change=True, check_identity=check_identity) as db:
            claim = managed_launch(db, grant_id)
            if claim is None or claim["claim_id"] != claim_id:
                raise ValueError("The trusted launch claim changed before execution.")
            gate = check_start(db, grant_id, int(clock()), read_memory, read_boot, ticks, clock, claim_id=claim_id)
            if gate["decision"] != "ready":
                clear_claim(db, grant_id, claim_id)
                return gate
            expected_end = gate["request"]["expected_end"]
            observed_at = max(clock(), gate["pressure"]["memory"]["sampled_at"], gate["request"]["granted_at"])
            if observed_at >= expected_end:
                clear_claim(db, grant_id, claim_id)
                return {**gate, "decision": "held", "reason": "overdue"}
            deadline = time.monotonic() + (expected_end - observed_at)
            try:
                child = subprocess.Popen(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL, stdout=sys.stderr,
                                         start_new_session=True)
            except OSError as error:
                clear_claim(db, grant_id, claim_id)
                return {"decision": "held", "reason": "spawn_failed", "grant_id": grant_id, "errno": error.errno}
            started = change_grant(db, "start", grant_id, int(clock()))["request"]
            db.execute("UPDATE managed_launch SET observed_pid = ? WHERE grant_id = ? AND claim_id = ?",
                       (child.pid, grant_id, claim_id))
        recorded = True
        while not exited_unreaped(child):
            remaining = min(deadline - time.monotonic(), expected_end - clock())
            if remaining <= 0:
                expired = True
                break
            time.sleep(min(0.05, remaining))
    finally:
        if child is not None:
            kill_and_reap(child, grace=0 if expired else 0.2)
            if recorded:
                with queue_database(state_dir, change=True, check_identity=check_identity) as db:
                    clear_claim(db, grant_id, claim_id)
    result = {"decision": "completed", "grant_id": grant_id, "request": started, "exit_code": child.returncode}
    if expired:
        result.update(decision="stopped", reason="window_elapsed")
    return result


def main(argv=None, *, read_memory=native_memory, read_boot=native_boot_session, ticks=time.monotonic_ns, clock=time.time):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", default=STATE_DIRECTORY, help="private coordinator directory relative to the checkout")
    parser.add_argument("grant_id", type=identifier)
    parser.add_argument("command", nargs=argparse.REMAINDER, help="trusted command and its arguments after --")
    args = parser.parse_args(argv)
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("provide a trusted command after --")
    os.umask(0o077)
    try:
        result = run(args.state_dir, args.grant_id, command, read_memory, read_boot, ticks, clock)
    except KeyboardInterrupt:
        return 130
    except (OSError, ValueError, RuntimeError, sqlite3.Error) as error:
        parser.error(str(error))
    print(json.dumps(result, sort_keys=True))
    exit_code = result.get("exit_code", 0)
    return exit_code if exit_code >= 0 else 128 - exit_code


if __name__ == "__main__":
    sys.exit(main())
