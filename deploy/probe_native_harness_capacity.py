#!/usr/bin/env python3
"""Measure five paired native harness fixtures alongside the mailbox workload."""

from contextlib import ExitStack, contextmanager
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
    ("dsh", "deploy/probe_dsh_host_mailbox_wake.py", "--retained-wake"),
    ("kimi", "scripts/tests/probe_kimi_terminal_lifecycle.py", "--retained-wake"),
    ("pi", "deploy/probe_pi_listener_exit.py", "--catalog-health"),
    ("claude", "deploy/probe_claude_listener_exit.py", "--retained-wake"),
    ("codex", "deploy/probe_codex_terminal_connection.py", "--retained-wake"),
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


def run(work, rb):
    with ExitStack() as fixtures:
        running = []
        for case, script, option in CASES:
            memory_sample(f"before starting {case}", reserve=512 * MIB)
            child, gate, output = fixtures.enter_context(native_case(work, case, script, option))

            def at_idle():
                require(child.poll() is None, f"{case} exited before its idle measurement, see {output.relative_to(ROOT)}")
                ready = gate / "ready"
                return ready.exists() and ready.read_text(encoding="utf-8").strip() == case

            wait_for(at_idle, f"{case} to reach its verified idle state", timeout=35)
            running.append((case, child, gate, output))
            print(f"{case} reached its fixture idle state", flush=True)

        require(all(child.poll() is None for _, child, _, _ in running), "An idle harness fixture departed early")
        idle = memory_sample("five native harness fixtures idle", reserve=768 * MIB)
        print(f"Native harness cohort used {idle} physical bytes before the mailbox workload", flush=True)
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
    require(sys.platform == "darwin", "Native capacity observation requires macOS")
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running this probe")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="native-harness-capacity.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    run(work, rb)
