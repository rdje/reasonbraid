#!/usr/bin/env python3
"""Measure native host RAM with supervised fixture listeners and trusted work."""

from contextlib import ExitStack
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
from tempfile import mkdtemp
from uuid import uuid4

from probe_codex_mailbox_wake import ROOT, local_directory, mailbox_fixture, process, require
from probe_mailbox_host_supervisor import catalog_report, fixture_cli, local_supervisor
from probe_pi_listener_exit import wait_for, write_json
from guard_startup_diagnostic import native_memory


MIB = 1024**2
CAP = 88
WORKLOAD = """
import mmap
from pathlib import Path
import sys
from time import monotonic, sleep

ready, finish = map(Path, sys.argv[1:3])
pages = bytearray(int(sys.argv[3]))
for offset in range(0, len(pages), mmap.PAGESIZE):
    pages[offset] = 1
ready.touch()
deadline = monotonic() + 30
while not finish.exists():
    if monotonic() >= deadline:
        raise SystemExit(75)
    sleep(0.05)
"""


def memory_sample(phase, reserve=0):
    memory = native_memory()
    require(memory.pressure_level == 1 and 100 * (memory.used_bytes + reserve) <= CAP * memory.total_bytes,
            f"Unsafe headroom during {phase} with {memory.used_bytes}/{memory.total_bytes} bytes in use, "
            f"{reserve} bytes reserved for the fixture and native pressure level {memory.pressure_level}")
    return memory.used_bytes


def finish_work(child, finish):
    if child.poll() is None:
        finish.touch()
        try:
            child.wait(timeout=8)
        except subprocess.TimeoutExpired:
            child.send_signal(signal.SIGINT)
            child.wait(timeout=8)


def probe(work, rb):
    workspace, state, queue = (work / name for name in ("workspace", "mailbox", "queue"))
    for path in (workspace, state, queue):
        path.mkdir(mode=0o700)
    cli, env = fixture_cli(rb, workspace, state)
    for name in tuple(env):
        if name.startswith("REASONBRAID_") and name.endswith("_ONBOARDING_PROFILE"):
            del env[name]
    roles = [f"capacity-peer-{index + 1}" for index in range(14)]
    principals = []
    selection = queue.relative_to(ROOT).as_posix()
    coordinate = [sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", selection]
    launcher = [sys.executable, "-B", "deploy/run_host_grant.py", "--state-dir", selection]

    def command(*args):
        result = subprocess.run([*coordinate, *args], cwd=ROOT, env=env, capture_output=True, text=True, timeout=8)
        require(result.returncode == 0, result.stderr or result.stdout)
        return json.loads(result.stdout)

    def status(role):
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", role))

    def stop(role):
        cli("listener", "stop", "--as", role)
        wait_for(lambda: not status(role)["owned"], f"{role}'s fixture listener to leave")

    def owners():
        observations = [status(role) for role in roles]
        require(all(item["managed"] and item["owned"] and item["stream"] == "ready" for item in observations),
                "Some fixture listeners were missing or unready")
        identities = [item["owner"] for item in observations]
        require(len({item["lock"]["inode"] for item in identities}) == len(roles),
                "Two fixture mailboxes shared one listener lock")
        return identities

    with ExitStack() as fixtures:
        for role in roles:
            principal, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
            origin, _, _ = fixtures.enter_context(mailbox_fixture(principal, sender, enrollment=(role, tenant)))
            cli("connect", f"{origin}/onboarding?tenant_id={tenant}", "--enroll", role, "--save-only")
            principals.append(principal)
            fixtures.callback(stop, role)
        catalog = work / "mailboxes.json"
        write_json(catalog, {"enrollments": [
            {"role": role, "working_directory": workspace.relative_to(ROOT).as_posix(),
             "state_directory": state.relative_to(ROOT).as_posix()} for role in roles
        ]})
        baseline = memory_sample("before supervised startup", reserve=768 * MIB)
        report = work / "supervisor.jsonl"
        supervisor = [sys.executable, "-B", "deploy/supervise_mailboxes.py",
                      "--catalog", catalog.relative_to(ROOT).as_posix()]
        restart = fixtures.enter_context(local_supervisor(supervisor, ROOT, env, report))
        recovered = wait_for(lambda: catalog_report(report, roles), "the first 14-listener supervisor pass", timeout=20)
        require(all(row["ok"] for row in recovered), "The host supervisor refused a fixture enrollment")
        initial_owners = owners()
        fixtures.enter_context(process([*coordinate, "pressure", "--watch", "--max-used-percent", str(CAP)],
                                       env, work / "pressure.log"))
        wait_for(lambda: command("pressure", "--last")["fresh"], "a fresh native pressure record")
        idle = memory_sample("idle listeners and pressure monitor", reserve=384 * MIB)
        pids = {item["worker"]["pid"] for item in initial_owners}
        require(len(pids) == len(roles), "Two fixture mailboxes shared one worker PID")
        rss = subprocess.run(["/bin/ps", "-o", "pid=,rss=", "-p", ",".join(map(str, sorted(pids)))],
                             capture_output=True, check=True, text=True, timeout=5)
        resident = {int(pid): int(kib) * 1024 for pid, kib in map(str.split, rss.stdout.splitlines())}
        require(resident.keys() == pids and all(resident.values()), "Some fixture listener RSS samples were missing")
        grant_ids, running = [], []
        for index, role in enumerate(principals[:2]):
            request_id = str(uuid4())
            command("submit", request_id, "--role", role, "--duration-seconds", "45",
                    "--peak-bytes", str(128 * MIB), "--shared")
            decision = command("grant", "--max-used-percent", str(CAP))
            require(decision["decision"] == "granted" and decision["request"]["request_id"] == request_id,
                    "The native coordinator did not admit its exact shared fixture request")
            grant_id = decision["request"]["grant_id"]
            grant_ids.append(grant_id)
            ready, finish = (work / f"{name}-{index}" for name in ("ready", "finish"))
            native_job = [*launcher, grant_id, "--", sys.executable, "-B", "-c", WORKLOAD,
                          ready.relative_to(ROOT).as_posix(), finish.relative_to(ROOT).as_posix(), str(96 * MIB)]
            child = fixtures.enter_context(process(native_job, env, work / f"trusted-{index}.log"))
            fixtures.callback(finish_work, child, finish)
            wait_for(ready.exists, f"trusted fixture {index + 1} to touch its allocation")
            running.append((child, finish))

        def held():
            return [row["grant_id"] for row in command("status")["holders"]]

        require(held() == grant_ids and all(child.poll() is None for child, _ in running),
                "Both original shared grants were not running together")
        overlap = memory_sample("two overlapping trusted workloads")
        offset = report.stat().st_size
        restart()
        recovered = wait_for(lambda: catalog_report(report, roles, after=offset),
                             "the 14-listener supervisor recovery pass", timeout=15)
        require(all(row["ok"] for row in recovered) and owners() == initial_owners and held() == grant_ids
                and all(child.poll() is None for child, _ in running),
                "Supervisor recovery displaced a fixture listener, grant or workload")
        overlap = max(overlap, memory_sample("overlap after supervisor recovery"))
        for index, (child, finish) in enumerate(running):
            finish_work(child, finish)
            require(child.returncode == 0, "A trusted fixture workload did not complete successfully")
            released = command("release", grant_ids[index])
            require(released["request"]["state"] == "released" and held() == grant_ids[index + 1:],
                    "Releasing one fixture grant disturbed an unrelated reservation")
            memory_sample(f"after releasing fixture grant {index + 1}")

    total = native_memory().total_bytes
    print(json.dumps({"listeners": len(roles), "overlapping_jobs": len(grant_ids),
                      "baseline_used_bytes": baseline, "idle_used_bytes": idle,
                      "overlap_peak_used_bytes": overlap, "total_bytes": total,
                      "listener_owners_retained": len(initial_owners),
                      "listener_rss_sum_bytes": sum(resident.values())}, sort_keys=True))


if __name__ == "__main__":
    require(sys.platform == "darwin", "Native capacity observation requires macOS")
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running this probe")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="host-coordinator-capacity.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    probe(work, rb)
