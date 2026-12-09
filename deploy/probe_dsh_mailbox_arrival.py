#!/usr/bin/env python3
"""Exercise managed ReasonBraid arrivals in the exact stock DSH session."""

import argparse
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import shlex
import shutil
import signal
import subprocess
from tempfile import TemporaryDirectory
from threading import Event
from uuid import uuid4

from probe_claude_cli_mailbox_wake import no_request_during_recheck, wait_for, write_private
from probe_claude_mailbox_wake import (
    ROOT, local_directory, no_provider_request, provider_fixture, provider_request, require,
)
from probe_codex_mailbox_wake import mailbox_fixture, process, timestamp
from probe_dsh_mailbox_pairing import PAIRING, ROLE
from probe_dsh_mailbox_wake import (
    APPROVAL_CALL, acp, approval_hold, approval_policy, dsh_environment, request_approval,
)


def dsh_receipt_state(mailbox):
    records = list((mailbox / "listeners").glob("*/wake-receipts/*/state.json"))
    require(len(records) <= 1, "The DSH fixture created more than one receipt scope")
    if not records:
        return None, {"pending": None, "settled": []}
    return records[0].parent, json.loads(records[0].read_text())


def settled_dsh_receipt(mailbox, message_id, receipt_id=None):
    scope, state = dsh_receipt_state(mailbox)
    if state["pending"] is not None:
        return False
    if state.get("version") != 2:
        return any(item["message_id"] == message_id and (receipt_id is None or item["id"] == receipt_id)
                   for item in state["settled"])
    # The rebuilt CLI stores exact settled receipts under the same fixture scope.
    leaf = scope / "settled-v2/messages"
    for component in (*sha256(message_id.encode()).digest(), None):
        path = leaf / "state.json"
        if not path.is_file():
            return False
        node = json.loads(path.read_text())
        if node != "branch":
            receipt = node["entries"].get(message_id)
            return bool(receipt) and (receipt_id is None or receipt["id"] == receipt_id)
        require(component is not None, "The fixture receipt index exceeded the key depth")
        leaf /= f"{component:02x}"


def prepare_client(work, rb, env, mailbox, role):
    commands = work / "bin"
    commands.mkdir(mode=0o700)
    launcher = commands / "rb"
    binary = shlex.quote(str(rb))
    marker = shlex.quote(str(work / "candidate-retry"))
    block_settlement = shlex.quote(str(work / "block-settlement"))
    settlement_observed = shlex.quote(str(work / "settlement-observed"))
    before_dispatch = shlex.quote(str(work / "block-before-dispatch"))
    after_dispatch = shlex.quote(str(work / "block-after-dispatch"))
    dispatch_observed = shlex.quote(str(work / "dispatch-observed"))
    launcher.write_text(f'''#!/bin/sh
if [ "$1:$2:$5" = 'mailbox:wake:candidates' ] && (set -C; : > {marker}) 2>/dev/null; then
    exit 75
fi
if [ "$1:$2:$5:${{10}}" = 'mailbox:wake:receipt:settle' ] && [ -f {block_settlement} ]; then
    : > {settlement_observed}
    exit 75
fi
if [ "$1:$2:$5:${{10}}" = 'mailbox:wake:receipt:start-dispatch' ]; then
    if [ -f {before_dispatch} ]; then
        : > {dispatch_observed}
        exit 75
    fi
    if [ -f {after_dispatch} ]; then
        {binary} "$@" >/dev/null || exit $?
        : > {dispatch_observed}
        exit 75
    fi
fi
exec {binary} "$@"
''')
    launcher.chmod(0o700)
    state = work / "mailbox"
    state.mkdir(mode=0o700)
    write_private(state / "state.json", {"version": 1, "threads": {}, "principals": {
        ROLE: {"id": role, "kind": "role", "tenant": f"ten_{uuid4()}"},
    }})
    env.update(PATH=f'{commands}{os.pathsep}{env["PATH"]}',
               REASONBRAID_CLI_STATE=str(state), REASONBRAID_SERVER=mailbox)
    return launcher


def exercise(binary, rb, work, env, mailbox, role, sender, requests, arrive, history):
    client = prepare_client(work, rb, env, mailbox, role)
    base = [str(client), "mailbox"]
    workspace = work / "workspace"
    scope = {"cwd": str(workspace), "mcpServers": []}
    patch = approval_policy(work)
    with acp(binary, work, env, patch, "baseline") as native:
        identity = native.call("session/new", scope)["sessionId"]
        native.session = identity
        initial = native.prompt("Initial ordinary prompt")
        provider_request(requests, "ordinary")
        native.completed(initial)
        native.call("session/close", {"sessionId": identity})

    grant_path = work / "wake.json"
    grant = {"role": ROLE, "session": identity, "senders": [sender], "kinds": ["question"],
             "since": timestamp(-60), "expiresAt": timestamp(300), "paused": False}
    write_private(grant_path, dict(grant, paused=True))
    config = {"role": ROLE, "session": identity, "workspace": str(workspace.relative_to(ROOT)),
              "grant": str(grant_path.relative_to(ROOT))}
    with patch.open("a") as output:
        output.write(f"    - id: rb-dsh-arrivals\n      name: {json.dumps(PAIRING.as_uri())}\n"
                     f"      config: {json.dumps(config)}\n")

    def run(*parts):
        result = subprocess.run([*base, *parts, "--as", ROLE], cwd=workspace, env=env,
                                text=True, capture_output=True, timeout=8)
        require(result.returncode == 0, f"The fixture CLI {parts[:2]} failed: {result.stderr[-1200:]}")
        return result.stdout

    def ledger():
        return dsh_receipt_state(work / "mailbox")[1]

    def settled(message_id, receipt_id=None):
        return settled_dsh_receipt(work / "mailbox", message_id, receipt_id)

    def receive(message_id):
        provider_request(requests, "wake")
        wait_for(lambda: settled(message_id), "the exact mailbox receipt to settle")
        no_provider_request(requests)

    @contextmanager
    def managed_listener(label):
        with process([*base, "listener", "run", "--activity", "quiet", "--as", ROLE], env,
                     work / f"listener-{label}.log", cwd=workspace) as listener:
            wait_for(lambda: json.loads(run("listener", "status", "--stream"))["stream"] == "ready",
                     "the actual managed listener to become ready")
            yield
            run("listener", "stop")
            require(listener.wait(timeout=8) == 0, "The managed listener did not stop normally")

    def resume(native):
        native.session = identity
        native.call("session/resume", {**scope, "sessionId": identity})

    def interrupt_dispatch(label, started):
        cut = work / f"block-{label}-dispatch"
        observed = work / "dispatch-observed"
        observed.unlink(missing_ok=True)
        cut.touch(mode=0o600)
        with acp(binary, work, env, patch, label, exit_status=-signal.SIGKILL) as native:
            resume(native)
            mail = arrive()
            wait_for(observed.is_file, f"the fixture cut {label} dispatch")
            no_provider_request(requests)
            native.child.kill()
        cut.unlink()
        receipt = ledger()["pending"]
        require(receipt and receipt["message_id"] == mail and receipt["dispatch_started"] is started,
                f"The expected durable dispatch state was lost {label} interruption")
        return receipt

    with managed_listener("original"):
        with acp(binary, work, env, patch, "paired") as native:
            resume(native)
            first = arrive()
            no_request_during_recheck(requests)
            write_private(grant_path, grant)
            receive(first)
            require((work / "candidate-retry").is_file(), "The listener did not retry the before-admission failure")

            awaiting_approval = []

            def deliver_while_held():
                awaiting_approval.append(arrive())
                no_request_during_recheck(requests)

            approval_hold(native, work, requests, deliver_while_held)
            receive(awaiting_approval[0])
            native.call("session/close", {"sessionId": identity})

    third = arrive()
    history.clear()
    with managed_listener("restarted"):
        with acp(binary, work, env, patch, "reopened", exit_status=-signal.SIGKILL) as native:
            resume(native)
            receive(third)
            require(history.is_set(), "The reopened mailbox wake lost the exact DSH conversation")
            with acp(binary, work, env, patch, "competing") as other:
                other.session = identity
                response = other.response(other.send("session/resume", {**scope, "sessionId": identity}))
                require("error" in response, "A second native runtime acquired the live DSH conversation")
                no_provider_request(requests)
            request_approval(native, requests)
            fourth = arrive()
            no_request_during_recheck(requests)
            native.child.kill()

        with acp(binary, work, env, patch, "interrupted") as native:
            resume(native)
            no_request_during_recheck(requests)
            require(not (workspace / "permission-canary").exists(), "The interrupted approval executed the tool")
            ordinary = native.prompt("Ordinary recovery")
            provider_request(requests, "ordinary")
            native.completed(ordinary)
            receive(fourth)
            native.call("session/close", {"sessionId": identity})

        cut = work / "block-settlement"
        cut.touch(mode=0o600)
        with acp(binary, work, env, patch, "before-settlement", exit_status=-signal.SIGKILL) as native:
            resume(native)
            fifth = arrive()
            provider_request(requests, "wake")
            wait_for((work / "settlement-observed").is_file, "the completed native wake to reach settlement")
            pending = ledger()["pending"]
            require(pending and pending["message_id"] == fifth, "The fifth wake lost its pending receipt")
            native.child.kill()
        cut.unlink()

        with acp(binary, work, env, patch, "replayed-settlement") as native:
            resume(native)
            wait_for(lambda: settled(fifth, pending["id"]), "the same retained wake receipt to settle")
            no_request_during_recheck(requests)
            receive(arrive())
            native.call("session/close", {"sessionId": identity})

        unused = interrupt_dispatch("before", False)
        with acp(binary, work, env, patch, "recovered-unused") as native:
            resume(native)
            receive(unused["message_id"])
            require(not settled(unused["message_id"], unused["id"]),
                    "DSH used the abandoned reservation instead of reserving again")
            native.call("session/close", {"sessionId": identity})

        uncertain = interrupt_dispatch("after", True)
        with acp(binary, work, env, patch, "retained-uncertain") as native:
            resume(native)
            no_request_during_recheck(requests)
            require(ledger()["pending"] == uncertain, "DSH released an uncertain dispatch after restart")
            native.call("session/close", {"sessionId": identity})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rb", type=Path, default=Path("target/debug/rb"))
    args = parser.parse_args()
    rb = (ROOT / args.rb).resolve(strict=True)
    require(rb.is_relative_to(ROOT) and os.access(rb, os.X_OK), "Use a checkout rb executable")
    binary = shutil.which("dsh")
    require(binary, "Install DeepSeek Harness before running the native control")
    parent = local_directory(ROOT, "target/dsh-mailbox-arrival-probe")
    role, sender = f"rol_{uuid4()}", f"rol_{uuid4()}"
    history = Event()
    with (TemporaryDirectory(prefix="run-", dir=parent) as scratch,
          provider_fixture(resumed_history=history, approval_call=APPROVAL_CALL) as (port, requests, _, _),
          mailbox_fixture(role, sender) as (mailbox, arrive, _)):
        work = Path(scratch)
        exercise(binary, rb, work, dsh_environment(work, port), mailbox, role, sender, requests,
                 arrive, history)
    print("DSH MAILBOX ARRIVAL: seven exact wakes settled and an uncertain dispatch stayed held")


if __name__ == "__main__":
    main()
