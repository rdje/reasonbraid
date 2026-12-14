#!/usr/bin/env python3
"""Exercise fleet watcher loss with one checkout-local loopback mailbox."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from uuid import uuid4

from probe_codex_mailbox_wake import ROOT, mailbox_fixture, require
from probe_mailbox_host_supervisor import fixture_cli
from probe_pi_listener_exit import wait_for, write_json


def absent(pid, *, group=False):
    try:
        (os.killpg if group else os.kill)(pid, 0)
    except ProcessLookupError:
        return True
    except PermissionError:
        return False
    return False


@contextmanager
def fleet(work, env):
    command = [sys.executable, "-B", "deploy/supervise_mailbox_fleet.py",
               "--fleet-file", (work / "approved.json").relative_to(ROOT),
               "--ownership-state-dir", (work / "registry").relative_to(ROOT)]
    with (work / "fleet.jsonl").open("w") as log:
        process = subprocess.Popen(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL, stdout=log)
        try:
            yield process
        finally:
            process.terminate()
            require(process.wait(timeout=25) == 0, "The fixture fleet failed to retire cleanly.")


def probe(work):
    rb = ROOT / "target/debug/rb"
    registry = work / "registry"
    registry.mkdir(mode=0o700)
    identity = subprocess.check_output([sys.executable, "-B", "deploy/supervise_mailboxes.py", "--worktree",
                                        "--ownership-worktree-id"], cwd=ROOT, text=True)
    state, report = work / "cli", work / "watcher.jsonl"
    write_json(work / "approved.json", {"worktrees": [{
        "worktree_id": json.loads(identity)["worktree_id"], "saved_state_dir": state.relative_to(ROOT).as_posix(),
        "report_file": report.relative_to(ROOT).as_posix(),
    }]})
    cli, env = fixture_cli(rb, ROOT, state)
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    name = "fleet-lifetime"
    selector = f"--as={name}"

    def status():
        return json.loads(cli("listener", "status", selector, "--owner", "--stream"))

    def released():
        current = status()
        return not current["owned"] and current.get("supervisor_gap") is None

    def recovered(offset):
        if not report.exists():
            return None
        for line in report.read_bytes()[offset:].split(b"\n")[:-1]:
            row, = json.loads(line)["enrollments"]
            require(row["ok"] and row["host_ownership"]["state"] == "owned", str(row))
            return row
        return None

    with mailbox_fixture(role, sender, enrollment=(name, tenant)) as (origin, arrive, _):
        cli("connect", f"{origin}/onboarding?tenant_id={tenant}", "--enroll", name, "--save-only")
        binding = json.loads(cli("listener", "health", selector))["binding"]
        try:
            for abrupt in (False, True):
                offset = report.stat().st_size if report.exists() else 0
                with fleet(work, env) as controller:
                    wait_for(lambda: recovered(offset), "the watcher to confirm recovery")
                    wait_for(lambda: status()["stream"] == "ready", "the managed stream")
                    owner = status()["owner"]
                    worker = owner["worker"]["pid"]
                    group = os.getpgid(worker)
                    require(owner["binding"] == binding and group != worker and not absent(group),
                            "The linked worker lacks its live supervisor group.")
                    message = arrive(kind="other")
                    mail = json.loads(cli("wait", selector, "--until-mail", "--json"))
                    require(any(entry["message_id"] == message for entry in mail["messages"])
                            and status()["owner"] == owner, "Waiting lost mail or replaced the listener.")
                    frame = json.loads((work / "fleet.jsonl").read_text().splitlines()[-1])
                    watcher = frame["worktrees"][0]["pid"]
                    if abrupt:
                        parent = subprocess.check_output(["ps", "-o", "ppid=", "-p", str(watcher)], text=True)
                        require(int(parent) == controller.pid, "Unexpected watcher parent.")
                        os.kill(watcher, signal.SIGKILL)
                        wait_for(lambda: absent(group, group=True), "watcher loss to retire its group", timeout=15)
                wait_for(lambda: absent(watcher) and absent(group, group=True) and released(),
                         "the watcher, supervisor and worker to depart")
                require(absent(worker), "The original worker survived group retirement.")

            cli("listener", "start", selector)
            wait_for(lambda: status()["stream"] == "ready", "an independent listener")
            independent = status()["owner"]
            offset = report.stat().st_size
            with fleet(work, env):
                wait_for(lambda: recovered(offset), "the fleet to observe the independent owner")
            require(status()["owner"] == independent, "Fleet teardown retired an independent listener.")
            cli("listener", "stop", selector)
            wait_for(released, "the manual stop to settle")
            offset = report.stat().st_size
            with fleet(work, env):
                wait_for(lambda: recovered(offset), "stop-preserving fleet recovery")
                require(released(), "The fleet overrode an operator stop.")
        finally:
            if not released():
                cli("listener", "stop", selector)
                wait_for(released, "fixture listener cleanup")


if __name__ == "__main__":
    os.umask(0o077)
    with TemporaryDirectory(dir=ROOT / "target", prefix="fleet-listener.") as directory:
        probe(Path(directory))
    print("Fleet shutdown and watcher loss retired the exact listener group. Independent ownership and stops survived.")
