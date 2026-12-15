#!/usr/bin/env python3
"""Stop real retained instances while managed native wake processes are in flight."""

import json
import os
from pathlib import Path
import shlex
import shutil
import stat
import subprocess
import sys
from tempfile import mkdtemp
from threading import Event
from uuid import uuid4

from probe_claude_mailbox_wake import provider_fixture as dsh_provider
from probe_codex_mailbox_wake import timestamp
from probe_dsh_host_mailbox_wake import ROLE as DSH_ROLE, probe as probe_dsh
from probe_dsh_mailbox_wake import APPROVAL_CALL, dsh_environment
from probe_local_instances import instance, listed, listening, process_fingerprint, receive_on_binding, require_private
from probe_multi_peer_mailbox import RB, ROOT, Peer, empty_inbox, local_directory, require, send_message, wait_for
from probe_owned_descendant import descendant_is_live, launch_descendant
from probe_pi_managed_mailbox_wake import ROLE as PI_ROLE, pi_provider, probe as probe_pi
from request_local_reload import reload_control


KIMI_ROLE = "fixture-kimi-enrollment"
KIMI_ACP = """
import json, os, pathlib, sys, time

pid, entered = map(pathlib.Path, sys.argv[1:3])
assert sys.argv[3:] == ['acp']
pid.write_text(str(os.getpid()))
for line in sys.stdin:
    request = json.loads(line)
    method = request['method']
    result = {}
    if method == 'initialize':
        result = {'protocolVersion': 1, 'agentInfo': {'name': 'Kimi Code CLI', 'version': '2.10.0'}}
    elif method == 'session/prompt':
        entered.touch()
        time.sleep(20)
        break
    elif method != 'session/resume':
        raise ValueError(method)
    print(json.dumps({'jsonrpc': '2.0', 'id': request['id'], 'result': result}), flush=True)
"""


def kimi_shutdown(work, receiver, sender, onboarding, arrive, stop):
    commands = work / "commands"
    home = receiver.state.parent / "kimi-home"
    for path in (commands, home):
        path.mkdir(mode=0o700)
    child_pid = work / "kimi.pid"
    prompt = work / "prompt-entered"
    descendant = work / "descendant.lock"
    wrapper = commands / "kimi"
    launcher = shlex.join([sys.executable, "-B", "-c", KIMI_ACP, str(child_pid), str(prompt)])
    wrapper.write_text(f'#!/bin/sh\n{launch_descendant(descendant)}exec {launcher} "$@"\n', encoding="utf-8")
    wrapper.chmod(0o700)
    receiver.env.update(PATH=f'{commands}{os.pathsep}{receiver.env["PATH"]}',
                        REASONBRAID_KIMI_LAUNCH_ID=str(uuid4()))
    session = "session_shutdown_fixture"
    receiver.mailbox("connect", onboarding, "--as", receiver.name, "--save-only", "--kimi-session", session,
                     payload=f"{receiver.role_id}\n")
    grant = {"role_id": receiver.role_id, "session_id": session, "senders": [sender.role_id],
             "kinds": ["question"], "since": timestamp(-60), "expires_at": timestamp(120),
             "kimi_home": str(home.relative_to(receiver.repository))}
    receiver.mailbox("wake", "kimi-configure", "--as", receiver.name, payload=json.dumps(grant))
    for event in ("SessionStart", "Stop", "SessionEnd"):
        receiver.mailbox("listener", "kimi-hook", "--as", receiver.name, payload=json.dumps({
            "hook_event_name": event, "client_type": "kimi_code_cli", "session_id": session,
            "cwd": str(receiver.workspace), "turn_id": 1, "finish_reason": "completed",
        }))
    receiver.mailbox("listener", "start", "--as", receiver.name)
    try:
        wait_for(receiver.ready, "the attached Kimi listener")
        message = arrive()
        wait_for(lambda: prompt.is_file() and descendant_is_live(descendant), "the stalled Kimi prompt")
        pid = int(child_pid.read_text())
        started = process_fingerprint(pid)
        require(started, "Kimi exited before the instance stop")
        parent = int(subprocess.check_output(["ps", "-p", str(pid), "-o", "ppid="], text=True, timeout=3))
        require(parent == receiver.status()["owner"]["worker"]["pid"], "Kimi did not belong to the attached worker")
        stop()
        require(process_fingerprint(pid) != started and not descendant_is_live(descendant),
                "Instance shutdown left a Kimi recovery process alive")
        status = receiver.status()
        require(not status["owned"] and status.get("supervisor_gap") is None,
                "Instance shutdown left a Kimi mailbox owner active")
        receipt = json.loads(receiver.mailbox("wake", "kimi-receipt", "prepare", "--as", receiver.name))
        require(receipt["status"] == "pending" and receipt["message_id"] == message,
                "Instance shutdown changed the pending Kimi wake")
    finally:
        receiver.stop()


def pi_shutdown(work, receiver, sender, _, arrive, stop):
    pi = shutil.which("pi")
    require(pi, "Install Pi to exercise stock Pi RPC recovery")
    with pi_provider() as provider:
        probe_pi(RB, pi, work, provider, receiver.origin, arrive, receiver.role_id, sender.role_id,
                 receiver.tenant_id, str(uuid4()), mode="stopped_worker", stop_instance=stop)


def dsh_shutdown(work, receiver, sender, _, arrive, stop):
    binary = shutil.which("dsh")
    require(binary, "Install DSH to exercise stock DSH ACP recovery")
    history = Event()
    with dsh_provider(resumed_history=history, approval_call=APPROVAL_CALL, hold_wake=True) as (port, requests, _, _):
        probe_dsh(binary, RB, work, dsh_environment(work, port), receiver.origin, receiver.role_id,
                  sender.role_id, receiver.tenant_id, requests, history, arrive, enrolled=True,
                  owner_lifecycle=False, frontend_binding=False, web_lifecycle=False, desktop_app=None,
                  stop_phase="wake", stop_instance=stop)


def retired_store(service):
    port, pg_port, *_ = service
    require(port not in listed() and not listening(port) and not listening(pg_port),
            "The retired fixture still has an active endpoint")
    store = ROOT / ".project-data/reasonbraid-local" / str(port)
    require_private(store, stat.S_ISDIR)
    shutil.rmtree(store)


def owned_service_processes(service):
    port, _, launcher, *_ = service
    runtime = reload_control(str(port)).parent
    data = ROOT / ".project-data/reasonbraid-local" / str(port) / "data"
    pid, recorded_data, *_ = (data / "postmaster.pid").read_text().splitlines()
    require(data == Path(recorded_data), "PostgreSQL reported a different retained data path")
    postgres = int(pid)
    rows = [line.split(maxsplit=2) for line in subprocess.check_output(
        ["ps", "-ax", "-o", "pid=", "-o", "ppid=", "-o", "command="], text=True, timeout=3,
    ).splitlines()]
    children = [(int(pid), int(parent), command) for pid, parent, command in rows]
    wrappers = [pid for pid, parent, command in children if parent == launcher
                and f"deploy/run_local_server.py {runtime / 'launcher-lifetime'} " in command]
    require(len(wrappers) == 1, "The selected launcher did not have one exact server wrapper")
    servers = [pid for pid, parent, command in children if parent == wrappers[0]
               and command.startswith(f"{runtime / 'rb-server'} ")]
    require(len(servers) == 1, "The selected wrapper did not own its exact serving binary")
    core = [launcher, postgres, wrappers[0], servers[0]]
    running = {pid: process_fingerprint(pid) for pid in core}
    require(all(running.values()), "An instance core process was absent before stop")
    for pid, parent, _ in children:
        if parent == postgres and (started := process_fingerprint(pid)):
            running[pid] = started
    return running


def exercise():
    os.umask(0o077)
    work = Path(mkdtemp(prefix="wake-shutdown-", dir=local_directory(ROOT, "target")))
    print(f"Shutdown trial: {work.relative_to(ROOT)}", flush=True)
    with instance() as sibling:
        survivor = Peer(work, "sibling-recipient", sibling[3])
        correspondent = Peer(work, "sibling-sender", sibling[3])
        survivor.mailbox("listener", "start", "--as", survivor.name)
        try:
            registration = wait_for(survivor.ready, "the continuing sibling listener")
            for name, role, run in (("Kimi", KIMI_ROLE, kimi_shutdown), ("Pi", PI_ROLE, pi_shutdown),
                                    ("DSH", DSH_ROLE, dsh_shutdown)):
                case = work / name.lower()
                native = case / "native"
                native.mkdir(parents=True, mode=0o700)
                with instance() as selected:
                    receiver = Peer(case, role, selected[3])
                    sender = Peer(case, "fixture-sender", selected[3])
                    interrupted = None

                    def arrive():
                        nonlocal interrupted
                        require(interrupted is None, "The shutdown case unexpectedly queued a second wake")
                        interrupted = send_message(sender, receiver, body=f"{name} work interrupted by instance shutdown.")
                        return interrupted[0]

                    def stop():
                        port = selected[0]
                        locator = ROOT / ".project-data/reasonbraid-local" / str(port) / "reload.locator"
                        require(locator.is_file(), "The selected instance was absent before stop")
                        owned = owned_service_processes(selected)
                        with subprocess.Popen([RB, "instance", "stop", str(port)], cwd=ROOT, stdin=subprocess.DEVNULL,
                                              text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as request:
                            wait_for(lambda: not locator.exists(), "teardown of the selected instance to begin")
                            require(request.poll() is None, "The stop returned before the concurrent mailbox check")
                            fresh = send_message(correspondent, survivor, body=f"Keep working during {name} shutdown.")
                            receive_on_binding(survivor, survivor.name, correspondent, fresh)
                            empty_inbox(survivor)
                            stdout, stderr = request.communicate(timeout=50)
                            require(request.returncode == 0 and "ReasonBraid stopped." in stdout,
                                    f"Could not confirm {name} instance shutdown. {stderr.strip()}")
                        require(survivor.ready() == registration, "The sibling changed its original listener")
                        wait_for(lambda: all(process_fingerprint(pid) != started for pid, started in owned.items()),
                                 "the exact launcher, server wrapper, server and PostgreSQL processes to exit")

                    run(native, receiver, sender, selected[3], arrive, stop)
                require(interrupted is not None, "The fixture did not send its interrupted question")
                with instance(restart=selected[:2]) as recovered:
                    require(recovered[3] == selected[3], "Retained restart changed the selected tenant")
                    receive_on_binding(receiver, receiver.name, sender, interrupted)
                    empty_inbox(receiver)
                retired_store(selected)
                print(f"{name} shutdown retired its recovery group, kept the sibling active, and preserved exact queued mail.",
                      flush=True)
        finally:
            survivor.stop()
    retired_store(sibling)
    shutil.rmtree(work)


if __name__ == "__main__":
    exercise()
