#!/usr/bin/env python3
"""Check durable host queue admission without running peer jobs."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager, redirect_stdout
from datetime import datetime, timezone
from io import StringIO
import json
import os
from pathlib import Path
from queue import Queue
import select
import shutil
import signal
import sqlite3
import subprocess
import sys
from tempfile import mkdtemp
from threading import Event
import time
from types import SimpleNamespace
from unittest.mock import patch
from uuid import uuid4

import coordinate_host as coordinator
import run_host_grant as launcher
from coordinate_host import (DATABASE, PRESSURE_SCHEMA_VERSION, PROTECTED_TURN_SCHEMA_VERSION, ROOT, SCHEMA_VERSION,
                             SHARED_GRANTS_SCHEMA_VERSION, grant as grant_request)
from guard_startup_diagnostic import Memory
from project_env import local_directory


WORKER = """
import sys
from coordinate_host import main
from guard_startup_diagnostic import Memory

directory, now, available, pressure, boot, tick = sys.argv[1:7]
memory_reads = 0
def memory():
    global memory_reads
    memory_reads += 1
    if available == 'missing' or (available == 'second_missing' and memory_reads > 1):
        raise RuntimeError('fixture memory is unavailable')
    return Memory(1000, 300 if available == 'second_missing' else int(available), 'fixture', pressure_level=int(pressure))

def boot_session():
    if boot == 'missing':
        raise ValueError('fixture boot session is unavailable')
    return boot

inputs = dict(read_memory=memory, clock=lambda: int(now), read_boot=boot_session, ticks=lambda: int(tick))
if sys.argv[7] == 'fixture-launch':
    from run_host_grant import main as launch
    raise SystemExit(launch(['--state-dir', directory, *sys.argv[8:]], **inputs))
raise SystemExit(main(sys.argv[7:], state_directory=directory, **inputs))
"""

MONITOR = """
from pathlib import Path
import sys
from coordinate_host import main
from guard_startup_diagnostic import Memory

directory, sample, *arguments = sys.argv[1:]
def read_memory():
    return Memory(1000, int(Path(sample).read_text()), 'fixture')

raise SystemExit(main(arguments, state_directory=directory, read_memory=read_memory,
                      read_boot=lambda: 'monitor fixture boot'))
"""


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def probe_prestart(run, database, grant, now):
    def check(elapsed=0, **reading):
        return run("check-start", grant, now=now + elapsed, **reading)

    require(run("check-start", str(uuid4()), now=now)["reason"] == "grant_missing"
            and check()["reason"] == "monitor_missing", "The start check accepted missing grant or pressure evidence")
    run("pressure", "--record", now=now)
    before = database.read_bytes()
    capped = check(1, available=150)
    require(capped["decision"] == "ready" and capped["pressure"]["max_used_percent"] == 86
            and capped["pressure"]["projected_used_bytes"] == 860
            and check(1, available=149)["reason"] == "insufficient_headroom",
            "The exact held grant used more than the monitor's tighter cap")
    require(check(1, boot="next")["reason"] == "monitor_stale"
            and check(16)["reason"] == "monitor_stale", "A stale or prior-boot monitor observation admitted a start")
    require(check(1, pressure=2)["reason"] == "native_pressure"
            and check(1, available="missing")["reason"] == "memory_unavailable"
            and check(1, available=119)["reason"] == "ceiling_exceeded",
            "Fresh unsafe or unavailable memory permitted the start")
    require(database.read_bytes() == before, "A pre-start decision modified the held grant or its pressure record")

    run("pressure", "--record", "--max-used-percent", "88", now=now + 17)
    exact = check(18, available=130)
    require(exact["decision"] == "ready" and exact["pressure"]["projected_used_bytes"] == 880
            and check(18, available=129)["reason"] == "insufficient_headroom",
            "The pre-start check changed the exact 88% comparison or counted the grant twice")
    run("pressure", "--record", now=now + 19, pressure=2)
    require(check(20)["reason"] == "monitor_unsafe", "A prior observed pressure event was ignored")
    run("pressure", "--record", now=now + 21, available="missing")
    require(check(22)["reason"] == "monitor_unsafe", "Missing retained memory was accepted as current evidence")
    require(run("check-start", grant, now=exact["request"]["expected_end"])["reason"] == "overdue",
            "The check admitted an expired grant")
    result = run("start", grant, now=now + 23)
    require(result["request"]["state"] == "started" and check(24)["reason"] == "started",
            "The check changed the ability to record an observed start")


def probe_pressure_retention(run, database, now):
    holders = run("status", now=now)["holders"]
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("DROP TABLE grant_check_ins")
        db.execute("DROP TABLE launch_recovery")
        db.execute("DROP TABLE managed_launch")
        db.execute("DROP TABLE protected_turn")
        db.execute("DROP TABLE pressure_observation")
        db.execute(f"PRAGMA user_version = {SHARED_GRANTS_SCHEMA_VERSION}")
    require(run("pressure", "--last", now=now).get("observation") is None,
            "An older queue claimed to have retained observations")
    with closing(sqlite3.connect(database)) as db:
        require(db.execute("PRAGMA user_version").fetchone()[0] == SHARED_GRANTS_SCHEMA_VERSION,
                "A cached pressure read changed the older shared-grant schema")
    breach = run("pressure", "--record", now=now, available=119)
    require(breach["state"] == "ceiling_exceeded" and breach["unsafe_seconds"] == 0
            and breach["holders"] == holders, "The first pressure sample changed an active grant")
    with closing(sqlite3.connect(database)) as db:
        require(db.execute("PRAGMA user_version").fetchone()[0] == SCHEMA_VERSION,
                "Recording pressure did not migrate the shared-grant schema")
    warning = run("pressure", "--record", now=now + 5, pressure=2)
    require(warning["unsafe_seconds"] == 5 and warning["state"] == "native_pressure",
            "A new process or different unsafe state lost ongoing pressure")
    recent = run("pressure", "--last", now=now + 6, available="missing")
    require(recent["fresh"] and recent["observation"]["unsafe_seconds"] == 5,
            "A retained read required another memory sample or fabricated continuity")
    before = database.read_bytes()
    for provenance in ({"now": now + 21}, {"now": now + 6, "boot": "next"},
                       {"now": now + 6, "boot": "missing"}, {"now": now + 4},
                       {"now": now + 6, "tick": (now + 4) * 10**9}):
        stale = run("pressure", "--last", **provenance)
        require(not stale["fresh"] and stale["observation"] == recent["observation"],
                "A gap, different boot or clock rollback treated old pressure as current")
    require(database.read_bytes() == before, "Inspecting retained evidence rewrote the coordinator queue")
    for moment, reading in ((now + 21, {"available": 119}), (now + 22, {"available": 119, "boot": "next"}),
                            (now + 24, {"available": 119})):
        observed = run("pressure", "--record", now=moment, **reading)
        require(observed["unsafe_seconds"] == 0, "A different boot or sample gap continued a prior pressure episode")
    missing = run("pressure", "--record", now=now + 25, available="missing")
    resumed = run("pressure", "--record", now=now + 26, pressure=2)
    cleared = run("pressure", "--record", now=now + 27)
    require(missing["state"] == "memory_unavailable" and missing["unsafe_seconds"] is None
            and resumed["unsafe_seconds"] == 0 and cleared["unsafe_seconds"] is None
            and run("status", now=now + 27)["holders"] == holders,
            "A missing or normal reading continued pressure or changed an active grant")


def probe_pressure_monitor(work):
    state, retired = work / "monitor-queue", work / "retained-queue"
    state.mkdir(mode=0o700)
    sample = work / "monitor-memory"
    sample.write_text("300")
    environment = dict(os.environ, PYTHONPATH=str(ROOT / "deploy"))

    def command(directory, *arguments):
        return [sys.executable, "-B", "-c", MONITOR, directory.relative_to(ROOT).as_posix(),
                sample.relative_to(ROOT).as_posix(), *arguments]

    def run(directory, *arguments, code=0):
        result = subprocess.run(command(directory, *arguments), cwd=ROOT, env=environment,
                                capture_output=True, text=True, timeout=8)
        require(result.returncode == code, result.stderr or result.stdout)
        return json.loads(result.stdout) if code == 0 else result.stderr

    def start_monitor(directory):
        return subprocess.Popen(command(directory, "pressure", "--watch"), cwd=ROOT, env=environment,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)

    def next_state(child):
        readable, _, _ = select.select([child.stdout], [], [], 12)
        require(bool(readable), "The pressure monitor did not publish its next transition")
        return json.loads(child.stdout.readline())

    child = start_monitor(state)
    try:
        initial = next_state(child)
        require(initial["state"] == "within_budget" and initial["holders"] == [],
                "A fresh monitor required a queued request before sampling")
        for mode in ("--watch", "--record"):
            require("pressure writer already owns" in run(state, "pressure", mode, code=2),
                    "Another pressure writer acquired a running monitor's store")
        request = str(uuid4())
        run(state, "submit", request, "--role", f"rol_{uuid4()}", "--duration-seconds", "60", "--peak-bytes", "20")
        held = run(state, "grant")["request"]
        replacement = sample.with_suffix(".pending")
        replacement.write_text("119")
        replacement.replace(sample)
        alarm = next_state(child)
        retained = run(state, "pressure", "--last")
        require(alarm["state"] == "ceiling_exceeded" and retained["fresh"]
                and retained["observation"]["holders"] == alarm["holders"]
                and [row["grant_id"] for row in alarm["holders"]] == [held["grant_id"]],
                "The recurring monitor failed to retain the measured breach with the current holder")
        state.rename(retired)
        state.mkdir(mode=0o700)
        _, error = child.communicate(timeout=12)
        require(child.returncode == 2 and "pressure writer's directory" in error and not any(state.iterdir()),
                "The monitor continued into a replacement coordinator directory")
    finally:
        if child.poll() is None:
            child.kill()
            child.communicate(timeout=5)

    child = start_monitor(retired)
    try:
        require(next_state(child)["state"] == "ceiling_exceeded", "The surviving store did not permit a fresh monitor")
        child.send_signal(signal.SIGINT)
        child.communicate(timeout=8)
        require(child.returncode == 130 and run(retired, "pressure", "--record")["state"] == "ceiling_exceeded",
                "The stopped monitor kept the writer lock or lost the known observation")
    finally:
        if child.poll() is None:
            child.kill()
            child.communicate(timeout=5)


def probe_peer_fairness(run, now):
    first, second, third = (f"rol_{uuid4()}" for _ in range(3))
    jobs = [(str(uuid4()), role) for role in (first, first, first, second, second, third)]
    for request, role in jobs:
        run("submit", request, "--role", role, "--duration-seconds", "60", "--peak-bytes", "10", "--shared", now=now)

    # Keep one timestamp so grant count resolves ties even during a burst.
    expected_order = (0, 3, 5, 1, 4, 2)
    grants = [run("grant", now=now + 1)["request"] for _ in jobs]
    require([entry["request_id"] for entry in grants] == [jobs[i][0] for i in expected_order],
            "An earlier backlog bypassed another eligible peer or broke the same-peer queue order")
    snapshot = run("status", now=now + 1)
    granted_ids = {entry["grant_id"] for entry in grants}
    held_ids = {entry["grant_id"] for entry in snapshot["holders"]}
    require(not snapshot["queue"] and granted_ids == held_ids,
            "Fairness restricted compatible overlap or lost an exact reservation")
    for grant in grants:
        run("release", grant["grant_id"], now=now + 2)


def probe_infeasible_peaks(run, now):
    first, second, third = (f"rol_{uuid4()}" for _ in range(3))
    impossible, above_ceiling, first_viable, second_viable = (str(uuid4()) for _ in range(4))
    jobs = ((impossible, first, 880, ()), (above_ceiling, third, 881, ()),
            (first_viable, first, 30, ("--shared",)), (second_viable, second, 20, ("--shared",)))
    for request, peer, peak, options in jobs:
        run("submit", request, "--role", peer, "--duration-seconds", "60", "--peak-bytes", str(peak), *options, now=now)
    unavailable = run("grant", now=now, available="missing")
    require(unavailable["decision"] == "memory_unavailable" and "infeasible" not in unavailable,
            "The coordinator classified absolute capacity without a memory sample")

    expected_refusals = {"max_peak_bytes": 860, "requests": [
        {"request_id": impossible, "role": first, "peak_bytes": 880},
        {"request_id": above_ceiling, "role": third, "peak_bytes": 881},
    ]}
    feasible = [run("grant", now=now + 1), run("grant", now=now + 2)]
    require(all(report["infeasible"] == expected_refusals and report["decision"] == "granted" for report in feasible)
            and [report["request"]["request_id"] for report in feasible] == [first_viable, second_viable],
            "An impossible request blocked viable work for the same or another peer")
    blocked = run("grant", now=now + 3)
    require(blocked["decision"] == "peak_exceeds_budget" and blocked["infeasible"] == expected_refusals
            and [row["grant_id"] for row in blocked["holders"]] == [item["request"]["grant_id"] for item in feasible],
            "Absolute capacity refusal lost a reason or changed an already held grant")
    for report in feasible:
        run("release", report["request"]["grant_id"], now=now + 4)
    reconsidered = run("grant", "--max-used-percent", "88", now=now + 5, available=1000)
    require(reconsidered["request"]["request_id"] == impossible and reconsidered["decision"] == "granted"
            and reconsidered["memory"]["projected_used_bytes"] == 880
            and reconsidered["infeasible"] == {"max_peak_bytes": 880, "requests": [expected_refusals["requests"][1]]},
            "The current cap did not re-evaluate queued requests or protect its hard ceiling")
    still_queued = run("status", "--request", above_ceiling, now=now + 6)["request"]
    require(still_queued["state"] == "ready" and still_queued["grant_id"] is None,
            "Absolute capacity refusal cancelled or granted a queued job")
    run("release", reconsidered["request"]["grant_id"], now=now + 7)
    run("cancel", above_ceiling, now=now + 7)


def probe_reservation_wait(run, submission, now):
    holders = []
    for peak, duration in ((45, 5), (30, 20), (20, 40)):
        run(*submission(str(uuid4()), peak, duration), "--shared", now=now)
        granted = run("grant", now=now)
        require(granted["decision"] == "granted", "The wait fixture could not establish its reservations")
        holders.append(granted["request"])
    grant_ids = [row["grant_id"] for row in holders]
    waiting, later = str(uuid4()), str(uuid4())
    run(*submission(waiting, 120), "--shared", now=now + 1)
    run(*submission(later, 10), "--shared", now=now + 2)

    result = run("grant", now=now + 2)
    fields = ("grant_id", "role", "peak_bytes", "expected_end")
    reservations = [dict(((key, row[key]) for key in fields), overdue=False) for row in holders]
    require(result["decision"] == "insufficient_headroom" and result["request"]["request_id"] == waiting
            and result["wait"] == {
                "reason": "reserved_capacity", "minimum_release_bytes": 55,
                "reservations": reservations,
                "forecast": {"at": now + 20, "release_grant_ids": grant_ids[:2]},
            }, "A reservation wait lost exact holders or reported the wrong release threshold")
    measured = run("grant", now=now + 3, available=250)["wait"]
    require(measured["reason"] == "measured_memory" and measured["minimum_release_bytes"] is None
            and measured["forecast"] is None and measured["reservations"] == result["wait"]["reservations"],
            "Held reservations obscured the measured memory shortfall")
    overdue = run("grant", now=now + 5)
    require(overdue["decision"] == "insufficient_headroom" and overdue["wait"]["forecast"] is None
            and [row["overdue"] for row in overdue["wait"]["reservations"]] == [True, False, False],
            "A needed overdue release produced an optimistic forecast or freed its reservation")
    later_forecast = run("grant", now=now + 6, available=305)["wait"]
    require(later_forecast["minimum_release_bytes"] == 50
            and later_forecast["forecast"] == {"at": now + 40, "release_grant_ids": grant_ids[1:]},
            "A forecast that could leave an overdue reservation active used it or was discarded")
    run("release", grant_ids[0], now=now + 7)
    short = run("grant", now=now + 8)
    require(short["decision"] == "insufficient_headroom" and short["request"]["request_id"] == waiting
            and short["wait"]["minimum_release_bytes"] == 10,
            "A partial release bypassed a still-blocked waiting request")
    run("release", grant_ids[1], now=now + 9)
    freed = run("grant", now=now + 10)
    require(freed["decision"] == "granted" and freed["request"]["request_id"] == waiting and "wait" not in freed,
            "Releasing sufficient exact reservations did not let the next peer start early")
    run("release", freed["request"]["grant_id"], now=now + 11)
    run("release", grant_ids[2], now=now + 11)
    run("cancel", later, now=now + 11)


def probe_protected_turn(run, submission, database, now):
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("DROP TABLE grant_check_ins")
        db.execute("DROP TABLE launch_recovery")
        db.execute("DROP TABLE managed_launch")
        db.execute("DROP TABLE protected_turn")
        db.execute(f"PRAGMA user_version = {PRESSURE_SCHEMA_VERSION}")
    previous_store = database.read_bytes()
    require("protection" not in run("status", now=now) and database.read_bytes() == previous_store,
            "Read-only status migrated the previous schema or invented a protected turn")

    def submit_shared(peak, offset, earliest=None):
        request = str(uuid4())
        options = () if earliest is None else (
            "--earliest", datetime.fromtimestamp(now + earliest, tz=timezone.utc).isoformat())
        run(*submission(request, peak), "--shared", *options, now=now + offset)
        return request

    submit_shared(70, 0)
    holder = run("grant", now=now)["request"]["grant_id"]
    older = submit_shared(10, 1, earliest=5)
    waiting = submit_shared(100, 2, earliest=2)
    protection = {"request_id": waiting, "protected_since": now + 3}
    held = run("grant", now=now + 3)
    require(held["decision"] == "insufficient_headroom" and held["protection"] == protection
            and run("status", now=now + 4)["protection"] == protection,
            "The previous store could not retain an exact feasible wait across CLI processes")
    rolled_back = run("grant", now=now + 1)
    require(rolled_back["decision"] == "waiting_for_earliest" and rolled_back["earliest_at"] == now + 2
            and rolled_back["protection"] == protection,
            "A clock rollback displaced the protected request or started it before eligibility")
    for offset, readings, decision in ((5, {}, "insufficient_headroom"), (6, {"available": "missing"}, "memory_unavailable"),
                                       (7, {"pressure": 2}, "memory_pressure")):
        blocked = run("grant", now=now + offset, **readings)
        require(blocked["decision"] == decision and blocked["request"]["request_id"] == waiting
                and blocked["protection"] == protection,
                "A newly eligible older request or unavailable capacity displaced the protected turn")

    run("release", holder, now=now + 8)
    admitted = run("grant", now=now + 9)
    require(admitted["decision"] == "granted" and admitted["request"]["request_id"] == waiting
            and "protection" not in run("status", now=now + 9),
            "Admission did not consume the exact protected turn after verified release")
    holder = admitted["request"]["grant_id"]
    next_peer = run("grant", now=now + 10)["request"]
    require(next_peer["request_id"] == older, "A fulfilled turn blocked the next compatible waiting peer")
    run("release", next_peer["grant_id"], now=now + 11)

    cancelled = submit_shared(70, 12)
    alternative = submit_shared(10, 13)
    require(run("grant", now=now + 14)["protection"]["request_id"] == cancelled,
            "The cancellation fixture could not establish the protected turn")
    run("cancel", cancelled, now=now + 15)
    require("protection" not in run("status", now=now + 15), "Cancellation left stale protection in the queue")
    granted = run("grant", now=now + 16)["request"]
    require(granted["request_id"] == alternative, "Cancelled protection blocked viable shared work")
    run("release", granted["grant_id"], now=now + 17)

    too_large = submit_shared(850, 18)
    next_small = submit_shared(10, 19)
    require(run("grant", now=now + 20, available=1000)["protection"]["request_id"] == too_large,
            "The capacity-change fixture could not establish a feasible wait at its original cap")
    stricter = run("grant", "--max-used-percent", "84", now=now + 21, available=1000)
    require(stricter["decision"] == "granted" and stricter["request"]["request_id"] == next_small
            and stricter["infeasible"]["requests"][0]["request_id"] == too_large
            and "protection" not in run("status", now=now + 21),
            "A confirmed absolute limit failed to free the protected turn for feasible work")
    run("release", stricter["request"]["grant_id"], now=now + 22)
    run("release", holder, now=now + 22)
    run("cancel", too_large, now=now + 22)


def probe_trusted_launch(run, command, submission, work, env, now):
    with closing(sqlite3.connect(work / DATABASE)) as db, db:
        db.execute("DROP TABLE grant_check_ins")
        db.execute("DROP TABLE launch_recovery")
        db.execute("DROP TABLE managed_launch")
        db.execute(f"PRAGMA user_version = {PROTECTED_TURN_SCHEMA_VERSION}")
    request = str(uuid4())
    run(*submission(request, 10), now=now)
    grant = run("grant", now=now)["request"]["grant_id"]
    started, stop = work / "trusted-started", work / "trusted-stop"
    recipe = """
from pathlib import Path
import os, sys, time
started = Path(sys.argv[1])
pending = started.with_suffix('.pending')
pending.write_text(str(os.getpid()))
pending.replace(started)
until = time.monotonic() + 15
while not Path(sys.argv[2]).exists():
    if time.monotonic() >= until:
        raise SystemExit(4)
    time.sleep(0.01)
"""
    launch = ["fixture-launch", grant, "--", sys.executable, "-B", "-c", recipe,
              started.relative_to(ROOT).as_posix(), stop.relative_to(ROOT).as_posix()]
    stale = run(*launch, now=now)
    require(stale["decision"] == "held" and stale["reason"] == "monitor_stale" and not started.exists(),
            "The trusted workload started with stale monitor evidence")
    run("pressure", "--record", now=now + 1)
    lost = run(*launch, now=now + 2, available="second_missing")
    require(lost["reason"] == "memory_unavailable" and not started.exists()
            and "managed_launch" not in run("status", "--request", request, now=now + 2),
            "The workload started after losing evidence between claim and launch, or kept a refused claim")
    failed = run("fixture-launch", grant, "--", str(work / "missing-program"), now=now + 3)
    require(failed["reason"] == "spawn_failed" and run("check-start", grant, now=now + 3)["decision"] == "ready",
            "A proven spawn failure stranded a claim or recorded a start")

    def wait_for_launch():
        deadline = time.monotonic() + 8
        while not started.exists() and time.monotonic() < deadline:
            time.sleep(0.02)
        require(started.exists(), "The trusted launch did not start its authorized fixture")

    invocation = command(launch, now + 4, 300, 1)
    with subprocess.Popen(invocation, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          text=True) as launcher:
        try:
            wait_for_launch()
            current = run("status", "--request", request, now=now + 5)
            require(current["request"]["started_at"] == now + 4
                    and current["managed_launch"]["observed_pid"] == int(started.read_text()),
                    "The claimed workload lacked an observed start and exact process identity")
            denied = run(*launch, now=now + 5)
            require(denied["reason"] == "launch_claimed"
                    and "trusted launcher still holds" in run("release", grant, now=now + 5, exit_code=2),
                    "A second launch or release overrode the live workload claim")
        finally:
            stop.touch()
            try:
                output, error = launcher.communicate(timeout=8)
            except subprocess.TimeoutExpired:
                launcher.send_signal(signal.SIGINT)
                launcher.communicate(timeout=8)
                raise
    require(launcher.returncode == 0 and json.loads(output)["decision"] == "completed",
            error or "The owned process did not complete successfully")
    completed = run("status", "--request", request, now=now + 6)
    require("managed_launch" not in completed and completed["request"]["state"] == "started"
            and completed["request"]["released_at"] is None
            and run("check-start", grant, now=now + 6)["reason"] == "started",
            "Workload completion permitted a duplicate launch or consumed release authority")
    run("release", grant, now=now + 7)

    bounded_request = str(uuid4())
    run(*submission(bounded_request, 10, duration=45), now=now + 8)
    bounded_grant = run("grant", now=now + 8)["request"]["grant_id"]
    started.unlink()
    stop.unlink()
    run("pressure", "--record", now=now + 52)
    launch[1] = bounded_grant
    invocation = command(launch, now + 52, 300, 1)
    with subprocess.Popen(invocation, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          text=True) as launcher:
        try:
            output, error = launcher.communicate(timeout=8)
        except subprocess.TimeoutExpired:
            stop.touch()
            launcher.communicate(timeout=8)
            raise RuntimeError("The trusted launcher restarted the grant's budget or ignored elapsed time")
    require(launcher.returncode in (128 + signal.SIGTERM, 128 + signal.SIGKILL) and started.exists(),
            error or "The deadline did not stop the original running child")
    stopped = json.loads(output)
    bound = run("status", "--request", bounded_request, now=now + 53)
    require(stopped["decision"] == "stopped" and stopped["reason"] == "window_elapsed"
            and stopped["exit_code"] in (-signal.SIGTERM, -signal.SIGKILL)
            and bound["request"]["expected_end"] == now + 53 and bound["request"]["started_at"] == now + 52
            and bound["request"]["state"] == "overdue" and bound["request"]["released_at"] is None
            and "managed_launch" not in bound, "Stopping at the original deadline altered release authority")
    run("release", bounded_grant, now=now + 53)

    interrupted_request = str(uuid4())
    run(*submission(interrupted_request, 10), now=now + 54)
    interrupted_grant = run("grant", now=now + 54)["request"]["grant_id"]
    started.unlink()
    stop.unlink(missing_ok=True)
    launch[1] = interrupted_grant
    invocation = command(launch, now + 55, 300, 1)
    with subprocess.Popen(invocation, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          text=True) as launcher:
        try:
            wait_for_launch()
            interrupted = run("status", "--request", interrupted_request, now=now + 56)
            require(interrupted["managed_launch"]["observed_pid"] == int(started.read_text()),
                    "The interrupted workload was not recorded before the custody test")
            launcher.kill()
        finally:
            stop.touch()
            launcher.communicate(timeout=8)
    retained = run("status", "--request", interrupted_request, now=now + 57)
    require(launcher.returncode == -signal.SIGKILL
            and retained["request"] == interrupted["request"] and retained["managed_launch"] == interrupted["managed_launch"]
            and run(*launch, now=now + 57)["reason"] == "launch_claimed"
            and "trusted launcher still holds" in run("release", interrupted_grant, now=now + 57, exit_code=2),
            "Losing the launcher freed or reused a grant whose cleanup could not be established")


def probe_launch_store_identity(work):
    now = 1_798_000_000

    def clock():
        return now

    def ticks():
        return now * 10**9

    def boot():
        return "identity fixture boot"

    def read_memory():
        return Memory(1000, 300, "fixture")

    for boundary, replace_directory in ((2, False), (2, True), (3, False)):
        label = f"scope-{boundary}-{'directory' if replace_directory else 'database'}"
        state = work / label
        state.mkdir(mode=0o700)
        relative = state.relative_to(ROOT).as_posix()
        request = SimpleNamespace(request_id=str(uuid4()), role=f"rol_{uuid4()}", duration_seconds=60,
                                  earliest=0, peak_bytes=10, pausable=False, shared=False)
        with coordinator.queue_database(relative, change=True, create=True) as db:
            coordinator.submit(db, request, now)
            grant = coordinator.grant(db, 86, now, read_memory, clock)["request"]["grant_id"]
            pressure = coordinator.describe_pressure(db, 86, now, coordinator.sample_host_memory(read_memory, now, clock))
            coordinator.record_pressure(db, pressure, now, boot, ticks, clock)

        database = state / DATABASE
        previous = state / "original.sqlite3" if not replace_directory else database
        marker = work / f"{label}.started"
        command = [sys.executable, "-B", "-c", "import pathlib, sys; pathlib.Path(sys.argv[1]).touch()",
                   marker.relative_to(ROOT).as_posix()]
        before_replacement = None
        attempts = 0

        @contextmanager
        def replace_at_boundary(*args, **kwargs):
            nonlocal attempts, before_replacement
            attempts += 1
            if attempts == boundary:
                if replace_directory:
                    retired = work / f"{label}.retired"
                    state.rename(retired)
                    state.mkdir(mode=0o700)
                    (retired / DATABASE).rename(database)
                else:
                    database.rename(previous)
                    shutil.copy2(previous, database)
                before_replacement = database.read_bytes()
            with coordinator.queue_database(*args, **kwargs) as db:
                yield db

        with patch.object(launcher, "queue_database", replace_at_boundary):
            try:
                launcher.run(relative, grant, command, read_memory, boot, ticks, clock)
            except ValueError as error:
                require("pinned host coordinator store changed" in str(error), f"Launch {label} failed unexpectedly: {error}")
            else:
                raise RuntimeError(f"Launch {label} accepted a different coordinator scope")
        require(before_replacement is not None and database.read_bytes() == before_replacement
                and marker.exists() == (boundary == 3),
                "A replacement acquired execution or changed custody in the copied queue")
        with closing(sqlite3.connect(previous.as_uri() + "?mode=ro", uri=True)) as db:
            claim = db.execute("SELECT grant_id FROM managed_launch").fetchall()
            lifecycle = db.execute("SELECT started_at, released_at FROM requests WHERE grant_id = ?", (grant,)).fetchone()
        require(claim == [(grant,)] and lifecycle == (now if boundary == 3 else None, None),
                "A scope change erased the original claim or recorded a false start or release")


def probe_runtime_pressure(work):
    state = work.relative_to(ROOT).as_posix()
    epoch = 1_798_000_000
    offset = 0
    live = Memory(1000, 300, "fixture")
    observed = Queue()
    granted = {}
    finish = work / "finish"

    def clock():
        return epoch + offset

    def ticks():
        return clock() * 10**9

    def read_memory():
        return live

    def read_boot():
        return "runtime fixture boot"

    def publish(at, available=100, *, boot=read_boot()):
        nonlocal offset
        now = epoch + at
        sample = coordinator.sample_host_memory(lambda: Memory(1000, available, "fixture"), now, lambda: now)
        with coordinator.queue_database(state, change=True) as db:
            pressure = coordinator.describe_pressure(db, 88, now, sample)
            record = coordinator.record_pressure(db, pressure, now, lambda: boot, lambda: now * 10**9, lambda: now)
        offset = at
        return record

    inspect_pressure = launcher.sustained_pressure

    def observe(*args):
        at = offset
        result = inspect_pressure(*args)
        observed.put((at, result))
        return result

    def expect_observation(at):
        until = time.monotonic() + 8
        while time.monotonic() < until:
            timestamp, result = observed.get(timeout=max(0.01, until - time.monotonic()))
            if timestamp == at:
                return result
        raise RuntimeError(f"The launcher did not observe fixture pressure at offset {at}")

    recipe = """
from pathlib import Path
import os, signal, sys, time
started, checkpoint, finish = map(Path, sys.argv[1:])
def stop(*_):
    checkpoint.touch()
    raise SystemExit(75)
signal.signal(signal.SIGTERM, stop)
pending = started.with_suffix('.next')
pending.write_text(str(os.getpid()))
pending.replace(started)
while not finish.exists():
    time.sleep(0.01)
"""

    def grant_job(db, pausable, duration):
        request = SimpleNamespace(request_id=str(uuid4()), role=f"rol_{uuid4()}", duration_seconds=duration,
                                  peak_bytes=20, earliest=clock(), pausable=pausable, shared=True)
        coordinator.submit(db, request, clock())
        return coordinator.grant(db, 88, clock(), read_memory, clock)["request"]["grant_id"]

    with coordinator.queue_database(state, change=True, create=True) as db:
        for pausable in (True, False):
            granted[pausable] = grant_job(db, pausable, 60)
    publish(0, 300)

    def execute(grant_id, name):
        command = [sys.executable, "-B", "-c", recipe, str(work / f"{name}-started"),
                   str(work / f"{name}-checkpoint"), str(finish)]
        return launcher.run(state, grant_id, command, read_memory, read_boot, ticks, clock)

    def started_pid(name):
        marker = work / f"{name}-started"
        until = time.monotonic() + 8
        while time.monotonic() < until and not marker.exists():
            time.sleep(0.02)
        require(marker.exists(), f"The {name} trusted workload did not start")
        return int(marker.read_text())

    with (patch.object(launcher, "PRESSURE_POLL_SECONDS", 0.05),
          patch.object(launcher, "sustained_pressure", observe), ThreadPoolExecutor(max_workers=2) as pool):
        pausable = pool.submit(execute, granted[True], "pausable")
        fixed = pool.submit(execute, granted[False], "fixed")
        try:
            started_pid("pausable")
            started_pid("fixed")

            live = Memory(1000, 100, "fixture")
            publish(1)
            require(expect_observation(1) is None and not pausable.done(), "A brief unsafe sample stopped work")
            publish(2, boot="prior fixture boot")
            require(publish(12, boot="prior fixture boot")["unsafe_seconds"] == 10,
                    "The prior boot fixture did not establish sustained pressure")
            require(expect_observation(12) is None and not pausable.done(), "A prior boot stopped current work")

            publish(13, 300)
            publish(14)
            live = Memory(1000, 300, "fixture")
            require(publish(24)["unsafe_seconds"] == 10, "The current fixture did not establish sustained pressure")
            require(expect_observation(24) is None and not pausable.done(), "Recovered live memory stopped work")
            publish(25)
            live = Memory(1000, 100, "fixture")
            result = pausable.result(timeout=8)
            require(result["decision"] == "stopped" and result["reason"] == "sustained_pressure"
                    and result["pressure"]["monitor"]["unsafe_seconds"] == 11
                    and result["pressure"]["memory"]["used_bytes"] == 900
                    and result["exit_code"] == 75 and (work / "pausable-checkpoint").exists(),
                    "Sustained pressure did not produce an exact graceful stop")
            require(not fixed.done() and not (work / "fixed-checkpoint").exists(),
                    "Pressure signalled a job that did not authorize recovery")
            with coordinator.queue_database(state, change=True) as db:
                require(coordinator.managed_launch(db, granted[True]) is None
                        and coordinator.grant_row(db, granted[True])["released_at"] is None
                        and coordinator.managed_launch(db, granted[False]) is not None,
                        "Pressure changed release authority or the second job's custody")
                coordinator.change_grant(db, "release", granted[True], clock())
        finally:
            finish.touch()
        require(fixed.result(timeout=8)["decision"] == "completed", "The unrelated job failed to finish normally")

    live = Memory(1000, 300, "fixture")
    publish(26, 300)
    with coordinator.queue_database(state, change=True) as db:
        coordinator.change_grant(db, "release", granted[False], clock())
        short = grant_job(db, True, 3)
    finish.unlink()
    entered, unblock = Event(), Event()

    def blocked_observation(*_):
        entered.set()
        require(unblock.wait(10), "The fixture did not unblock its pressure observation")
        return None

    with patch.object(launcher, "sustained_pressure", blocked_observation), ThreadPoolExecutor(max_workers=1) as pool:
        bounded = pool.submit(execute, short, "deadline")
        try:
            require(entered.wait(6), "The runtime observer did not start")
            pid = started_pid("deadline")
            until = time.monotonic() + 5
            while time.monotonic() < until:
                try:
                    os.kill(pid, 0)
                except ProcessLookupError:
                    break
                time.sleep(0.02)
            else:
                raise RuntimeError("Waiting for a pressure read extended the original deadline")
            require(not bounded.done(), "The launcher closed custody during an in-flight pressure read")
        finally:
            unblock.set()
            finish.touch()
        require(bounded.result(timeout=8)["reason"] == "window_elapsed",
                "A blocked pressure read changed the original deadline outcome")


def probe_launch_recovery(work):
    now = 1_798_000_000
    env = dict(os.environ, PYTHONPATH=str(ROOT / "deploy"))

    def command(args, *, store=work, boot="fixture boot"):
        return [sys.executable, "-B", "-c", WORKER, store.relative_to(ROOT).as_posix(), str(now), "300", "1",
                boot, str(now * 10**9), *args]

    def call(*args, store=work, boot="fixture boot", exit_code=0):
        result = subprocess.run(command(args, store=store, boot=boot), cwd=ROOT, env=env,
                                capture_output=True, text=True, timeout=8)
        require(result.returncode == exit_code, result.stderr or result.stdout)
        return json.loads(result.stdout) if exit_code == 0 else result.stderr

    request = str(uuid4())
    call("submit", request, "--role", f"rol_{uuid4()}", "--duration-seconds", "60", "--peak-bytes", "20")
    grant = call("grant")["request"]["grant_id"]
    call("pressure", "--record")
    recover = ("recover-launch", grant)
    refused = call("fixture-launch", grant, "--", str(work / "missing-program"))
    require(refused["reason"] == "spawn_failed" and call(*recover)["reason"] == "claim_missing",
            "A proven spawn failure stranded recovery metadata")
    started, finish = work / "started", work / "finish"
    recipe = """
from pathlib import Path
import os, sys, time
started, finish = map(Path, sys.argv[1:])
started_at = time.monotonic()
marker = started.with_suffix('.next')
marker.write_text(str(os.getpid()))
marker.replace(started)
while not finish.exists() and time.monotonic() - started_at < 20:
    time.sleep(0.01)
"""
    invocation = command(["fixture-launch", grant, "--", sys.executable, "-B", "-c", recipe,
                          str(started), str(finish)])
    with (work / "launcher.log").open("w") as log:
        with subprocess.Popen(invocation, cwd=ROOT, env=env, stdout=log, stderr=log) as running:
            try:
                deadline = time.monotonic() + 8
                while time.monotonic() < deadline:
                    state = call("status", "--request", request).get("managed_launch", {})
                    if started.exists() and state.get("observed_pid") == int(started.read_text()):
                        break
                    time.sleep(0.02)
                else:
                    raise RuntimeError("The trusted workload did not publish its group leader")
                group = int(started.read_text())
                require(call(*recover)["reason"] == "launcher_pid_present", "Recovery displaced a living launcher")
                running.kill()
                require(running.wait(timeout=5) == -signal.SIGKILL, "The fixture launcher did not stop")
                state = call("status", "--request", request)["managed_launch"]
                require(state["observed_pid"] == group and state["launcher_pid"] == running.pid,
                        "The coordinator lost the original launcher or workload group")
                require(call(*recover)["reason"] == "workload_group_present"
                        and "trusted launcher still holds" in call("release", grant, exit_code=2),
                        "Recovery or release ignored the live orphaned group")
                require(call(*recover, boot="different boot")["reason"] == "boot_changed",
                        "A different boot authorized recovery")
                require(call(*recover, boot="missing")["reason"] == "boot_unavailable",
                        "Unverified boot evidence authorized recovery")

                copied = work / "copied"
                copied.mkdir(mode=0o700)
                shutil.copyfile(work / DATABASE, copied / DATABASE)
                require(call(*recover, store=copied)["reason"] == "store_scope_changed",
                        "A copied queue inherited the original launch authority")
                with closing(sqlite3.connect(copied / DATABASE)) as db, db:
                    db.execute("DROP TABLE grant_check_ins")
                    db.execute("DROP TABLE launch_recovery")
                    db.execute("PRAGMA user_version = 8")
                require(call("status", "--request", request, store=copied)["managed_launch"]["observed_pid"] == group
                        and call(*recover, store=copied)["reason"] == "launch_evidence_missing",
                        "A legacy claim lost its read-only view or gained guessed recovery evidence")

                with coordinator.queue_database(work.relative_to(ROOT).as_posix(), change=True) as db:
                    db.execute("UPDATE managed_launch SET observed_pid = NULL WHERE grant_id = ?", (grant,))
                require(call(*recover)["reason"] == "launch_evidence_missing", "Recovery accepted partial custody")
                with coordinator.queue_database(work.relative_to(ROOT).as_posix(), change=True) as db:
                    db.execute("UPDATE managed_launch SET observed_pid = ? WHERE grant_id = ?", (group, grant))

                finish.touch()
                deadline = time.monotonic() + 8
                while time.monotonic() < deadline:
                    settlement = call(*recover)
                    if settlement["decision"] == "recovered":
                        break
                    require(settlement["reason"] == "workload_group_present", "Recovery changed its process evidence")
                    time.sleep(0.05)
                else:
                    raise RuntimeError("The departed workload did not settle")
                observation = settlement["recovery"]
                report = call("status", "--request", request)
                require(observation == {"launcher_pid": running.pid, "workload_pgid": group,
                                        "recovered_at": now, "exit_code": None}
                        and not settlement["replayed"] and report["request"]["released_at"] is None
                        and "managed_launch" not in report and report["launch_recovery"] == observation,
                        "Detached recovery invented an exit result or freed the held reservation")
                require(call("release", grant)["request"]["state"] == "released"
                        and call(*recover) == {**settlement, "replayed": True},
                        "The exact release or recovery replay lost its durable authority")
            finally:
                finish.touch()
                if running.poll() is None:
                    running.wait(timeout=8)


def probe_bounded_overlap(work):
    now = 1_798_000_000
    state = work.relative_to(ROOT).as_posix()
    env = dict(os.environ, PYTHONPATH=str(ROOT / "deploy"))

    def run(*args, offset=0, available=300, pressure=1, exit_code=0):
        at = now + offset
        command = [sys.executable, "-B", "-c", WORKER, state, str(at), str(available), str(pressure),
                   "fixture boot", str(at * 10**9), *args]
        result = subprocess.run(command, cwd=ROOT, env=env, capture_output=True, text=True, timeout=8)
        require(result.returncode == exit_code, result.stderr or result.stdout)
        return json.loads(result.stdout) if exit_code == 0 else result.stderr

    def submit(peak, duration, offset, *, role=None, shared=True):
        request = str(uuid4())
        options = ("--shared",) if shared else ()
        role = role or f"rol_{uuid4()}"
        run("submit", request, "--role", role, "--duration-seconds", str(duration),
            "--peak-bytes", str(peak), *options, offset=offset)
        return request

    submit(80, 60, 0)
    holder = run("grant")["request"]["grant_id"]
    require(run("start", holder)["request"]["state"] == "started",
            "The operator could not record an ordinary grant's start")
    protected = submit(90, 60, 1)
    other_role = f"rol_{uuid4()}"
    long = submit(20, 58, 2, role=other_role)
    younger = submit(15, 2, 2, role=other_role)
    exclusive = submit(10, 4, 2, shared=False)
    too_large = submit(81, 3, 2)
    short = submit(80, 4, 2)

    ordinary = run("grant", offset=2)
    turn = ordinary["protection"]
    require(ordinary["decision"] == "insufficient_headroom" and turn["request_id"] == protected,
            "The ordinary entry point did not retain the protected turn")
    granted = run("grant", "--managed-overlap", offset=2)
    request = granted["request"]
    require(granted["decision"] == "granted" and request["request_id"] == short
            and granted["protection"] == turn and granted["protected_wait"]["forecast"]["at"] == now + 60
            and request["expected_end"] == now + 6
            and granted["memory"]["projected_used_bytes"] == 860
            and request["admission"]["managed_overlap"] == {
                "protected_request_id": protected, "finish_before": now + 60, "release_grant_ids": [holder],
            }, "Bounded overlap ignored the cap, deadline, share mode or a peer's oldest request")
    overlap = request["grant_id"]
    require(run("check-start", overlap, offset=2)["reason"] == "trusted_launcher_required",
            "An ordinary start check authorized a managed overlap grant")
    refused = run("start", overlap, offset=2, exit_code=2)
    require("Only the trusted launcher can record the first start" in refused
            and run("status", "--request", short, offset=2)["request"] == request,
            "Recording an ordinary start changed a managed overlap grant without launcher custody")
    run("pressure", "--record", offset=3)
    launched = run("fixture-launch", overlap, "--", "/usr/bin/true", offset=3)
    require(launched["decision"] == "completed" and launched["exit_code"] == 0,
            "The trusted launcher could not execute the bounded grant")
    repeated = run("start", overlap, offset=4)
    require(repeated["replayed"] and repeated["request"]["started_at"] == now + 3,
            "Repeating the start changed the trusted launcher's observation")
    require(run("status", offset=4)["protection"] == turn, "The short job displaced the saved turn")
    run("release", overlap, offset=4)
    blocked = run("grant", "--managed-overlap", offset=4)
    require(blocked["decision"] == "insufficient_headroom" and blocked["protection"] == turn,
            "An overlong or incompatible job bypassed the protected request")
    overdue = run("grant", "--managed-overlap", offset=60)
    require(overdue["decision"] == "insufficient_headroom" and overdue["wait"]["forecast"] is None,
            "A needed overdue reservation authorized bounded overlap")
    run("release", holder, offset=61)
    result = run("grant", "--managed-overlap", offset=62)
    require(result["request"]["request_id"] == protected and "protection" not in result,
            "The protected request lost its turn when its reservation was released")
    run("release", result["request"]["grant_id"], offset=63)
    for request_id in (long, younger, exclusive, too_large):
        run("cancel", request_id, offset=63)

    submit(20, 10, 64)
    shared = run("grant", offset=64)["request"]["grant_id"]
    exclusive_turn = submit(100, 10, 65, shared=False)
    compatible = submit(20, 2, 65)
    unsafe = run("grant", "--managed-overlap", offset=65, pressure=2)
    require(unsafe["decision"] == "held" and unsafe["protection"]["request_id"] == exclusive_turn,
            "Unsafe native pressure allowed work around an exclusive protected turn")
    bounded = run("grant", "--managed-overlap", offset=66)
    require(bounded["request"]["request_id"] == compatible
            and bounded["request"]["admission"]["managed_overlap"]["finish_before"] == now + 74
            and bounded["protection"]["request_id"] == exclusive_turn,
            "A short shared request failed to preserve the upcoming exclusive turn")
    run("release", bounded["request"]["grant_id"], offset=68)
    run("release", shared, offset=74)
    arrived = run("grant", "--managed-overlap", offset=74)
    require(arrived["request"]["request_id"] == exclusive_turn and not arrived["request"]["shared"],
            "The original exclusive turn did not receive its reservation")


def probe_fourteen_peers(work):
    base = 1_798_000_000
    now = base
    quarter_gib = 256 * 1024**2
    total = 24 * 1024**3
    baseline = 18 * 1024**3
    cap = 88
    state = work.relative_to(ROOT).as_posix()
    roles = [f"rol_{uuid4()}" for _ in range(14)]
    submitted = {}
    admitted = {}
    active = {}
    peak_projected = baseline
    peak_active = 0
    bounded = 0

    def run(*args, used=baseline, pressure=1):
        memory = Memory(total, total - used, "coordinator queue fixture", pressure_level=pressure)
        with redirect_stdout(StringIO()) as output:
            code = coordinator.main(args, state_directory=state, read_memory=lambda: memory, clock=lambda: now)
        require(code == 0, f"Coordinator command failed: {args[0]}")
        return json.loads(output.getvalue())

    def submit(peer, units, duration, *, shared=True):
        request = str(uuid4())
        options = ("--shared",) if shared else ()
        result = run("submit", request, "--role", roles[peer], "--duration-seconds", str(duration),
                     "--peak-bytes", str(units * quarter_gib), *options)
        submitted[request] = result["request"]
        return request

    def schedule(**sample):
        return run("grant", "--managed-overlap", "--max-used-percent", str(cap), **sample)

    def accept(result):
        nonlocal peak_projected, peak_active, bounded
        job = result["request"]
        request_id = job["request_id"]
        require(request_id in submitted and request_id not in admitted,
                "An unknown or previously admitted job received a grant")
        require(not active or (job["shared"] and all(holder["shared"] for holder in active.values())),
                "An exclusive timing grant overlapped another reservation")
        evidence = result["memory"]
        reserved = sum(holder["peak_bytes"] for holder in active.values())
        projected = evidence["projected_used_bytes"]
        require(evidence["reserved_peak_bytes"] == reserved and evidence["used_bytes"] == baseline
                and projected == baseline + reserved + job["peak_bytes"] and 100 * projected <= cap * total,
                "Admission miscounted a reservation or exceeded the 88% cap")
        overlap = evidence.get("managed_overlap")
        if overlap is not None:
            require(job["expected_end"] < overlap["finish_before"]
                    and overlap["protected_request_id"] == result["protection"]["request_id"]
                    and set(overlap["release_grant_ids"]) <= active.keys(),
                    "Bounded overlap displaced the protected turn or exceeded its cutoff")
            bounded += 1
        active[job["grant_id"]] = job
        admitted[request_id] = job
        peak_projected = max(peak_projected, projected)
        peak_active = max(peak_active, len(active))
        return job

    for peer, units, duration in ((0, 7, 55), (1, 4, 90)):
        request = submit(peer, units, duration)
        result = schedule()
        require(result["decision"] == "granted" and result["request"]["request_id"] == request,
                "The initial shared jobs could not reserve capacity")
        accept(result)
    forecast_grant = next(iter(active.values()))

    now += 1
    impossible = submit(3, 88, 30)
    protected = submit(2, 8, 50)
    for peer, units, duration in ((3, 1, 8), (4, 1, 9), (5, 1, 10), (6, 2, 14), (7, 6, 20),
                                  (8, 3, 22), (9, 1, 6), (10, 4, 18), (11, 2, 14), (12, 1, 7), (13, 3, 16),
                                  (3, 1, 8), (4, 1, 9)):
        submit(peer, units, duration, shared=peer != 7)
    first_overlap = schedule()
    require(first_overlap["decision"] == "granted" and first_overlap["protection"]["request_id"] == protected
            and first_overlap["protected_wait"]["forecast"] == {
                "at": forecast_grant["expected_end"], "release_grant_ids": [forecast_grant["grant_id"]],
            }, "The oldest feasible blocked request lost its exact protected forecast")
    accept(first_overlap)

    before = run("status")
    now += 1
    require(schedule(pressure=2)["decision"] == "memory_pressure",
            "Elevated native pressure permitted a grant")
    now += 1
    high = total * 90 // 100
    require(run("pressure", "--max-used-percent", str(cap), used=high)["state"] == "ceiling_exceeded"
            and schedule(used=high)["decision"] == "insufficient_headroom",
            "A sample above the physical ceiling permitted a grant")
    after = run("status")
    require(all(before[key] == after[key] for key in ("holders", "queue", "protection")),
            "A transient pressure sample changed an existing reservation, queue entry or protected turn")

    eligible = submitted.keys() - {impossible}
    for _ in range(80):
        if not active and admitted.keys() == eligible:
            break
        result = schedule()
        if result["decision"] == "granted":
            accept(result)
            continue
        require(active and result["decision"] in {"held", "insufficient_headroom", "peak_exceeds_budget"},
                f"The eligible queue stopped making progress: {result['decision']}")
        now = min(job["expected_end"] for job in active.values())
        for grant_id, job in list(active.items()):
            if job["expected_end"] == now:
                release = run("release", grant_id)["request"]
                require(release["grant_id"] == grant_id and release["released_at"] == now,
                        "A modeled completion did not settle the exact grant")
                del active[grant_id]
    require(not active and admitted.keys() == eligible and bounded > 0 and peak_active > 1,
            "The bounded fixture lost eligible work or did not exercise overlap")
    waiting = schedule()
    require(waiting["decision"] == "peak_exceeds_budget" and waiting["request"]["grant_id"] is None
            and [job["request_id"] for job in waiting["infeasible"]["requests"]] == [impossible]
            and admitted[protected]["granted_at"] == forecast_grant["expected_end"],
            "The impossible request passed admission or the protected request missed its first available turn")
    peer_waits = []
    for role in roles:
        expected = [request_id for request_id, job in submitted.items() if job["role"] == role and request_id in eligible]
        observed = [request_id for request_id, job in admitted.items() if job["role"] == role]
        require(observed and observed == expected, "A peer starved or its eligible requests were reordered")
        peer_waits.append(max(admitted[key]["granted_at"] - submitted[key]["submitted_at"] for key in observed))
    longest_wait = max(peer_waits)
    require(longest_wait <= 180, "An eligible request exceeded the fixture's service bound")
    return {"peers": len(roles), "eligible_grants": len(admitted), "bounded_overlap_grants": bounded,
            "max_concurrent_grants": peak_active, "max_wait_seconds": longest_wait, "elapsed_seconds": now - base,
            "peak_projected_percent": 100 * peak_projected / total, "peer_max_wait_seconds": peer_waits}


def probe(work):
    base = 1_798_000_000
    state = work.relative_to(ROOT).as_posix()
    env = dict(os.environ, PYTHONPATH=str(ROOT / "deploy"))

    def command(arguments, now, available, pressure, boot="original", tick=None):
        tick = now * 10**9 if tick is None else tick
        return [sys.executable, "-B", "-c", WORKER, state, str(now), str(available), str(pressure), boot, str(tick),
                *arguments]

    def run(*arguments, now=base, available=300, pressure=1, exit_code=0, boot="original", tick=None):
        result = subprocess.run(command(arguments, now, available, pressure, boot, tick), cwd=ROOT, env=env,
                                capture_output=True, text=True, timeout=8)
        require(result.returncode == exit_code, result.stderr or result.stdout)
        return json.loads(result.stdout) if exit_code == 0 else result.stderr

    def submission(request_id, peak, duration=60):
        return ["submit", request_id, "--role", f"rol_{uuid4()}", "--duration-seconds", str(duration),
                "--peak-bytes", str(peak)]

    def competing_grants(*arguments, now=base, available=300):
        invocation = command(["grant", *arguments], now, available, 1)
        with (subprocess.Popen(invocation, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                               text=True) as one,
              subprocess.Popen(invocation, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                               text=True) as two):
            decisions = []
            for child in (one, two):
                try:
                    output, error = child.communicate(timeout=8)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.communicate()
                    raise
                require(child.returncode == 0, error)
                decisions.append(json.loads(output))
        return decisions

    refused = run("grant", "--max-used-percent", "89", exit_code=2)
    require("between 1 and 88" in refused and not any(work.iterdir()),
            "An excessive cap reached the queue database")
    try:
        grant_request(None, 89, base, lambda: None, lambda: base)
    except ValueError as error:
        require("between 1 and 88" in str(error), "The internal cap refusal reported the wrong limit")
    else:
        raise RuntimeError("The internal grant path accepted an excessive cap")
    require(run("status")["queue"] == [] and not any(work.iterdir()), "Uninitialized status created state")
    empty = run("pressure")
    require(empty["state"] == "within_budget" and empty["memory"]["sampled_at"] == base
            and empty["remaining_budget_bytes"] == 160 and empty["holders"] == [] and not any(work.iterdir()),
            "Pressure without a queue lost native evidence or created state")
    require("between 1 and 88" in run("pressure", "--max-used-percent", "89", exit_code=2),
            "Pressure allowed a cap above the host ceiling")
    (work / DATABASE).touch(mode=0o600)
    require(run("status")["holder"] is None and (work / DATABASE).stat().st_size == 0,
            "An interrupted initial creation could not be inspected read-only")
    future, first, last = (str(uuid4()) for _ in range(3))
    future_args = submission(future, 20)
    earliest = datetime.fromtimestamp(base + 61, tz=timezone.utc).isoformat()
    run(*future_args, "--earliest", earliest, "--pausable")
    require(run("grant")["decision"] == "waiting_for_earliest", "An early grant bypassed the requested start")
    first_args = submission(first, 160)
    submitted = run(*first_args)
    retry = run(*first_args, now=base + 1)
    require(retry["replayed"] and retry["request"] == submitted["request"], "A submit retry changed the durable request")
    refused = run(*first_args[:-1], "161", exit_code=2)
    require("different terms" in refused, "A changed retry replaced the original request")
    later_start = datetime.fromtimestamp(base + 62, tz=timezone.utc).isoformat()
    run(*submission(last, 10), "--earliest", later_start)
    pressure = run("grant", pressure=2)
    require(pressure["decision"] == "memory_pressure" and pressure["request"]["request_id"] == first,
            "Non-normal memory pressure admitted work")
    require(run("grant", available="missing")["decision"] == "memory_unavailable", "Missing memory evidence granted work")
    refused = run("grant", available=299)
    require(refused["decision"] == "insufficient_headroom" and refused["request"]["request_id"] == first
            and refused["memory"]["projected_used_bytes"] == 861 and run("status")["holder"] is None,
            "An over-limit estimate started or silently bypassed the oldest eligible request")

    stricter = run("grant", "--max-used-percent", "85")
    require(stricter["decision"] == "insufficient_headroom"
            and stricter["memory"]["max_used_percent"] == 85, "A stricter explicit cap was ignored")
    over_ceiling = run("grant", "--max-used-percent", "88", available=279)
    require(over_ceiling["decision"] == "insufficient_headroom"
            and over_ceiling["memory"]["projected_used_bytes"] == 881,
            "A grant exceeded the hard physical-memory ceiling")

    decisions = competing_grants("--max-used-percent", "88", available=280)
    granted, held = sorted(decisions, key=lambda report: report["decision"])
    grant = granted["request"]["grant_id"]
    require(granted["decision"] == "granted" and held["decision"] == "held"
            and held["request"]["grant_id"] == grant and held["request"]["request_id"] == first,
            "Independent coordinators offered overlapping grants")
    require(granted["memory"]["projected_used_bytes"] == 880,
            "Admission at the exact 88 percent ceiling did not retain its evidence")
    durable = run("status")["holder"]
    require(durable["admission"] == granted["memory"] and durable["expected_end"] == base + 60,
            "The grant or its decision evidence was lost when the process exited")
    require((work / DATABASE).stat().st_mode & 0o077 == 0, "The host database is visible to other users")
    require("already bound" in run(*first_args[:-1], "162", exit_code=2), "A granted request changed terms")
    require("Only an ungranted request" in run("cancel", first, exit_code=2), "Cancellation released a held grant")
    actual_start = run("start", grant, now=base + 2)
    require(actual_start["request"]["started_at"] == base + 2 and run("start", grant, now=base + 3)["replayed"],
            "An exact start replay changed the recorded start")
    overdue = run("grant", now=base + 61)
    require(overdue["decision"] == "held" and overdue["request"]["state"] == "overdue"
            and overdue["protection"]["request_id"] == future
            and overdue["wait"]["reason"] == "exclusive" and overdue["wait"]["forecast"] is None,
            "An expected end made the machine available while the holder was still running")
    require("not found" in run("release", str(uuid4()), now=base + 62, exit_code=2), "An unrelated revision released the host")
    require(run("release", grant, now=base + 62)["request"]["released_at"] == base + 62,
            "The exact departure did not release its grant")
    next_request = run("grant", now=base + 63)["request"]
    require(next_request["request_id"] == future and next_request["pausable"], "The now-eligible older job lost its place")
    require(run("release", grant, now=base + 64)["replayed"]
            and run("status", now=base + 64)["holder"]["grant_id"] == next_request["grant_id"],
            "Releasing the old grant displaced the new holder")
    late_id = next_request["grant_id"]
    require(run("check-start", late_id, now=base + 124)["reason"] == "overdue",
            "The coordinator cleared an overdue grant for a new start")
    late = run("start", late_id, now=base + 124)
    replayed = run("start", late_id, now=base + 125)
    require(late["request"]["started_at"] == base + 124 and late["request"]["start_observed_after_window"]
            and late["request"]["state"] == "overdue" and replayed["request"] == late["request"] and replayed["replayed"]
            and run("grant", now=base + 125)["request"]["grant_id"] == late_id,
            "The late observation disappeared, replaced the reservation or changed on replay")
    cancelled = run("cancel", last, now=base + 125)
    require(cancelled["request"]["state"] == "cancelled" and run("cancel", last, now=base + 126)["replayed"],
            "Withdrawal did not survive a retry")
    require(run("status", "--request", first, now=base + 127)["request"]["state"] == "released"
            and not run("status", now=base + 127)["queue"], "Status lost release history or retained a withdrawn request")
    run("release", next_request["grant_id"], now=base + 128)
    require(run("status", now=base + 129)["holder"] is None, "The final exact release did not clear the holder")

    shared_one, shared_two, waiting, exclusive, later = (str(uuid4()) for _ in range(5))
    window = base + 150
    first_shared_args = submission(shared_one, 60)
    run(*first_shared_args, "--shared", now=window)
    run(*submission(shared_two, 70), "--shared", now=window)
    run(*submission(waiting, 50), "--shared", now=window)
    require("different terms" in run(*first_shared_args, now=window, exit_code=2),
            "A replay changed the request's sharing mode")
    reports = sorted(competing_grants(now=window), key=lambda report: report["request"]["position"])
    first_grant, second_grant = (report["request"]["grant_id"] for report in reports)
    require([report["decision"] for report in reports] == ["granted", "granted"]
            and [report["request"]["request_id"] for report in reports] == [shared_one, shared_two]
            and reports[1]["memory"]["reserved_peak_bytes"] == 60,
            "Concurrent operators did not retain both shared grants and their reservation evidence")
    snapshot = run("status", now=window)
    require([row["grant_id"] for row in snapshot["holders"]] == [first_grant, second_grant]
            and snapshot["holder"] == snapshot["holders"][0], "Status lost one of the active grants")
    refusal = run("grant", now=window)
    require(refusal["decision"] == "insufficient_headroom"
            and refusal["memory"]["reserved_peak_bytes"] == 130
            and refusal["memory"]["projected_used_bytes"] == 880,
            "Admission overcommitted the selected cap against held peak reservations")
    run("start", first_grant, now=window + 1)
    run("start", second_grant, now=window + 2)
    snapshot_time = window + 2
    before = (work / DATABASE).read_bytes()
    observations = (("within_budget", 300, 1, 30), ("no_admission_headroom", 270, 1, 0),
                    ("native_pressure", 300, 2, 30), ("no_admission_headroom", 120, 1, 0),
                    ("ceiling_exceeded", 119, 4, 0), ("memory_unavailable", "missing", 1, None))
    for expected, available, native_level, remaining in observations:
        observed = run("pressure", now=snapshot_time, available=available, pressure=native_level)
        require(observed["state"] == expected and observed["max_used_percent"] == 86
                and observed["host_ceiling_percent"] == 88 and observed["reserved_peak_bytes"] == 130
                and observed.get("remaining_budget_bytes") == remaining
                and [row["grant_id"] for row in observed["holders"]] == [first_grant, second_grant],
                f"Pressure {expected} lost a reservation, misreported the cap or used stale evidence")
        if remaining is not None:
            require(observed["memory"]["used_bytes"] == 1000 - available
                    and observed["projected_used_bytes"] == 1130 - available,
                    "Pressure conflated measured use with reserved demand")
        else:
            require("memory" not in observed, "Unavailable pressure fabricated a measurement")
    require((work / DATABASE).read_bytes() == before, "Observing pressure changed the queue or a held grant")
    run("release", second_grant, now=window + 3)
    replacement = run("grant", now=window + 4)["request"]
    require(replacement["request_id"] == waiting, "Releasing one shared grant did not free its capacity")
    require(run("release", second_grant, now=window + 5)["replayed"]
            and [row["grant_id"] for row in run("status", now=window + 5)["holders"]]
                == [first_grant, replacement["grant_id"]], "A release replay displaced a different shared grant")

    run(*submission(exclusive, 10), now=window + 6)
    run(*submission(later, 10), "--shared", now=window + 6)
    refused = run("grant", now=window + 7)
    require(refused["decision"] == "held" and refused["waiting_request"]["request_id"] == exclusive
            and refused["wait"]["reason"] == "exclusive" and refused["wait"]["minimum_release_bytes"] == 110
            and refused["wait"]["forecast"] == {"at": window + 64,
                                               "release_grant_ids": [first_grant, replacement["grant_id"]]},
            "A waiting exclusive grant overlapped shared work or lost its queue position")
    run("release", first_grant, now=window + 8)
    require(run("grant", now=window + 9)["decision"] == "held",
            "An exclusive grant overlapped the remaining shared grant")
    run("release", replacement["grant_id"], now=window + 10)
    exclusive_grant = run("grant", "--max-used-percent", "88", now=window + 11)["request"]
    require(exclusive_grant["request_id"] == exclusive and not exclusive_grant["shared"]
            and run("grant", now=window + 12)["decision"] == "held",
            "An exclusive grant did not block later shared admission")
    grant_id = exclusive_grant["grant_id"]
    probe_prestart(run, work / DATABASE, grant_id, window + 13)
    probe_pressure_retention(run, work / DATABASE, window + 38)
    run("release", grant_id, now=window + 66)
    require(run("check-start", grant_id, now=window + 67)["reason"] == "released",
            "A released grant passed the pre-start check")
    stricter = run("grant", now=window + 68)["request"]["grant_id"]
    run("pressure", "--record", "--max-used-percent", "88", now=window + 69)
    require(run("check-start", stricter, now=window + 70, available=149)["reason"] == "insufficient_headroom",
            "The monitor raised a stricter cap saved with the grant")
    run("release", stricter, now=window + 71)
    probe_peer_fairness(run, window + 72)
    probe_infeasible_peaks(run, window + 76)
    probe_reservation_wait(run, submission, window + 90)
    probe_protected_turn(run, submission, work / DATABASE, window + 110)
    probe_trusted_launch(run, command, submission, work, env, window + 140)
    probe_launch_store_identity(work)
    probe_pressure_monitor(work)


if __name__ == "__main__":
    os.umask(0o077)
    work = Path(mkdtemp(prefix="host-coordinator.", dir=local_directory(ROOT, "target")))
    if sys.argv[1:] == ["--runtime-pressure"]:
        probe_runtime_pressure(work)
        print("The trusted launcher stopped only its pausable workload under verified sustained pressure.")
    elif sys.argv[1:] == ["--launch-recovery"]:
        probe_launch_recovery(work)
        print("The coordinator recovered only the original departed launch and retained exact release authority.")
    elif sys.argv[1:] == ["--managed-overlap"]:
        probe_bounded_overlap(work)
        print("The coordinator used compatible spare capacity without displacing either protected turn.")
    elif sys.argv[1:] == ["--fourteen-peers"]:
        print(json.dumps(probe_fourteen_peers(work), sort_keys=True))
    else:
        require(not sys.argv[1:], "Use --runtime-pressure, --launch-recovery, --managed-overlap or --fourteen-peers")
        probe(work)
        print("The durable host queue preserved request, grant and release authority across independent invocations.")
