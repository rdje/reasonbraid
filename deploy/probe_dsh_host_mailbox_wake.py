#!/usr/bin/env python3
"""Exercise arrival-triggered reopen of an exact stock DSH conversation."""

import argparse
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
from probe_dsh_mailbox_arrival import prepare_client
from probe_dsh_mailbox_pairing import PAIRING, ROLE
from probe_dsh_mailbox_wake import (
    APPROVAL_CALL, acp, approval_policy, dsh_environment, request_approval,
)


def probe(binary, rb, work, env, mailbox, role, sender, requests, history, arrive):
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
    supervisor_patch = work / "supervisor.patch.yml"
    supervisor_patch.write_text(terminal_patch.read_text()
                                + f"    - id: rb-dsh-host-recovery\n      name: {json.dumps(PAIRING.as_uri())}\n"
                                  f"      config: {json.dumps(config)}\n")

    def cli(*parts):
        command = [str(launcher), "mailbox", "listener", *parts, "--as", ROLE]
        return subprocess.run(command, cwd=workspace, env=env, text=True, capture_output=True,
                              timeout=8, check=True).stdout

    def settled(message_id):
        records = list((work / "mailbox" / "listeners").glob("*/wake-receipts/*/state.json"))
        require(len(records) <= 1, "The supervisor wrote more than one receipt scope")
        return bool(records) and any(
            item["message_id"] == message_id for item in json.loads(records[0].read_text())["settled"]
        )

    def receive(message_id):
        provider_request(requests, "wake")
        wait_for(lambda: settled(message_id), "the exact host wake receipt to settle")

    def acquire_terminal(native):
        native.session = identity

        def resume():
            response = native.response(native.send("session/resume", {**scope, "sessionId": identity}))
            return "result" in response

        wait_for(resume, "the host to yield native ownership to the ordinary terminal")

    with process([str(launcher), "mailbox", "listener", "run", "--activity", "quiet", "--as", ROLE],
                 env, work / "listener.log", cwd=workspace) as listener:
        wait_for(lambda: json.loads(cli("status", "--stream"))["stream"] == "ready", "the mailbox listener")
        with acp(binary, work, env, supervisor_patch, "supervisor"):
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

            with acp(binary, work, env, terminal_patch, "approval", exit_status=-signal.SIGKILL) as native:
                acquire_terminal(native)
                request_approval(native, requests)
                native.child.kill()
            held = arrive()
            no_request_during_recheck(requests)
            require(not settled(held), "The supervisor retired a wake during a retained approval hold")
            require(not (workspace / "permission-canary").exists(), "The interrupted approval ran its tool")
        cli("stop")
        require(listener.wait(timeout=8) == 0, "The managed mailbox listener did not stop")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rb", type=Path, default=Path("target/debug/rb"))
    args = parser.parse_args()
    rb = (ROOT / args.rb).resolve(strict=True)
    require(rb.is_relative_to(ROOT) and os.access(rb, os.X_OK), "Use a checkout rb executable")
    binary = shutil.which("dsh")
    require(binary, "Install DeepSeek Harness before running the native control")
    parent = local_directory(ROOT, "target/dsh-host-mailbox-wake-probe")
    role, sender = f"rol_{uuid4()}", f"rol_{uuid4()}"
    history = Event()
    with (TemporaryDirectory(prefix="run-", dir=parent) as scratch,
          provider_fixture(resumed_history=history, approval_call=APPROVAL_CALL) as (port, requests, _, _),
          mailbox_fixture(role, sender) as (mailbox, arrive, _)):
        work = Path(scratch)
        probe(binary, rb, work, dsh_environment(work, port), mailbox, role, sender, requests, history, arrive)
    print("DSH HOST MAILBOX WAKE: the saved session woke twice and yielded its native owner, with approval held")


if __name__ == "__main__":
    main()
