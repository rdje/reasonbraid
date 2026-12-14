#!/usr/bin/env python3
"""Run a trusted local workload under an exact coordinator grant."""

import argparse
import json
import os
from queue import Empty, SimpleQueue
import sqlite3
import subprocess
import sys
from threading import Event, Thread
import time
from uuid import uuid4

from coordinate_host import (PRESSURE_POLL_SECONDS, ROOT, STATE_DIRECTORY, UNSAFE_PRESSURE, change_grant,
                             check_start, clear_claim, describe_pressure, identifier, last_pressure, managed_launch,
                             native_boot_session, native_memory, pin_queue_identity, queue_database,
                             pending_launch_cleanup, record_completed_launch, requires_managed_custody,
                             sample_host_memory, supports_launch_cleanup)
from harness_owned_child import available, exited_unreaped, kill_and_reap
from project_env import STORES, local_directory, python_cache_directory


SUSTAINED_PRESSURE_SECONDS = PRESSURE_POLL_SECONDS * 2
PRESSURE_STOP_GRACE_SECONDS = 3


def sustained_pressure(db, grant_id, claim_id, pid, read_memory, read_boot, ticks, clock):
    claim = managed_launch(db, grant_id)
    if claim is None or claim["claim_id"] != claim_id or claim["observed_pid"] != pid:
        raise ValueError("The trusted launch claim changed during pressure observation.")
    recorded = last_pressure(db, read_boot, ticks, clock)
    if not recorded["fresh"]:
        return None
    observation = recorded["observation"]
    if observation["state"] not in UNSAFE_PRESSURE or observation["unsafe_seconds"] < SUSTAINED_PRESSURE_SECONDS:
        return None
    now = int(clock())
    memory = sample_host_memory(read_memory, now, clock)
    live = describe_pressure(db, observation["max_used_percent"], now, memory)
    if live["state"] not in UNSAFE_PRESSURE:
        return None
    return {"monitor": {key: observation[key] for key in ("state", "observed_at", "unsafe_seconds")},
            "state": live["state"], "memory": memory}


def watch_pressure(read_pressure, stopped, observations):
    last_error = None
    while not stopped.is_set():
        try:
            observation = read_pressure()
        except (OSError, RuntimeError, ValueError, sqlite3.Error, subprocess.SubprocessError) as error:
            message = str(error)
            if message != last_error:
                print(f"Host pressure observation unavailable: {message}", file=sys.stderr)
            last_error = message
        else:
            last_error = None
            if observation is not None:
                observations.put(observation)
                return
        stopped.wait(PRESSURE_POLL_SECONDS)


def run(state_dir, grant_id, command, read_memory, read_boot, ticks, clock):
    with pin_queue_identity() as (check_identity, store_scope):
        return run_pinned(state_dir, grant_id, command, read_memory, read_boot, ticks, clock,
                          check_identity, store_scope)


def run_pinned(state_dir, grant_id, command, read_memory, read_boot, ticks, clock, check_identity, store_scope):
    available()
    names = ("TMPDIR", "TMP", "TEMP", "XDG_CACHE_HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_STATE_HOME")
    env = dict(os.environ)
    env.update({name: str(local_directory(ROOT, STORES[name])) for name in names})
    env.update(PYTHONDONTWRITEBYTECODE="1", PYTHONPYCACHEPREFIX=str(python_cache_directory(ROOT)))
    claim_id = str(uuid4())
    with queue_database(state_dir, change=True, check_identity=check_identity) as db:
        gate = check_start(db, grant_id, int(clock()), read_memory, read_boot, ticks, clock, trusted_launcher=True)
        if gate["decision"] != "ready":
            return gate
        try:
            boot = read_boot()
        except (OSError, ValueError):
            boot = None
        db.execute("INSERT INTO managed_launch (grant_id, claim_id, claimed_at) VALUES (?, ?, ?)",
                   (grant_id, claim_id, gate["pressure"]["memory"]["sampled_at"]))
        db.execute("INSERT INTO launch_recovery (grant_id, claim_id, boot_session, store_scope, launcher_pid) "
                   "VALUES (?, ?, ?, ?, ?)", (grant_id, claim_id, boot, store_scope(), os.getpid()))

    child = None
    recorded = False
    expired = False
    pressure_stop = None
    observer = None
    departure = None
    cleanup_pending = False
    try:
        with queue_database(state_dir, change=True, check_identity=check_identity) as db:
            claim = managed_launch(db, grant_id)
            if claim is None or claim["claim_id"] != claim_id:
                raise ValueError("The trusted launch claim changed before execution.")
            gate = check_start(db, grant_id, int(clock()), read_memory, read_boot, ticks, clock,
                               claim_id=claim_id, trusted_launcher=True)
            if gate["decision"] != "ready":
                clear_claim(db, grant_id, claim_id)
                return gate
            expected_end = gate["request"]["expected_end"]
            observed_at = max(clock(), gate["pressure"]["memory"]["sampled_at"], gate["request"]["granted_at"])
            if observed_at >= expected_end:
                clear_claim(db, grant_id, claim_id)
                return {**gate, "decision": "held", "reason": "overdue"}
            deadline = time.monotonic() + (expected_end - observed_at)
            window = {
                "expected_end": expected_end,
                "monotonic_deadline": deadline,
                "pausable": gate["request"]["pausable"],
            }
            if supports_launch_cleanup(db):
                window["cleanup"] = {"state_dir": state_dir, "grant_id": grant_id, "claim_id": claim_id}
            env["REASONBRAID_MANAGED_HOST_WINDOW"] = json.dumps(window)
            try:
                child = subprocess.Popen(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL, stdout=sys.stderr,
                                         start_new_session=True)
            except OSError as error:
                clear_claim(db, grant_id, claim_id)
                return {"decision": "held", "reason": "spawn_failed", "grant_id": grant_id, "errno": error.errno}
            started = change_grant(db, "start", grant_id, int(clock()), claim_id=claim_id)["request"]
            db.execute("UPDATE managed_launch SET observed_pid = ? WHERE grant_id = ? AND claim_id = ?",
                       (child.pid, grant_id, claim_id))
        recorded = True
        if started["pausable"]:
            def read_pressure():
                with queue_database(state_dir, change=False, check_identity=check_identity) as db:
                    return sustained_pressure(db, grant_id, claim_id, child.pid, read_memory, read_boot, ticks, clock)

            stopped = Event()
            observations = SimpleQueue()
            worker = Thread(target=watch_pressure, args=(read_pressure, stopped, observations))
            try:
                worker.start()
            except RuntimeError as error:
                print(f"Host pressure observer could not start: {error}", file=sys.stderr)
            else:
                observer = worker
        while not exited_unreaped(child):
            remaining = min(deadline - time.monotonic(), expected_end - clock())
            if remaining <= 0:
                expired = True
                break
            if observer is not None:
                try:
                    pressure = observations.get_nowait()
                except Empty:
                    pass
                else:
                    if not exited_unreaped(child):
                        pressure_stop = pressure
                    break
            time.sleep(min(0.05, remaining))
    finally:
        if observer is not None:
            stopped.set()
        try:
            if child is not None:
                grace = 0 if expired else 0.2
                if pressure_stop is not None:
                    remaining = min(deadline - time.monotonic(), expected_end - clock())
                    grace = max(0, min(remaining, PRESSURE_STOP_GRACE_SECONDS))
                kill_and_reap(child, grace=grace)
        finally:
            if observer is not None:
                observer.join()
        if recorded:
            with queue_database(state_dir, change=True, check_identity=check_identity) as db:
                cleanup_pending = pending_launch_cleanup(db, claim_id) > 0
                if not cleanup_pending and requires_managed_custody(started["admission"]):
                    departure = record_completed_launch(
                        db, grant_id, claim_id, child.pid, child.returncode, store_scope, clock)
                elif not cleanup_pending:
                    clear_claim(db, grant_id, claim_id)
    result = {"decision": "completed", "grant_id": grant_id, "request": started, "exit_code": child.returncode}
    if cleanup_pending:
        return {**result, "decision": "held", "reason": "cleanup_unconfirmed"}
    if requires_managed_custody(started["admission"]):
        if departure is None:
            return {**result, "decision": "held", "reason": "workload_group_unconfirmed"}
        result["departure"] = departure
    if expired:
        result.update(decision="stopped", reason="window_elapsed")
    elif pressure_stop is not None:
        result.update(decision="stopped", reason="sustained_pressure", pressure=pressure_stop)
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
