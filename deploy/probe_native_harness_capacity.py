#!/usr/bin/env python3
"""Measure paired stock harness fixtures alongside the native mailbox workload."""

import argparse
from contextlib import ExitStack, contextmanager
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
from tempfile import mkdtemp

from probe_codex_mailbox_wake import ROOT, local_directory, require
from probe_host_coordinator_capacity import MIB, memory_sample, probe
from probe_native_capacity_gate import GATE_ENV
from probe_pi_listener_exit import wait_for


# Codex's fixture grant has the shortest expiry, so it enters last and resumes first.
CASES = (
    ("dsh", "deploy/probe_dsh_host_mailbox_wake.py", "--retained-wake", 2),
    ("kimi", "scripts/tests/probe_kimi_terminal_lifecycle.py", "--retained-wake", 3),
    ("pi", "deploy/probe_pi_listener_exit.py", "--catalog-health", 3),
    ("claude", "deploy/probe_claude_listener_exit.py", "--retained-wake", 3),
    ("codex", "deploy/probe_codex_terminal_connection.py", "--retained-wake", 3),
)


@contextmanager
def native_case(work, case, script, option):
    gate = work / case
    gate.mkdir(mode=0o700)
    output = gate / "probe.log"
    env = dict(os.environ, **{GATE_ENV: gate.relative_to(ROOT).as_posix()})
    with output.open("wb") as stream:
        child = subprocess.Popen([sys.executable, "-B", script, option], cwd=ROOT, env=env,
                                 stdin=subprocess.DEVNULL, stdout=stream, stderr=stream)
        try:
            yield child, gate, output
        finally:
            if child.poll() is None:
                child.send_signal(signal.SIGINT)
                child.wait(timeout=20)


def run(work, rb, fourteen_sessions):
    cases = [(case, f"{case}-{slot + 1}", script, option)
             for case, script, option, copies in CASES
             for slot in range(copies if fourteen_sessions else 1)]
    sessions, workers = set(), set()
    with ExitStack() as fixtures:
        running = []
        for case, label, script, option in cases:
            memory_sample(f"before starting {label}", reserve=512 * MIB)
            child, gate, output = fixtures.enter_context(native_case(work, label, script, option))

            def at_idle():
                require(child.poll() is None,
                        f"{label} exited before its idle measurement, see {output.relative_to(ROOT)}")
                ready = gate / "ready"
                return json.loads(ready.read_text(encoding="utf-8")) if ready.exists() else None

            observed = wait_for(at_idle, f"{label} to reach its verified idle state", timeout=35)
            session, worker = observed["session"], observed["worker"]
            require(observed["harness"] == case and session and worker
                    and session not in sessions and worker not in workers,
                    f"{label} reported a wrong harness or reused a session or listener worker")
            sessions.add(session)
            workers.add(worker)
            running.append((label, child, gate, output))
            require(all(held_child.poll() is None for _, held_child, _, _ in running),
                    "An idle harness fixture departed during startup")
            print(f"{label} reached its fixture idle state", flush=True)

        idle = memory_sample(f"{len(sessions)} native harness fixtures idle", reserve=768 * MIB)
        print(f"{len(sessions)} distinct native sessions and {len(workers)} listener workers "
              f"used {idle} physical bytes host-wide before the mailbox workload", flush=True)
        capacity = work / "capacity"
        capacity.mkdir(mode=0o700)
        probe(capacity, rb)
        require(all(child.poll() is None for _, child, _, _ in running),
                "A harness fixture departed during the native mailbox workload")

        for case, child, gate, output in reversed(running):
            memory_sample(f"before resuming the {case} fixture")
            (gate / "continue").touch()
            require(child.wait(timeout=35) == 0, f"{case} did not finish, see {output.relative_to(ROOT)}")
            print(f"{case} completed its native lifecycle check", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fourteen-sessions", action="store_true", help="run the 14-session stock harness mix")
    args = parser.parse_args()
    require(sys.platform == "darwin", "Native capacity observation requires macOS")
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running this probe")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="native-harness-capacity.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    run(work, rb, args.fourteen_sessions)
