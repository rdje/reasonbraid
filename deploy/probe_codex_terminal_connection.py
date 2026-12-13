#!/usr/bin/env python3
"""Observe the stock Codex client's paired App Server connection in isolation."""

import argparse
from contextlib import ExitStack, contextmanager, suppress
from datetime import datetime, timezone
from itertools import count
import json
import os
from pathlib import Path
from queue import Queue
import shutil
import signal
import socket
from socketserver import BaseRequestHandler, ThreadingUnixStreamServer
import subprocess
import sys
from tempfile import mkdtemp
from threading import Event, Thread
from uuid import uuid4

from probe_codex_mailbox_wake import (
    ROOT, WAKE, app_server, isolate_codex, local_directory, mailbox_fixture, prepare_probe, process, provider_fixture,
    provider_posts, require, response_stream, terminal_provider_fixture, timestamp,
)
from probe_codex_terminal_lifecycle import seed, type_line, wait_for_history
from probe_coordinator_grant_wake import CoordinatorExchange, verify_ended_launch
from probe_mailbox_host_supervisor import fixture_worktree, local_supervisor
from probe_native_capacity_gate import pause_at_idle
from probe_pi_listener_exit import terminal, wait_for
from probe_wake_receipts import codex_settled_messages


THREAD_METHODS = {"thread/resume", "thread/start", "thread/fork", "thread/unsubscribe"}
TURN_EVENTS = {"turn/started", "turn/completed"}


class Frames:
    def __init__(self):
        self.buffer = bytearray()
        self.handshake = True

    def append(self, data):
        self.buffer.extend(data)
        if self.handshake:
            boundary = self.buffer.find(b"\r\n\r\n")
            if boundary < 0:
                return
            del self.buffer[:boundary + 4]
            self.handshake = False
        while len(self.buffer) >= 2:
            first, second = self.buffer[:2]
            size = second & 127
            offset = 2
            if size >= 126:
                offset += 2 if size == 126 else 8
                if len(self.buffer) < offset:
                    return
                size = int.from_bytes(self.buffer[2:offset], "big")
            masked = second & 128
            start = offset + (4 if masked else 0)
            if len(self.buffer) < start + size:
                return
            payload = self.buffer[start:start + size]
            if masked:
                key = self.buffer[offset:start]
                payload = bytes(byte ^ key[index % 4] for index, byte in enumerate(payload))
            del self.buffer[:start + size]
            yield first & 15, payload


def observe(frames, data, records, connection, direction):
    for opcode, payload in frames.append(data):
        if opcode == 8:
            code = int.from_bytes(payload[:2], "big") if len(payload) >= 2 else None
            records.append({"connection": connection, "from": direction, "close": True, "code": code})
        elif opcode == 1:
            try:
                frame = json.loads(payload)
            except (UnicodeError, ValueError):
                continue
            if not isinstance(frame, dict):
                continue
            method = frame.get("method")
            if direction == "terminal" and isinstance(method, str) and method in THREAD_METHODS:
                params = frame.get("params") or {}
                selected = {key: params[key] for key in ("threadId", "cwd") if key in params}
                records.append({"connection": connection, "from": direction, "method": method,
                                "id": frame.get("id"), **selected})
            elif direction == "server" and isinstance(method, str) and method in TURN_EVENTS:
                params = frame.get("params") or {}
                turn = params.get("turn") or {}
                records.append({"connection": connection, "from": direction, "method": method,
                                "threadId": params.get("threadId"), "turnId": turn.get("id"),
                                "state": turn.get("status")})
            elif direction == "server" and "id" in frame and "method" not in frame:
                request = next((entry for entry in records if entry.get("method") in THREAD_METHODS
                                and entry["connection"] == connection and entry.get("id") == frame["id"]), None)
                result = frame.get("result") or {}
                thread = result.get("thread") if isinstance(result, dict) else None
                if request and isinstance(thread, dict):
                    status = thread.get("status")
                    records.append({"connection": connection, "from": direction, "id": frame["id"],
                                    "threadId": thread.get("id"), "cwd": thread.get("cwd"),
                                    "state": status.get("type") if isinstance(status, dict) else None})


@contextmanager
def terminal_connection(endpoint, backend, records):
    connections = count(1)

    def forward(source, destination, connection, direction):
        frames = Frames()
        try:
            while data := source.recv(65536):
                observe(frames, data, records, connection, direction)
                destination.sendall(data)
        except (BrokenPipeError, ConnectionResetError):
            pass
        finally:
            with suppress(OSError):
                destination.shutdown(socket.SHUT_WR)
            records.append({"connection": connection, "from": direction, "eof": True})

    class Handler(BaseRequestHandler):
        def handle(self):
            connection = next(connections)
            with socket.socket(socket.AF_UNIX) as upstream:
                try:
                    upstream.connect(str(backend))
                except (ConnectionRefusedError, FileNotFoundError):
                    # A reconnect after the isolated App Server is killed has no upstream.
                    records.append({"connection": connection, "from": "server", "unavailable": True})
                    return
                sender = Thread(target=forward, args=(self.request, upstream, connection, "terminal"))
                sender.start()
                try:
                    forward(upstream, self.request, connection, "server")
                finally:
                    sender.join(timeout=5)
                    require(not sender.is_alive(), "The isolated terminal connection did not drain")

    with ThreadingUnixStreamServer(str(endpoint), Handler) as server:
        worker = Thread(target=server.serve_forever)
        worker.start()
        try:
            yield
        finally:
            server.shutdown()
            worker.join()
            endpoint.unlink()


def thread_result(records, method, workspace, *, requested=None):
    for request in records:
        if request.get("method") != method or (requested and request.get("threadId") != requested):
            continue
        for result in records:
            if (result["from"] == "server" and result["connection"] == request["connection"]
                    and result.get("id") == request["id"] and result.get("cwd") == str(workspace)
                    and (requested is None or result.get("threadId") == requested)):
                return result
    return None


def probe(codex, work, port, requests):
    workspace = work / "workspace"
    workspace.mkdir(mode=0o700)
    env = dict(isolate_codex(work, port), TERM="xterm-256color")
    state = work / "codex" / "config.toml"
    with state.open("a", encoding="utf-8") as settings:
        print(f'\n[projects.{json.dumps(str(ROOT))}]\ntrust_level = "untrusted"', file=settings)
    backend = work / "s"
    endpoint = work / "c"
    with app_server(codex, env, work, backend, "paired-server") as daemon:
        session = seed(codex, workspace, backend, env)
        baseline = len(requests)
        args = [codex, "resume", "--remote", f"unix://{endpoint}", "--no-alt-screen", session]
        for case in ("exit", "quit", "switch", "abrupt", "server-loss"):
            records = []
            transcript = work / f"{case}.tty"
            with terminal_connection(endpoint, backend, records):
                with terminal(args, env, transcript, cwd=workspace) as tui:
                    wait_for_history(tui, transcript)
                    paired = wait_for(lambda: thread_result(records, "thread/resume", workspace, requested=session),
                                      "the exact thread/resume result", tui)
                    if case == "switch":
                        type_line(tui, "/new")
                        new = wait_for(lambda: thread_result(records, "thread/start", workspace),
                                       "a different active Codex thread", tui)
                        require(new["threadId"] != session, "The active thread did not switch")
                    if case == "server-loss":
                        daemon.kill()
                        daemon.wait(timeout=5)
                        wait_for(lambda: any(event["from"] == "server" and event.get("eof") for event in records),
                                 "the App Server connection loss", tui)
                        if tui.process.poll() is None:
                            type_line(tui, "/quit")
                    elif case == "abrupt":
                        tui.kill_group()
                    else:
                        type_line(tui, f"/{case if case != 'switch' else 'quit'}")
                    wait_for(lambda: tui.process.poll() is not None, f"native {case} completion", tui)
                    if case != "server-loss":
                        require(tui.process.returncode == (-signal.SIGKILL if case == "abrupt" else 0),
                                f"Unexpected process outcome for {case}")
            if case != "server-loss":
                require(daemon.poll() is None, "The client departure stopped the persistent App Server")
            connection = [event for event in records if event["connection"] == paired["connection"]]
            departed = [event for event in connection if event.get("method") == "thread/unsubscribe"]
            closing = [event for event in connection if event["from"] == "terminal" and event.get("close")]
            if case in ("exit", "quit", "switch"):
                require(len(closing) == 1 and closing[0]["code"] in (None, 1000), "Expected a terminal close frame")
                require(any(event["threadId"] == session and connection.index(event) < connection.index(closing[0])
                            for event in departed), "Expected the original thread's unsubscribe before terminal close")
                if case == "switch":
                    require(connection.index(new) < connection.index(departed[0]),
                            "The thread switch did not precede the old thread's unsubscribe")
                else:
                    require(not any(event.get("method") in {"thread/start", "thread/fork"} for event in connection),
                            "The paired terminal changed threads before exit")
            else:
                require(not closing and not departed, f"{case} looked like a deliberate terminal exit")
        print("Codex reattached the exact saved thread and worktree without a model prompt.")
        print("Both terminal exit aliases sent an exact unsubscribe and a client close. A thread switch also unsubscribed the old thread.")
        print("Abrupt terminal loss and App Server loss produced no terminal close or unsubscribe on the paired connection.")
        require(len(requests) == baseline, "Reattaching without a prompt requested model work")


def linked_probe(codex, rb, work, port, requests):
    role, sender, tenant = f"rol_{uuid4()}", f"rol_{uuid4()}", f"ten_{uuid4()}"
    with mailbox_fixture(role, sender, enrollment=("wake-probe", tenant)) as (mailbox, arrive, _):
        grant, env = prepare_probe(codex, work, port, mailbox, role, sender, tenant=tenant)
        workspace = work / "workspace"
        native = work / "codex"
        env.update(TERM="xterm-256color", PATH=str(codex.parent) + os.pathsep + env["PATH"])
        with (native / "config.toml").open("a", encoding="utf-8") as settings:
            print(f'\n[projects.{json.dumps(str(ROOT))}]\ntrust_level = "untrusted"', file=settings)
        grant["paused"] = True
        session = grant["pairing"]["thread_id"]
        selected = ["--as", "wake-probe"]
        base = [rb, "mailbox"]
        catalog = work / "linked-host-catalog.json"
        catalog.write_text(json.dumps({"enrollments": [{
            "working_directory": workspace.relative_to(ROOT).as_posix(),
            "state_directory": (work / "mailbox").relative_to(ROOT).as_posix(),
            "role": "wake-probe",
            "native_session": f"codex:{session}",
        }]}), encoding="utf-8")
        catalog_env = {**env, "PATH": f"{rb.parent}{os.pathsep}{env['PATH']}"}

        def run(*parts, data=None):
            child = subprocess.run([*base, *parts, *selected], cwd=workspace, env=env, input=data,
                                   text=True, capture_output=True, timeout=15)
            require(child.returncode == 0, f"The paired Codex control failed: {child.stderr}")
            return child.stdout

        def status():
            return json.loads(run("listener", "status", "--stream", "--owner"))

        def verify_catalog(compliance, supervision, lifecycle):
            result = subprocess.run([sys.executable, "-B", "deploy/supervise_mailboxes.py", "--check-health",
                                     "--catalog", catalog.relative_to(ROOT).as_posix()],
                                    cwd=ROOT, env=catalog_env, text=True, capture_output=True, timeout=15)
            healthy = compliance == "healthy"
            require(result.returncode == (0 if healthy else 1),
                    f"The Codex catalog did not report the expected {compliance} result: {result.stderr}")
            row, = json.loads(result.stdout)["enrollments"]
            require(row["ok"] == healthy and row["role"] == "wake-probe" and session not in result.stdout
                    and row["native_pairing"]["state"] == "matching" and row["supervision"]["state"] == supervision
                    and row["lifecycle"]["state"] == lifecycle and row["compliance"]["state"] == compliance,
                    f"Unexpected lifecycle or compliance in the Codex catalog: {row}")

        def ready(previous=None):
            report = status()
            registration = ((report.get("owner") or {}).get("worker") or {}).get("registration")
            return registration if report["stream"] == "ready" and registration != previous else None

        def released(registration):
            report = status()
            return not report["owned"] and report.get("session_exit") == {
                "registration": registration, "native": {"harness": "codex", "session": session},
            }

        def gap():
            report = status()
            if not report["owned"]:
                return report.get("supervisor_gap")
            return None

        def drained():
            report = status()
            return not report["owned"] and report.get("supervisor_gap") is None

        def leave(tui, alias):
            type_line(tui, alias)
            wait_for(lambda: tui.process.poll() is not None, f"the adopted terminal's {alias}", tui)
            require(tui.process.returncode == 0, f"The adopted terminal failed on {alias}")

        command = [*base, "listener", "codex-terminal", *selected]
        baseline = len(requests)
        endpoint = Path(grant["pairing"]["socket"])
        with app_server(codex, env, work, endpoint, "linked-daemon") as daemon:
            run("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--save-only", data=f"{role}\n")
            run("wake", "codex-configure", "--daemon-state", str(native.relative_to(ROOT)), data=json.dumps(grant))
            supervisor_args = [*base, "listener", "supervise", "--activity", "quiet", *selected]
            with process(supervisor_args, env, work / "linked-listener.log", cwd=workspace) as supervisor:
                try:
                    initial = wait_for(ready, "the initial enrolled listener")
                    trace = work / "linked-abrupt.tty"
                    with terminal(command, env, trace, cwd=workspace) as tui:
                        wait_for_history(tui, trace)
                        tui.kill_group()
                        tui.process.wait(timeout=5)
                    require(ready() == initial, "Abrupt client loss stopped the listener")
                    verify_catalog("healthy", "supervised", "clear")

                    trace = work / "linked-exit.tty"
                    with terminal(command, env, trace, cwd=workspace) as tui:
                        wait_for_history(tui, trace)
                        worker = status()["owner"]["worker"]
                        parent = subprocess.check_output(["ps", "-o", "ppid=", "-p", str(worker["pid"])], text=True)
                        require(int(parent.strip()) == supervisor.pid and worker["registration"] == initial,
                                "Only the fixture's original worker can be stopped for this check")
                        supervisor.send_signal(signal.SIGSTOP)
                        try:
                            os.kill(worker["pid"], signal.SIGKILL)
                            observed = wait_for(gap, "the exact Codex listener supervisor gap", tui)
                            require(observed["last_worker_registration"] == initial,
                                    "The Codex listener gap lost its original worker identity")
                            departed = observed["generation"]
                            leave(tui, "/exit")
                            require(released(departed), "Codex /exit did not retain the supervisor gap")
                            queued = arrive()
                            require(released(departed), "Mail arrival displaced Codex's intentional exit")
                        finally:
                            supervisor.send_signal(signal.SIGCONT)
                    require(supervisor.wait(timeout=8) == 0 and released(departed),
                            "The supervisor restarted a worker after the retained Codex departure")
                    verify_catalog("intentional_exit", "absent", "expected_session_exit")

                    trace = work / "linked-quit.tty"
                    with terminal(command, env, trace, cwd=workspace) as tui:
                        wait_for_history(tui, trace)
                        replacement = wait_for(lambda: ready(initial), "the paired listener on quiet Codex return", tui)
                        verify_catalog("healthy", "supervised", "clear")
                        inbox = json.loads(run("inbox", "--json"))
                        require(queued in [message["message_id"] for message in inbox["messages"]],
                                "The reopened Codex mailbox lost its queued message")
                        leave(tui, "/quit")
                    wait_for(lambda: released(replacement), "the replacement listener's retained exit")
                    verify_catalog("intentional_exit", "absent", "expected_session_exit")
                    require(daemon.poll() is None and len(requests) == baseline,
                            "The terminal lifecycle stopped its App Server or started model work")
                finally:
                    run("listener", "stop")
                    wait_for(drained, "the fixture listener and supervisor to stop")
    print("The linked Codex terminal restored queued mail and kept verified exit outside the catalog reminder state.")


def enrolled_wake_probe(codex, rb, work, port, requests, *, retained=False, coordinator_wake=None, busy_responses=None):
    name = "wake-probe"
    role, sender, tenant = f"rol_{uuid4()}", f"rol_{uuid4()}", f"ten_{uuid4()}"
    coordinated = coordinator_wake is not None
    missing_profile = coordinator_wake == "missing-profile"
    watch_wake = coordinator_wake == "dispatcher"
    check_in = coordinator_wake == "check-in"
    end_state = coordinator_wake if coordinator_wake in {"released", "overdue"} else None
    held_for_pause = coordinator_wake == "paused" or watch_wake or end_state is not None
    exchange = CoordinatorExchange(role, sender, tenant) if coordinated else None
    workspace = work / "workspace"
    if retained and not coordinated:
        private, scope = fixture_worktree(workspace), workspace
    else:
        workspace.mkdir(mode=0o700)
        private, scope = work, ROOT
    state = private / "mailbox"
    snapshot = state / "state.json"
    profile = private / "onboarding.json"
    env = dict(isolate_codex(work, port), TERM="xterm-256color",
               REASONBRAID_CLI_STATE=str(state if coordinated else state.relative_to(scope)))
    with (work / "codex" / "config.toml").open("a", encoding="utf-8") as settings:
        print(f'\n[projects.{json.dumps(str(ROOT))}]\ntrust_level = "untrusted"', file=settings)
    backend, endpoint = private / "s", work / "c"

    def run(*parts, input_text=None):
        child = subprocess.run([rb, "mailbox", *parts], cwd=workspace, env=env,
                               input=input_text, text=True, capture_output=True, timeout=15)
        require(child.returncode == 0, f"The enrolled mailbox control failed: {child.stderr}")
        return child.stdout

    def status():
        return json.loads(run("listener", "status", "--stream", "--owner", "--harness", "--as", name))

    def drained():
        report = status()
        return not report["owned"] and report.get("supervisor_gap") is None

    def register_profile():
        run("listener", "save-wake-profile", "--as", name, "--harness", "codex",
            "--profile", str(profile.relative_to(scope)))

    def configure_pause(paused):
        grant = json.loads(profile.read_text(encoding="utf-8"))["grant"]
        grant["paused"] = paused
        grant["pairing"].update(role_id=role, workspace=str(workspace), socket=str(backend))
        run("wake", "codex-configure", "--as", name, input_text=json.dumps(grant))

    with (mailbox_fixture(role, sender, enrollment=(name, tenant),
                          on_request=exchange.handle if exchange is not None else None) as (mailbox, arrive, _),
          app_server(codex, env, work, backend, "enrolled-server")):
        session = seed(codex, workspace, backend, env)
        profile.write_text(json.dumps({
            "server": mailbox, "tenant_id": tenant, "role": name,
            "grant": {
                "pairing": {
                    "thread_id": session, "workspace": str(workspace.relative_to(scope)),
                    "socket": str(backend.relative_to(scope)),
                },
                "senders": [sender], "kinds": ["other" if coordinated else "question"],
                "since": timestamp(-60), "expires_at": timestamp(120),
            },
        }), encoding="utf-8")
        profile.chmod(0o600)
        if not retained:
            env["REASONBRAID_CODEX_ONBOARDING_PROFILE"] = str(profile.relative_to(scope))
        trace = work / "enrolled.tty"
        records = []
        args = [codex, "resume", "--remote", f"unix://{endpoint}", "--no-alt-screen", session]
        supervisor = ExitStack()
        finish_busy = Event() if busy_responses is not None else None
        try:
            with terminal_connection(endpoint, backend, records), terminal(args, env, trace, cwd=workspace) as tui:
                wait_for_history(tui, trace)
                paired = wait_for(lambda: thread_result(records, "thread/resume", workspace, requested=session),
                                  "the exact enrolled thread to attach", tui)
                require(paired["state"] == "idle", f"The paired thread reported {paired['state']!r}")
                require(all(WAKE not in row["body"] for row in provider_posts(requests)),
                        "The thread was prompted before mailbox arrival")

                if retained:
                    state.mkdir(mode=0o700)
                    snapshot.write_text(json.dumps({"version": 3, "principals": {
                        name: {"kind": "role", "id": role, "tenant": tenant, "server": mailbox},
                    }, "threads": {}}), encoding="utf-8")
                    snapshot.chmod(0o600)
                    saved_enrollment = snapshot.read_bytes()
                    require(drained(), "The prior enrollment already had a watcher")
                    if not missing_profile:
                        register_profile()
                    host_env = dict(env, PATH=f"{rb.parent}{os.pathsep}{env['PATH']}")
                    command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                               "--worktree", "--saved-state-dir", str(state.relative_to(scope))]
                    supervisor.enter_context(local_supervisor(command, scope, host_env, work / "host-recovery.log"))
                else:
                    connected = run("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--enroll", name)
                    require("Saved the host Codex wake grant" in connected, "Enrollment did not install the host grant")
                saved = json.loads(snapshot.read_text(encoding="utf-8"))["principals"][name]
                require((saved["id"], saved["tenant"], saved["server"]) == (role, tenant, mailbox),
                        "Enrollment saved a different mailbox binding")

                def ready_worker():
                    report = status()
                    return report if report["stream"] == "ready" and report["owner"] is not None else {}

                def watching():
                    report = ready_worker()
                    wake = report.get("codex_wake") or {}
                    return report if wake.get("state") == "watching" else None

                def route_missing():
                    report = ready_worker()
                    return report if report.get("automatic_wake") == "profile_required" else None

                def paused():
                    report = ready_worker()
                    wake = report.get("codex_wake") or {}
                    return report if wake.get("state") == "inactive" and wake.get("hold_reason") == "paused" else None

                if missing_profile:
                    ready = wait_for(route_missing, "a ready Codex mailbox with no wake profile", tui)
                else:
                    ready = wait_for(watching, "the ready enrolled Codex watcher", tui)
                if held_for_pause:
                    configure_pause(True)
                    wait_for(paused, "the exact active listener to report its wake pause", tui)
                if retained and not coordinated:
                    pause_at_idle("codex", session, ready["owner"]["worker"]["registration"])

                def paired_events(method, first):
                    return [event for event in records[first:] if event.get("method") == method
                            and event.get("threadId") == session and event["connection"] == paired["connection"]]

                busy_turn = None
                if finish_busy is not None:
                    busy_started = Event()
                    busy_from = len(records)

                    def respond_when_released():
                        busy_started.set()
                        require(finish_busy.wait(timeout=15), "The fixture never released its original busy turn")
                        return 200, "text/event-stream", response_stream(answer="The original fixture task is complete.")

                    busy_responses.put(respond_when_released)
                    type_line(tui, "Complete the ordinary fixture task when the provider responds.")
                    initial = wait_for(lambda: busy_started.is_set() and paired_events("turn/started", busy_from),
                                       "the original busy Codex turn", tui)
                    require(len(initial) == 1 and initial[0].get("turnId"), "Expected one original busy Codex turn")
                    busy_turn = initial[0]["turnId"]
                messages, turns = set(), set()
                arrival_count = 2 if check_in or (retained and not coordinated) else 1
                check_in_control = verify_check_in_release = None
                for position in range(arrival_count):
                    received_from = len(records)
                    sent_at = datetime.now(timezone.utc)
                    if exchange is None:
                        notice = arrive()
                    elif position == 1:
                        notice, verify_check_in_release = check_in_control()
                    else:
                        grant, check_in_control = exchange.issue(work, rb, mailbox, env, run, name,
                                                                 end_state=end_state, watch_wake=watch_wake,
                                                                 check_in=check_in)
                        notice, wake = grant["delivery"]["notice_message"], grant["wake"]
                        require(wake["state"] == "observed" and wake["stream"] == "ready" and wake["owned"],
                                "The grant diagnostic did not observe the live recipient listener")
                        if missing_profile:
                            require(wake.get("automatic_wake") == "profile_required",
                                    "The grant diagnostic lost the missing wake profile state")
                        elif held_for_pause:
                            require(wake["codex_wake"]["hold_reason"] == "paused",
                                    "The grant diagnostic lost the separate wake pause")
                    messages.add(notice)

                    def turn_events(method):
                        return [event for event in paired_events(method, received_from)
                                if busy_turn is None or event.get("turnId") != busy_turn]

                    if busy_turn is not None:
                        def thread_held():
                            report = status()
                            attempt = (report.get("codex_wake") or {}).get("last_attempt") or {}
                            return report if attempt.get("status") == "thread_held" else None

                        held = wait_for(thread_held, "the current grant wake waiting for the busy thread", tui)
                        require(held["stream"] == "ready" and held["owner"] == ready["owner"]
                                and not turn_events("turn/started") and not paired_events("turn/completed", busy_from),
                                "The grant wake interrupted the original turn or displaced its listener")
                        finish_busy.set()

                    if missing_profile or held_for_pause:
                        held = route_missing() if missing_profile else paused()
                        queued = json.loads(run("inbox", "--as", name, "--json"))["messages"]
                        tui.drain()
                        require(held and held["owner"] == ready["owner"]
                                and notice in {message["message_id"] for message in queued}
                                and not turn_events("turn/started"),
                                "The held wake changed listener ownership, lost mail or started the thread")
                        if missing_profile:
                            register_profile()
                        else:
                            configure_pause(False)

                    def settled():
                        report = status()
                        attempt = (report.get("codex_wake") or {}).get("last_attempt") or {}
                        if (attempt.get("status") == "waiting_for_mail"
                                and datetime.fromisoformat(attempt["at"]) >= sent_at
                                and turn_events("turn/completed")):
                            return report
                        return None

                    timeout = 40 if missing_profile else 10
                    finished = wait_for(settled, "the enrolled Codex wake to settle", tui, timeout=timeout)
                    require(finished["stream"] == "ready" and finished["owner"] == ready["owner"],
                            "The listener lost readiness or was replaced during wake")
                    started, completed = turn_events("turn/started"), turn_events("turn/completed")
                    require(len(started) == len(completed) == 1 and started[0]["turnId"]
                            and started[0]["turnId"] == completed[0]["turnId"] and completed[0]["state"] == "completed",
                            "The attached Codex thread did not complete exactly one wake turn per arrival")
                    turns.add(completed[0]["turnId"])
                    if end_state is not None:
                        verify_ended_launch(work, env, grant)
                    if busy_turn is not None:
                        finished_turns = paired_events("turn/completed", busy_from)
                        require([event["turnId"] for event in finished_turns] == [busy_turn, completed[0]["turnId"]]
                                and records.index(finished_turns[0]) < records.index(started[0]),
                                "The wake did not follow completion of the original turn")
                if verify_check_in_release is not None:
                    verify_check_in_release()
                require(any(WAKE in row["body"] for row in provider_posts(requests)),
                        "The stock thread did not execute the fixed inbox check")
                inbox = json.loads(run("inbox", "--as", name, "--json"))
                require(messages <= {entry["message_id"] for entry in inbox["messages"]},
                        "The enrolled wake lost queued mail")
                if retained:
                    observed = codex_settled_messages(state, session)
                    require(len(turns) == len(messages) == arrival_count and observed == messages
                            and snapshot.read_bytes() == saved_enrollment,
                            "Recurring Codex wake lost an exact receipt, turn or saved enrollment")
        finally:
            if finish_busy is not None:
                finish_busy.set()
            try:
                supervisor.close()
            finally:
                if snapshot.is_file():
                    run("listener", "stop", "--as", name)
                    wait_for(drained, "the enrolled fixture listener and supervisor to stop")
    if busy_responses is not None:
        print("The retried coordinator grant held during the original turn and settled one wake after it completed.")
    elif watch_wake:
        print("The dispatcher reported the same confirmed notice and paused Codex route in two fresh cycles.")
    elif check_in:
        print("The recurring coordinator recovered the due check-in receipt, woke the exact idle Codex thread once, and held a released launch.")
    elif end_state is not None:
        print(f"The exact {end_state} grant settled one inbox-check wake and held the late workload start.")
    elif coordinated:
        outcome = " after the host restored the wake route" if coordinator_wake != "ready" else ""
        print(f"The retried coordinator grant settled one wake in the exact attached Codex thread{outcome}.")
    elif retained:
        print("The same host-recovered Codex watcher settled two arrivals in the exact attached thread across idle returns.")
    else:
        print("CODEX-ENROLLED-WAKE: first host enrollment woke the attached idle thread once and kept its queued mail.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--codex", default=shutil.which("codex"))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--linked", action="store_true", help="exercise the rebuilt host-owned Codex terminal")
    mode.add_argument("--enrolled-wake", action="store_true", help="verify first host enrollment wakes stock Codex")
    mode.add_argument("--retained-wake", action="store_true", help="verify two stock Codex wakes after host recovery")
    mode.add_argument("--coordinator-wake", nargs="?", const="ready",
                      choices=("ready", "paused", "missing-profile", "busy", "released", "overdue", "dispatcher", "check-in"),
                      help="verify native wake from a coordinator grant or due check-in")
    args = parser.parse_args()
    require(args.codex is not None, "Install Codex or pass --codex")
    work = Path(mkdtemp(prefix="cx-", dir=local_directory(ROOT, "target")))
    print(f"Isolated diagnostics: {work.relative_to(ROOT)}", flush=True)
    codex = Path(args.codex).resolve()
    busy_responses = Queue() if args.coordinator_wake == "busy" else None
    provider = terminal_provider_fixture(busy_responses) if busy_responses is not None else provider_fixture()
    with provider as (port, requests):
        if args.linked or args.enrolled_wake or args.retained_wake or args.coordinator_wake:
            rb = ROOT / "target/debug/rb"
            require(os.access(rb, os.X_OK), "Build the checkout rb binary before the linked probe")
            if args.linked:
                linked_probe(codex, rb, work, port, requests)
            else:
                enrolled_wake_probe(codex, rb, work, port, requests,
                                    retained=args.retained_wake or args.coordinator_wake is not None,
                                    coordinator_wake=args.coordinator_wake, busy_responses=busy_responses)
        else:
            probe(codex, work, port, requests)


if __name__ == "__main__":
    main()
