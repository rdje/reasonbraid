#!/usr/bin/env python3
"""Exercise host catalog recovery with the rebuilt CLI and a loopback mailbox."""

import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import plistlib
import pwd
import subprocess
from tempfile import mkdtemp
from uuid import uuid4

from probe_codex_mailbox_wake import ROOT, local_directory, mailbox_fixture, require
from probe_pi_listener_exit import wait_for, write_json


def launchd_command(catalog, work, env):
    result = subprocess.run(
        ["python3", "-B", "deploy/render_mailbox_launch_daemon.py", "--catalog", str(catalog.relative_to(ROOT))],
        cwd=ROOT, env=env, capture_output=True, timeout=10, check=True,
    )
    plist = work / "mailbox-host.plist"
    plist.write_bytes(result.stdout)
    subprocess.run(["plutil", "-lint", str(plist)], cwd=ROOT, env=env, timeout=5, check=True)
    job = plistlib.loads(result.stdout)
    require(job["UserName"] == pwd.getpwuid(os.geteuid()).pw_name and job["RunAtLoad"] and job["KeepAlive"],
            "The startup job did not retain the non-root owner and supervisor lifetime")
    for key in ("StandardOutPath", "StandardErrorPath"):
        path = Path(job[key])
        require(path.is_relative_to(ROOT) and path.parent.stat().st_dev == ROOT.stat().st_dev,
                "The startup job placed a mailbox log off the repository volume")
    return job["ProgramArguments"], Path(job["WorkingDirectory"]), job["EnvironmentVariables"]


def probe(rb, work, use_launchd):
    workspace = work / "workspace"
    workspace.mkdir(mode=0o700)
    state = work / "state"
    state.mkdir(mode=0o700)
    env = dict(os.environ, PATH=f"{rb.parent}{os.pathsep}{os.environ['PATH']}",
               NO_PROXY="127.0.0.1,localhost", REASONBRAID_CLI_STATE=str(state))
    env.pop("REASONBRAID_SERVER", None)

    def cli(*args, input_text=None):
        result = subprocess.run([rb, "mailbox", *args], cwd=workspace, env=env,
                                input=input_text, text=True, capture_output=True, timeout=10)
        require(result.returncode == 0, result.stderr.strip() or result.stdout)
        return result.stdout

    def status(role):
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", role))

    with ExitStack() as fixtures:
        profiles = {}
        for role in ("host-ready", "host-stopped", "host-later"):
            recipient, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
            base, _, _ = fixtures.enter_context(mailbox_fixture(recipient, sender, enrollment=(role, tenant)))
            profiles[role] = f"{base}/onboarding?tenant_id={tenant}", recipient

        def enroll(role):
            cli("connect", profiles[role][0], "--enroll", role, "--save-only")

        enroll("host-ready")
        enroll("host-stopped")
        ready_alias = " host-ready alias "
        ready_guide, ready_id = profiles["host-ready"]
        cli("connect", ready_guide, "--as", ready_alias, "--save-only", input_text=f"{ready_id}\n")

        def stop(role):
            cli("listener", "stop", "--as", role)

            def released():
                result = status(role)
                return not result["owned"] and result.get("supervisor_gap") is None

            wait_for(released, f"{role}'s listener and supervisor to stop")

        def entry(role):
            scope = {"working_directory": str(workspace.relative_to(ROOT)),
                     "state_directory": str(state.relative_to(ROOT))}
            if role is not None:
                scope["role"] = role
            return scope

        catalog = work / "catalog.json"

        def publish(*roles):
            pending = catalog.with_suffix(".pending")
            write_json(pending, {"enrollments": [entry(role) for role in roles]})
            pending.replace(catalog)

        def report(*roles):
            lines = log.read_text(encoding="utf-8").split("\n")
            for line in reversed(lines[:-1]):
                rows = json.loads(line).get("enrollments", [])
                if [row["role"] for row in rows] == list(roles):
                    return rows
            return None

        later_enrolled = False
        try:
            cli("listener", "start", "--as", "host-stopped")
            stop("host-stopped")
            publish("not-enrolled", "host-stopped")
            command = ["python3", "-B", "deploy/supervise_mailboxes.py", "--catalog", str(catalog.relative_to(ROOT))]
            host_env = dict(env, REASONBRAID_SERVER="http://127.0.0.1:1",
                            REASONBRAID_CODEX_ONBOARDING_PROFILE="target/unavailable-onboarding.json")
            catalog.chmod(0o644)
            refused = subprocess.run([*command, "--once"], cwd=ROOT, env=host_env, capture_output=True,
                                     text=True, timeout=5)
            require(refused.returncode == 2 and "error" in json.loads(refused.stdout),
                    "The supervisor accepted a catalog readable by other users")
            catalog.chmod(0o600)

            host_work = ROOT
            if use_launchd:
                command, host_work, host_env = launchd_command(catalog, work, host_env)

            log = work / "host.log"
            with log.open("wb") as output:
                supervisor = subprocess.Popen([*command, "--interval", "0.1"], cwd=host_work, env=host_env,
                                              stdin=subprocess.DEVNULL, stdout=output)
                try:
                    initial = wait_for(lambda: report("not-enrolled", "host-stopped"), "first host pass")
                    require(not initial[0]["ok"] and initial[1]["ok"], "One invalid role prevented recovery of another")
                    require(not status("host-stopped")["owned"], "The first pass overrode the operator stop")
                    publish("not-enrolled", ready_alias, "host-stopped")
                    changed = wait_for(lambda: report("not-enrolled", ready_alias, "host-stopped"),
                                       "next host pass with a new role")
                    before = status("host-ready")
                    require(changed[1]["ok"] and before["stream"] == "ready", "The newly registered role did not recover")
                    wait_for(lambda: status("host-ready").get("automatic_wake") == "profile_required",
                             "the new role's independent saved profile lookup")
                    publish("host-ready", "host-stopped")
                    wait_for(lambda: report("host-ready", "host-stopped"), "host pass after catalog cleanup")
                    require(status("host-ready")["owner"] == before["owner"], "Recheck replaced the healthy worker")
                    publish(None)
                    discovered = wait_for(lambda: report(ready_alias, "host-stopped"), "existing roles from one store")
                    require(all(row["ok"] for row in discovered), "Discovery refused a saved role or its exact alias")
                    enroll("host-later")
                    later_enrolled = True
                    wait_for(lambda: report(ready_alias, "host-later", "host-stopped"), "role enrolled after startup")
                    require(status("host-later")["stream"] == "ready", "Ordinary enrollment did not join host recovery")
                    require(status("host-ready")["owner"] == before["owner"], "Discovery duplicated an aliased worker")
                    require(not status("host-stopped")["owned"], "A catalog change overrode the operator stop")
                finally:
                    supervisor.terminate()
                    supervisor.wait(timeout=5)
        finally:
            if later_enrolled:
                stop("host-later")
            stop("host-ready")
            stop("host-stopped")

    print("The host recovered existing and newly saved roles, deduplicated an alias and kept the other role stopped.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--launchd", action="store_true", help="exercise the generated macOS startup command")
    args = parser.parse_args()
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running this probe")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="mailbox-host-supervisor.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    probe(rb, work, args.launchd)


if __name__ == "__main__":
    main()
