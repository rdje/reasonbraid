#!/usr/bin/env python3
"""Exercise arrival-triggered reopen of an exact stock DSH conversation."""

import argparse
from contextlib import contextmanager, nullcontext
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
from tempfile import TemporaryDirectory
from threading import Event
from uuid import uuid4

from probe_claude_cli_mailbox_wake import no_request_during_recheck, wait_for, write_private
from probe_claude_mailbox_wake import ROOT, local_directory, provider_fixture, provider_request, require
from probe_codex_mailbox_wake import mailbox_fixture, process, timestamp
from probe_dsh_mailbox_arrival import prepare_client, settled_dsh_receipt
from probe_dsh_mailbox_pairing import PAIRING, ROLE
from probe_dsh_mailbox_wake import (
    APPROVAL_CALL, AcpControl, acp, approval_policy, dsh_environment, request_approval,
)


def probe(binary, rb, work, env, mailbox, role, sender, tenant, requests, history, arrive, enrolled,
          owner_lifecycle, frontend_binding):
    launcher = prepare_client(work, rb, env, mailbox, role)
    workspace = work / "workspace"
    scope = {"cwd": str(workspace), "mcpServers": []}
    terminal_patch = approval_policy(work)
    with acp(binary, work, env, terminal_patch, "initial") as native:
        identity = native.call("session/new", scope)["sessionId"]
        native.session = identity
        ordinary = native.prompt("Initial ordinary prompt")
        provider_request(requests, "ordinary")
        native.completed(ordinary)
        native.call("session/close", {"sessionId": identity})

    grant_path = work / "wake.json"
    grant = {"role": ROLE, "session": identity, "senders": [sender], "kinds": ["question"],
             "since": timestamp(-60), "expiresAt": timestamp(300), "paused": False}
    write_private(grant_path, dict(grant, paused=True))
    config = {"role": ROLE, "session": identity, "workspace": str(workspace.relative_to(ROOT)),
              "grant": str(grant_path.relative_to(ROOT)), "managedRecovery": True}
    binding = {"role": ROLE, "roleId": role, "session": identity, "cwd": str(workspace),
               "grant": config["grant"], "server": mailbox, "rb": str(launcher)}
    supervisor_env = dict(env, REASONBRAID_DSH_SUPERVISOR_BINDING=json.dumps(binding))
    supervisor_patch = work / "supervisor.patch.yml"
    supervisor_patch.write_text(terminal_patch.read_text()
                                + f"    - id: rb-dsh-host-recovery\n      name: {json.dumps(PAIRING.as_uri())}\n"
                                  f"      config: {json.dumps(config)}\n")
    supervisor_patch.chmod(0o600)

    def cli(*parts):
        command = [str(launcher), "mailbox", "listener", *parts, "--as", ROLE]
        return subprocess.run(command, cwd=workspace, env=env, text=True, capture_output=True,
                              timeout=8, check=True).stdout

    def status():
        return json.loads(cli("status", "--stream", "--harness"))

    def connect():
        profile = work / "onboarding.json"
        result = subprocess.run([str(launcher), "mailbox", "connect", f"{mailbox}/onboarding?tenant_id={tenant}",
                                 "--enroll", ROLE], cwd=workspace,
                                env=dict(env, REASONBRAID_DSH_ONBOARDING_PROFILE=str(profile.relative_to(ROOT))),
                                capture_output=True, text=True, timeout=12)
        require(result.returncode == 0, f"DSH enrollment failed: {result.stderr[-1200:]}")

    def stop():
        cli("stop")
        wait_for(lambda: not status()["owned"], "the enrolled mailbox listener to stop")

    @contextmanager
    def listener():
        if enrolled:
            state = work / "mailbox" / "state.json"
            state.unlink()
            write_private(work / "onboarding.json", {
                "server": mailbox, "tenant_id": tenant, "role": ROLE, "session": identity,
                "dsh_home": str((work / "profile").relative_to(ROOT)),
                "patch": str(supervisor_patch.relative_to(ROOT)), "grant": config["grant"],
            })
            try:
                connect()
                wait_for(lambda: status()["stream"] == "ready", "the enrolled mailbox listener")
                yield
            finally:
                if state.exists():
                    stop()
        else:
            command = [str(launcher), "mailbox", "listener", "run", "--activity", "quiet", "--as", ROLE]
            with process(command, env, work / "listener.log", cwd=workspace) as child:
                wait_for(lambda: status()["stream"] == "ready", "the mailbox listener")
                yield
                cli("stop")
                require(child.wait(timeout=8) == 0, "The managed mailbox listener did not stop")

    def settled(message_id):
        return settled_dsh_receipt(work / "mailbox", message_id)

    def receive(message_id):
        provider_request(requests, "wake")
        wait_for(lambda: settled(message_id), "the exact host wake receipt to settle")

    def acquire_terminal(native):
        native.session = identity

        def resume():
            response = native.response(native.send("session/resume", {**scope, "sessionId": identity}))
            return "result" in response

        wait_for(resume, "the host to yield native ownership to the ordinary terminal")

    with listener():
        if owner_lifecycle:
            probe_owner(launcher, work, env, scope, identity, status, arrive, requests, stop)
            return
        if frontend_binding:
            interactive = dict(supervisor_env, REASONBRAID_DSH_SUPERVISOR_BINDING=json.dumps({
                **binding, "interactive": True,
            }))
            with acp(binary, work, interactive, supervisor_patch, "frontend-binding") as native:
                write_private(grant_path, grant)
                queued = arrive()
                no_request_during_recheck(requests)
                require(not settled(queued), "An unpaired DSH frontend reopened the saved agent")
                acquire_terminal(native)
                receive(queued)
                require(status()["owned"], "The interactive binding displaced its mailbox listener")
            return
        native_supervisor = nullcontext() if enrolled else acp(binary, work, supervisor_env,
                                                                supervisor_patch, "supervisor")
        with native_supervisor:
            first = arrive()
            no_request_during_recheck(requests)
            write_private(grant_path, dict(grant, expiresAt=timestamp(-1)))
            no_request_during_recheck(requests)
            write_private(grant_path, grant)
            receive(first)
            require(history.is_set(), "The host wake did not attach to the original conversation")

            with acp(binary, work, env, terminal_patch, "interactive") as native:
                acquire_terminal(native)
                second = arrive()
                no_request_during_recheck(requests)
                require(not settled(second), "The supervisor displaced the native terminal owner")
                native.call("session/close", {"sessionId": identity})
            receive(second)

            if enrolled:
                stop()
                third = arrive()
                connect()
                require(not status()["owned"], "Enrollment replay restarted an explicitly stopped listener")
                no_request_during_recheck(requests)
                cli("start")
                receive(third)

            with acp(binary, work, env, terminal_patch, "approval", exit_status=-signal.SIGKILL) as native:
                acquire_terminal(native)
                request_approval(native, requests)
                native.child.kill()
            held = arrive()
            no_request_during_recheck(requests)
            require(not settled(held), "The supervisor retired a wake during a retained approval hold")
            require(not (workspace / "permission-canary").exists(), "The interrupted approval ran its tool")


def probe_owner(launcher, work, env, scope, session, status, arrive, requests, manual_stop):
    base = [str(launcher), "mailbox", "listener"]
    command = [*base, "dsh-acp", "--as", ROLE]
    workspace = work / "workspace"

    @contextmanager
    def connected(label):
        with process(command, env, work / f"owner-{label}.log", cwd=workspace, interactive=True) as child:
            native = AcpControl(child)
            hello = native.call("initialize", {"protocolVersion": 1, "clientCapabilities": {}})
            require(hello["protocolVersion"] == 1, "The owner did not relay ACP initialization")
            yield native
            child.stdin.close()
            require(child.wait(timeout=10) == 0, "The owner did not relay and close on transport EOF")

    def reopen(native):
        native.session = session
        native.call("session/resume", {**scope, "sessionId": session})

    def ready(previous=None):
        report = status_with_owner()
        worker = (report.get("owner") or {}).get("worker") or {}
        current = worker.get("registration")
        return current if report["stream"] == "ready" and current != previous else None

    def status_with_owner():
        result = subprocess.run([*base, "status", "--as", ROLE, "--owner", "--stream"], cwd=workspace,
                                env=env, text=True, capture_output=True, timeout=8, check=True)
        return json.loads(result.stdout)

    def released(registration):
        report = status()
        return not report["owned"] and report.get("session_exit") == {
            "registration": registration, "native": {"harness": "dsh", "session": session},
        }

    registration = wait_for(ready, "the initial DSH listener registration")
    with connected("transport-loss") as native:
        reopen(native)
        other = native.call("session/new", scope)["sessionId"]
        native.call("session/close", {"sessionId": other})
        require(ready() == registration, "Closing a different DSH session changed the listener")
    require(ready() == registration, "Closing the ACP transport changed the listener")

    with connected("explicit-close") as native:
        reopen(native)
        response = native.response(native.send("session/resume", {**scope, "sessionId": session}))
        require("error" in response and ready() == registration, "A rejected ACP resume changed the listener")
        native.call("session/close", {"sessionId": session})
        wait_for(lambda: released(registration), "release of the listener after explicit ACP close")
    queued = arrive()
    require(released(registration), "A queued message overrode the retained DSH exit")

    with connected("exact-return") as native:
        reopen(native)
        replacement = wait_for(lambda: ready(registration), "an exact replacement DSH listener")
        result = subprocess.run([str(launcher), "mailbox", "inbox", "--as", ROLE, "--json"], cwd=workspace,
                                env=env, text=True, capture_output=True, timeout=8, check=True)
        inbox = json.loads(result.stdout)
        require(queued in [message["message_id"] for message in inbox["messages"]],
                "The revived listener's mailbox lost the queued message")
        native.call("session/close", {"sessionId": session})
        wait_for(lambda: released(replacement), "the replacement DSH listener's retained exit")
    manual_stop()
    with connected("manual-stop") as native:
        reopen(native)
        require(not status()["owned"] and status().get("session_exit") is None,
                "An ACP resume undid a manual listener stop")
    require(requests.empty(), "The DSH lifecycle started unexpected model work")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rb", type=Path, default=Path("target/debug/rb"))
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--enrolled", action="store_true", help="let host enrollment start the native supervisor")
    modes.add_argument("--owner-lifecycle", action="store_true", help="exercise adopted ACP close and return")
    modes.add_argument("--frontend-binding", action="store_true", help="verify the stock ACP frontend's wake scope")
    args = parser.parse_args()
    enrolled = args.enrolled or args.owner_lifecycle
    rb = (ROOT / args.rb).resolve(strict=True)
    require(rb.is_relative_to(ROOT) and os.access(rb, os.X_OK), "Use a checkout rb executable")
    binary = shutil.which("dsh")
    require(binary, "Install DeepSeek Harness before running the native control")
    parent = local_directory(ROOT, "target/dsh-host-mailbox-wake-probe")
    role, sender, tenant = f"rol_{uuid4()}", f"rol_{uuid4()}", f"ten_{uuid4()}"
    history = Event()
    with (TemporaryDirectory(prefix="run-", dir=parent) as scratch,
          provider_fixture(resumed_history=history, approval_call=APPROVAL_CALL) as (port, requests, _, _),
          mailbox_fixture(role, sender, enrollment=(ROLE, tenant) if enrolled else None) as (mailbox, arrive, _)):
        work = Path(scratch)
        probe(binary, rb, work, dsh_environment(work, port), mailbox, role, sender, tenant,
              requests, history, arrive, enrolled, args.owner_lifecycle, args.frontend_binding)
    if args.frontend_binding:
        print("DSH ACP FRONTEND: profile held recovery until its client resumed the exact session, then woke it")
        return
    if args.owner_lifecycle:
        print("DSH ACP OWNER: exact close released the listener, exact resume returned queued mail, and EOF preserved ownership")
        return
    mode = "enrolled listener and restart" if args.enrolled else "private ACP supervisor"
    print(f"DSH HOST MAILBOX WAKE: {mode} woke the saved session, yielded ownership, and held approval")


if __name__ == "__main__":
    main()
