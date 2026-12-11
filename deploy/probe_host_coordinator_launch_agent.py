#!/usr/bin/env python3
"""Verify the coordinator's macOS login definition and optional native restart."""

import argparse
import json
import os
from pathlib import Path
import plistlib
import pwd
import re
import stat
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


def probe_reconciliation(work):
    queue, other = (work / name for name in ("coordinator", "different-coordinator"))
    for path in (queue, other):
        path.mkdir(mode=0o700)
    relative = queue.relative_to(ROOT).as_posix()
    alternate = other.relative_to(ROOT).as_posix()
    label = f"org.reasonbraid.host-coordinator.probe.{uuid4().hex}"
    home = Path(pwd.getpwuid(os.geteuid()).pw_dir)
    definition = home / "Library" / "LaunchAgents" / f"{label}.plist"
    (work / "launchd-label").write_text(label + "\n", encoding="utf-8")
    target = f"gui/{os.geteuid()}/{label}"
    installer = [sys.executable, "-B", "deploy/reconcile_host_coordinator_launch_agent.py", "--label", label]

    def apply(*options, cap="84", state_dir=relative, expected=0):
        result = subprocess.run([*installer, "--max-used-percent", cap, "--state-dir", state_dir, *options],
                                cwd=ROOT, capture_output=True, text=True, timeout=30)
        require(result.returncode == expected, result.stderr or result.stdout)
        if expected != 0:
            return result.stderr
        outcome = json.loads(result.stdout)
        require(outcome["label"] == label, "The coordinator installer changed the selected label")
        return outcome["state"]

    def native_status():
        return subprocess.run(["/bin/launchctl", "print", target], capture_output=True, text=True, timeout=5)

    def pressure():
        result = subprocess.run([sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", relative,
                                 "pressure", "--last"], cwd=ROOT, capture_output=True, text=True, check=True, timeout=10)
        observed = json.loads(result.stdout)
        return observed["observation"] if observed["fresh"] else None

    require(not definition.exists() and native_status().returncode != 0, "A fixture pressure job already exists")
    require("between 1 and 88" in apply(cap="89", expected=2)
            and not definition.exists() and native_status().returncode != 0,
            "The installer registered a pressure job above the host ceiling")
    try:
        require(apply() == "loaded", "The host did not register the pressure monitor")
        observed = wait_for(pressure, "a fresh native pressure sample", timeout=25)
        require(observed["max_used_percent"] == 84 and observed["host_ceiling_percent"] == 88
                and "memory" in observed, "The pressure job did not retain the approved ceiling or native sample")
        before = re.search(r"^\s*pid = (\d+)$", native_status().stdout, re.MULTILINE)
        original = definition.read_bytes()
        identity = definition.stat()
        require(before is not None and stat.S_IMODE(identity.st_mode) == 0o600 and apply() == "present",
                "The approved monitor did not remain loaded from its private definition")
        after = re.search(r"^\s*pid = (\d+)$", native_status().stdout, re.MULTILINE)
        require(after is not None and before[1] == after[1] and definition.read_bytes() == original
                and os.path.samestat(identity, definition.stat()),
                "Reconciliation replaced a healthy monitor or its native definition")
        args = plistlib.loads(original)["ProgramArguments"]
        args[args.index("--state-dir") + 1] = alternate
        refused = subprocess.run(args, cwd=ROOT, capture_output=True, text=True, timeout=10)
        require(refused.returncode == 2 and "does not match the authorized queue fingerprint" in refused.stderr
                and not any(other.iterdir()), "The native command opened a different private queue")
        require("A different login definition" in apply("--remove", state_dir=alternate, expected=2)
                and native_status().returncode == 0 and definition.read_bytes() == original,
                "The installer removed a pressure monitor from another queue")
        require(apply("--remove") == "removed" and apply("--remove") == "absent",
                "The exact monitor could not be removed repeatedly")
    finally:
        if definition.exists():
            apply("--remove")
    require(not definition.exists() and native_status().returncode != 0,
            "The isolated pressure registration remained active")
    print("The installer preserved the original pressure monitor, exact queue and cap, and removed the fixture job.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--native-login", action="store_true", help="temporarily register a fixture in the macOS login domain")
    mode.add_argument("--reconcile-native", action="store_true", help="install and remove a fixture through the reconciliation command")
    arguments = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("The launchd probe requires macOS.")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="host-coordinator-launchd.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    if arguments.reconcile_native:
        probe_reconciliation(work)
    else:
        probe(work, arguments.native_login)
