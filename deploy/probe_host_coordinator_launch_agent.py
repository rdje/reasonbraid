#!/usr/bin/env python3
"""Verify the coordinator's macOS login definition and optional native restart."""

import argparse
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
from tempfile import mkdtemp
from uuid import uuid4

from probe_codex_mailbox_wake import ROOT, local_directory, require
from probe_mailbox_host_supervisor import native_supervisor
from probe_pi_listener_exit import wait_for


def probe(work, native_login):
    state = work / "coordinator"
    state.mkdir(mode=0o700)
    relative = state.relative_to(ROOT).as_posix()
    render = [sys.executable, "-B", str(ROOT / "deploy/render_host_coordinator_launch_agent.py")]

    for rejected, diagnostic in ((["--state-dir", "../coordinator"], "relative to the repository"),
                                 (["--label", "org.example.unrelated"], "must use the"),
                                 (["--max-used-percent", "89"], "between 1 and 88")):
        result = subprocess.run([*render, "--state-dir", relative, *rejected], cwd=ROOT, capture_output=True,
                                text=True, timeout=8)
        require(result.returncode == 2 and diagnostic in result.stderr,
                "The coordinator login renderer accepted invalid configuration")
    result = subprocess.run([*render, "--state-dir", relative], cwd=ROOT, capture_output=True, check=True, timeout=8)
    definition = work / "coordinator.plist"
    definition.write_bytes(result.stdout)
    subprocess.run(["/usr/bin/plutil", "-lint", str(definition)], cwd=ROOT, timeout=5, check=True)
    job = plistlib.loads(result.stdout)
    command = [sys.executable, "-B", str(ROOT / "deploy/coordinate_host.py"), "--state-dir", relative]
    require(job["ProgramArguments"] == [*command, "pressure", "--watch", "--max-used-percent", "86"]
            and job["WorkingDirectory"] == str(ROOT) and job["RunAtLoad"] and job["KeepAlive"]
            and not any(state.iterdir()), "The renderer changed the store or emitted a different supervisor command")
    if not native_login:
        print("The macOS login definition validated and selected the exact private coordinator directory.")
        return

    def run(*arguments):
        result = subprocess.run([*command, *arguments], cwd=ROOT, capture_output=True, text=True, check=True, timeout=8)
        return json.loads(result.stdout)

    def observation():
        report = run("pressure", "--last")
        current = report["observation"]
        return current if report["fresh"] and "memory" in current else None

    with native_supervisor(job, work, None, True, extra_arguments=()) as restart:
        wait_for(observation, "a real memory observation from the launchd monitor", timeout=25)
        run("submit", str(uuid4()), "--role", f"rol_{uuid4()}", "--duration-seconds", "120", "--peak-bytes", "1048576")
        grant = run("grant")["request"]["grant_id"]

        def held_observation(after=0):
            current = observation()
            if current is not None and current["observed_at"] > after:
                if [row["grant_id"] for row in current["holders"]] == [grant]:
                    return current
            return None

        before = wait_for(held_observation, "the launchd monitor to observe the held fixture grant", timeout=20)
        restart()
        wait_for(lambda: held_observation(before["observed_at"]), "the restarted monitor to observe the same grant", timeout=25)

    registration = Path.home() / "Library" / "LaunchAgents" / f'{job["Label"]}.plist'
    require(not registration.exists(), "The probe left its native login registration behind")
    print("launchd restarted the native pressure monitor, retained the exact fixture grant and removed the fixture job.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native-login", action="store_true", help="temporarily register a fixture in the macOS login domain")
    arguments = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("The launchd probe requires macOS.")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="host-coordinator-launchd.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    probe(work, arguments.native_login)
