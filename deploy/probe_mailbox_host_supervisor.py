#!/usr/bin/env python3
"""Exercise host catalog recovery with the rebuilt CLI and a loopback mailbox."""

from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
from tempfile import mkdtemp
from uuid import uuid4

from probe_codex_mailbox_wake import ROOT, local_directory, mailbox_fixture, require
from probe_pi_listener_exit import wait_for, write_json


def probe(rb, work):
    workspace = work / "workspace"
    workspace.mkdir(mode=0o700)
    state = work / "state"
    state.mkdir(mode=0o700)
    env = dict(os.environ, PATH=f"{rb.parent}{os.pathsep}{os.environ['PATH']}",
               NO_PROXY="127.0.0.1,localhost", REASONBRAID_CLI_STATE=str(state))
    env.pop("REASONBRAID_SERVER", None)

    def cli(*args):
        result = subprocess.run([rb, "mailbox", *args], cwd=workspace, env=env,
                                text=True, capture_output=True, timeout=10)
        require(result.returncode == 0, result.stderr.strip() or result.stdout)
        return result.stdout

    def status(role):
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", role))

    with ExitStack() as fixtures:
        for role in ("host-ready", "host-stopped"):
            recipient, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
            base, _, _ = fixtures.enter_context(mailbox_fixture(recipient, sender, enrollment=(role, tenant)))
            cli("connect", f"{base}/onboarding?tenant_id={tenant}", "--enroll", role, "--save-only")

        def stop(role):
            cli("listener", "stop", "--as", role)

            def released():
                result = status(role)
                return not result["owned"] and result.get("supervisor_gap") is None

            wait_for(released, f"{role}'s listener and supervisor to stop")

        def entry(role):
            return {"role": role, "working_directory": str(workspace.relative_to(ROOT)),
                    "state_directory": str(state.relative_to(ROOT))}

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

            log = work / "host.log"
            with log.open("wb") as output:
                supervisor = subprocess.Popen([*command, "--interval", "0.1"], cwd=ROOT, env=host_env,
                                              stdin=subprocess.DEVNULL, stdout=output)
                try:
                    initial = wait_for(lambda: report("not-enrolled", "host-stopped"), "first host pass")
                    require(not initial[0]["ok"] and initial[1]["ok"], "One invalid role prevented recovery of another")
                    require(not status("host-stopped")["owned"], "The first pass overrode the operator stop")
                    publish("not-enrolled", "host-ready", "host-stopped")
                    changed = wait_for(lambda: report("not-enrolled", "host-ready", "host-stopped"),
                                       "next host pass with a new role")
                    before = status("host-ready")
                    require(changed[1]["ok"] and before["stream"] == "ready", "The newly registered role did not recover")
                    wait_for(lambda: status("host-ready").get("automatic_wake") == "profile_required",
                             "the new role's independent saved profile lookup")
                    publish("host-ready", "host-stopped")
                    wait_for(lambda: report("host-ready", "host-stopped"), "host pass after catalog cleanup")
                    require(status("host-ready")["owner"] == before["owner"], "Recheck replaced the healthy worker")
                    require(not status("host-stopped")["owned"], "A catalog change overrode the operator stop")
                finally:
                    supervisor.terminate()
                    supervisor.wait(timeout=5)
        finally:
            stop("host-ready")
            stop("host-stopped")

    print("The host catalog recovered a new role, preserved its worker and kept the other role stopped.")


def main():
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running this probe")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="mailbox-host-supervisor.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    probe(rb, work)


if __name__ == "__main__":
    main()
