#!/usr/bin/env python3
"""Verify stock Pi wake through the managed mailbox and host supervisor."""

import argparse
from contextlib import ExitStack, contextmanager
from hashlib import sha256
import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import shlex
import shutil
import signal
import subprocess
import sys
from tempfile import mkdtemp
from threading import Event, Thread
from uuid import uuid4

from probe_codex_mailbox_wake import ROOT, WAKE, local_directory, mailbox_fixture, require, timestamp
from probe_coordinator_grant_wake import CoordinatorExchange
from probe_mailbox_host_supervisor import fixture_worktree, local_supervisor
from probe_owned_descendant import descendant_is_live, launch_descendant
from probe_pi_listener_exit import wait_for, write_json


ROLE = "fixture-pi-enrollment"
BASELINE = "Complete the isolated Pi baseline."


class Provider(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        if self.path != "/v1/chat/completions":
            self.send_error(404)
            return
        self.server.calls.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        self.server.requested.set()
        if not self.server.release.wait(25):
            self.send_error(504)
            return
        fields = {"id": "chatcmpl-fixture", "object": "chat.completion.chunk", "model": "fixture"}
        choices = [
            {"index": 0, "delta": {"role": "assistant", "content": "Fixture response."}, "finish_reason": None},
            {"index": 0, "delta": {}, "finish_reason": "stop"},
        ]
        stream = ("".join(f"data: {json.dumps(dict(fields, choices=[choice]))}\n\n" for choice in choices)
                  + "data: [DONE]\n\n").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(stream)))
        try:
            self.end_headers()
            self.wfile.write(stream)
        except (BrokenPipeError, ConnectionResetError):
            if not self.server.disconnect_expected.is_set():
                raise


def prepare(work, provider, mailbox, sender, tenant, session, *, follower_enabled, follower_role, retained, wake_kind):
    workspace = work / "workspace"
    private = fixture_worktree(workspace) if retained else work
    scope = workspace if retained else ROOT
    agent = private / "agent"
    extensions = workspace / ".pi/extensions"
    sessions = agent / "sessions"
    extensions.mkdir(parents=True)
    sessions.mkdir(parents=True)
    source = sessions / "original.jsonl"
    header = {"type": "session", "version": 3, "id": session, "cwd": str(workspace), "timestamp": timestamp()}
    write_json(source, header)
    write_json(agent / "models.json", {"providers": {"fixture": {
        "baseUrl": f"http://127.0.0.1:{provider.server_port}/v1", "api": "openai-completions",
        "apiKey": "fixture", "models": [{"id": "fixture"}],
    }}})
    write_json(agent / "settings.json", {"defaultProvider": "fixture", "defaultModel": "fixture",
                                         "defaultThinkingLevel": "off", "defaultProjectTrust": "always"})
    if follower_enabled:
        follower = ROOT / "crates/reasonbraid-cli/integrations/pi/mailbox.mjs"
        (extensions / "reasonbraid-mailbox.js").write_text(
            f"import mailbox from {json.dumps(str(follower))};\n"
            f"export default pi => mailbox(pi, {{ role: {json.dumps(follower_role)}, follow: true }});\n",
            encoding="utf-8",
        )
    profile = private / "onboarding.json"
    write_json(profile, {
        "server": mailbox, "tenant_id": tenant, "role": ROLE,
        "grant": {"session": session, "senders": [sender], "kinds": [wake_kind],
                  "since": timestamp(-60), "expiresAt": timestamp(300)},
        "recovery": {"agent_directory": str(agent.relative_to(scope)), "session_file": str(source.relative_to(scope))},
    })
    env = {
        "PATH": os.environ["PATH"], "NO_PROXY": "localhost,127.0.0.1",
        "TMPDIR": str(work), "TMP": str(work), "TEMP": str(work),
        "BUN_INSTALL_CACHE_DIR": str(work / "bun"), "XDG_CACHE_HOME": str(work / "cache"),
        "PI_CODING_AGENT_DIR": str(agent),
        "REASONBRAID_CLI_STATE": str((private / "cli").relative_to(scope)),
        "REASONBRAID_PI_ONBOARDING_PROFILE": str(profile.relative_to(scope)),
    }
    return workspace, source, profile, env


def seed_session(pi, workspace, source, env, provider, session):
    provider.release.set()
    result = subprocess.run(
        [pi, "--offline", "--approve", "--no-extensions", "--no-context-files", "--no-mcp", "--no-tools",
         "--session", str(source), "--print", BASELINE],
        cwd=workspace, env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=15,
    )
    require(result.returncode == 0, f"Could not seed the completed Pi session: {result.stderr[-1200:]}")
    records = [json.loads(line) for line in source.read_text(encoding="utf-8").splitlines()]
    require(records[0]["id"] == session and any(row["type"] == "message" for row in records[1:]),
            "The stock seed did not save its ordinary conversation")
    # Give the fixture the retained close that precedes a recovery launch.
    closed = {
        "type": "custom", "customType": "reasonbraid-mailbox-session-phase", "id": "e1f101c0",
        "parentId": records[-1]["id"], "timestamp": timestamp(),
        "data": {"version": 1, "session": session, "phase": "closed_idle", "ownerLease": True},
    }
    with source.open("a", encoding="utf-8") as history:
        print(json.dumps(closed, separators=(",", ":")), file=history)
    require(len(provider.calls) == 1 and BASELINE in json.dumps(provider.calls[0]),
            "The fixture provider did not receive the original ordinary turn")
    provider.calls.clear()
    provider.requested.clear()
    provider.release.clear()


def native_process(pid):
    result = subprocess.run(["ps", "-p", str(pid), "-o", "ppid=", "-o", "lstart="],
                            text=True, capture_output=True, timeout=2)
    return result.stdout.strip()


def fixture_child(launches, owner, source):
    pid_text, *arguments = wait_for(
        lambda: launches.is_file() and launches.read_text(encoding="utf-8").splitlines(),
        "the native fixture launch record",
    )
    require(pid_text.isdecimal() and int(pid_text) > 1, "The fixture supplied an invalid native PID")
    require(any(option == "--session" and value == str(source) for option, value in zip(arguments, arguments[1:])),
            "The fixture launch did not select the enrolled session file")
    pid = int(pid_text)
    process = native_process(pid)
    parent, _, started = process.partition(" ")
    require(started.strip() and parent == str(owner["worker"]["pid"]),
            f"The tracked fixture child {pid} is not a child of the enrolled mailbox worker")
    return pid, process


def refuse_contender(rb, pi, work, workspace, source, env):
    contender_env = dict(env, PATH=f"{rb.parent}{os.pathsep}{env['PATH']}")
    command = [pi, "--mode", "rpc", "--offline", "--approve", "--no-context-files", "--no-mcp",
               "--no-tools", "--session", str(source)]
    with (work / "contender.log").open("w+", encoding="utf-8") as output:
        with subprocess.Popen(command, cwd=workspace, env=contender_env, stdin=subprocess.PIPE,
                              stdout=output, stderr=subprocess.STDOUT) as contender:
            try:
                contender.wait(timeout=10)
            finally:
                if contender.poll() is None:
                    contender.kill()
        output.seek(0)
        notice = output.read()
    require("Another managed Pi process owns this session." in notice,
            f"The stock contender did not report the occupied session: {notice[-1200:]}")


def verify_relocation(cli, status, work, workspace, source, session):
    header_line, history = source.read_bytes().split(b"\n", 1)
    header = json.loads(header_line)
    former = work / "former-workspace"
    require(not former.exists(), "The relocation fixture's former workspace must be absent")
    # Recreate the saved header after a worktree move. All stock session history stays intact.
    header["cwd"] = str(former)
    archived = json.dumps(header).encode("utf-8") + b"\n" + history
    source.write_bytes(archived)
    before = status()
    require(before["stream"] == "ready" and before["pi_wake"]["retained_phase"] == "unavailable",
            "The old native workspace did not hold wake separately from the mailbox")

    prepared = json.loads(cli("wake", "pi-relocate-prepare", "--as", ROLE, timeout=40))
    relative = Path(prepared["session_file"])
    candidate = (ROOT / relative).resolve()
    require(prepared["state"] == "prepared" and not relative.is_absolute()
            and candidate.is_relative_to(work) and candidate != source,
            "Stock Pi did not prepare a distinct worktree-local session file")
    prepared_header, prepared_history = candidate.read_bytes().split(b"\n", 1)
    selected = json.loads(prepared_header)
    require(selected["id"] == session and selected["cwd"] == str(workspace) and prepared_history == history,
            "The stock Pi fork changed the original native identity or conversation history")
    require(source.read_bytes() == archived and status()["pi_wake"]["retained_phase"] == "unavailable",
            "Preparation changed the original session or adopted the candidate early")

    adopted = json.loads(cli("wake", "pi-relocate-adopt", "--as", ROLE))
    require(adopted == dict(prepared, state="adopted"), "Adoption selected a different native file")
    again = json.loads(cli("wake", "pi-relocate-adopt", "--as", ROLE))
    require(again == dict(prepared, state="already_current"), "The adoption retry changed the binding")
    after = status()
    require(after["pi_wake"]["retained_phase"] == "closed_idle" and after["stream"] == "ready"
            and after["owner"] == before["owner"] and source.read_bytes() == archived,
            "Adoption changed the source or mailbox, or lost the owned ordinary close")
    print("Stock Pi prepared and adopted the same conversation with its complete history and original listener.")


def probe(rb, pi, work, provider, mailbox, arrive, role_id, sender, tenant, session, *, mode, exchange=None,
          stop_instance=None):
    retained = mode in {"retained_repeat", "coordinator_wake"}
    follower_role = "fixture-refused-pi-role" if mode == "early_exit" else ROLE
    workspace, source, profile, env = prepare(work, provider, mailbox, sender, tenant, session,
                                              follower_enabled=mode != "unclaimed_owner", follower_role=follower_role,
                                              retained=retained, wake_kind="question" if exchange is None else "other")
    seed_session(pi, workspace, source, env, provider, session)
    launches = work / "native-launch.txt"
    descendant = work / "native-descendant.lock"
    if mode in {"unclaimed_owner", "interrupted_owner", "stopped_worker"}:
        commands = work / "bin"
        commands.mkdir()
        launcher = commands / "pi"
        capture = shlex.quote(str(launches.with_suffix(".pending")))
        sidecar = launch_descendant(descendant) if mode == "stopped_worker" else ""
        launcher.write_text(f'#!/bin/sh\nprintf "%s\\n" "$$" "$@" > {capture}\n'
                            f'mv {capture} {shlex.quote(str(launches))}\n'
                            f'{sidecar}'
                            f'exec {shlex.quote(pi)} "$@"\n', encoding="utf-8")
        launcher.chmod(0o700)
        env["PATH"] = f'{commands}{os.pathsep}{env["PATH"]}'

    def cli(*args, timeout=10, payload=None):
        result = subprocess.run([rb, "mailbox", *args], cwd=workspace, env=env, text=True,
                                input=payload, capture_output=True, timeout=timeout)
        require(result.returncode == 0, result.stderr.strip() or result.stdout)
        return result.stdout

    def status():
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", ROLE))

    def listener_stopped():
        observed = status()
        return (not observed["managed"] and not observed["owned"] and observed["owner"] is None
                and observed["stream"] is None and observed.get("supervisor_gap") is None)

    def receipt(*action):
        return json.loads(cli("wake", "--as", ROLE, "receipt", "--session", session, *action))

    def launcher_is(state):
        return status()["pi_wake"].get("launcher", {}).get("state") == state

    def queued(message):
        return any(row["message_id"] == message for row in json.loads(cli("inbox", "--as", ROLE, "--json"))["messages"])

    def finish_wake(message, count):
        provider.release.set()
        wait_for(lambda: launcher_is("exited"), "ordinary exit of the launched Pi process")
        finished = status()
        require(finished["pi_wake"]["launcher"]["successful"] and finished["pi_wake"]["retained_phase"] == "closed_idle",
                "The temporary Pi owner did not restore ordinary closure")
        require(finished["stream"] == "ready" and finished["owner"] == original["owner"],
                "The mailbox worker changed during the stock wake")
        require(receipt("status")["status"] == "idle", "The stock Pi wake left a pending reservation")
        settled = receipt("reserve", message)
        require(settled["status"] == "settled", "The exact arrival's receipt did not settle")
        require(len(provider.calls) == count, "The stock Pi owner made an unexpected number of requests")
        request = provider.calls[-1]
        prompt = next((entry["content"] for entry in reversed(request["messages"]) if entry["role"] == "user"), None)
        rendered = json.dumps(prompt)
        require(WAKE in rendered and BASELINE in json.dumps(request),
                "Stock Pi did not run the inbox check in the saved conversation")
        require(f"Wake receipt: {settled['receipt']['id']}" in rendered
                and message not in rendered and sender not in rendered,
                "The provider wake prompt lost its exact receipt or included mailbox routing metadata")
        records = [json.loads(line) for line in source.read_text(encoding="utf-8").splitlines()]
        require(records[0]["id"] == session and records[-1]["data"]["phase"] == "closed_idle",
                "Pi did not finish in the exact enrolled session file")

    state = profile.parent / "cli" / "state.json"
    registry = None
    supervisor = ExitStack()
    try:
        if retained:
            state.parent.mkdir(mode=0o700)
            write_json(state, {"version": 3, "principals": {
                ROLE: {"kind": "role", "id": role_id, "tenant": tenant, "server": mailbox},
            }, "threads": {}})
            saved_enrollment = state.read_bytes()
            require(listener_stopped(), "The prior enrollment already had a watcher")
            cli("listener", "save-wake-profile", "--as", ROLE, "--harness", "pi", "--profile",
                str(profile.relative_to(workspace)))
            del env["REASONBRAID_PI_ONBOARDING_PROFILE"]
            host_env = dict(env, PATH=f"{rb.parent}{os.pathsep}{env['PATH']}")
            command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                       "--worktree", "--saved-state-dir", str(state.parent.relative_to(workspace))]
            if exchange is not None:
                registry_path = work / "ownership"
                registry_path.mkdir(mode=0o700)
                registry = registry_path.relative_to(ROOT).as_posix()
                command.extend(("--ownership-state-dir", registry))
            supervisor.enter_context(local_supervisor(command, workspace, host_env, work / "host-recovery.log"))

            def adopted():
                observed = status()
                return observed if observed["stream"] == "ready" and observed["owner"] is not None else None

            original = wait_for(adopted, "host recovery of the saved Pi enrollment")
        elif stop_instance is not None:
            del env["REASONBRAID_PI_ONBOARDING_PROFILE"]
            cli("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--as", ROLE, "--save-only",
                payload=f"{role_id}\n")
            cli("listener", "save-wake-profile", "--as", ROLE, "--harness", "pi", "--profile",
                str(profile.relative_to(ROOT)))
            cli("listener", "start", "--as", ROLE)

            def adopted():
                observed = status()
                if observed["stream"] == "ready" and observed.get("pi_wake", {}).get("retained_phase") == "closed_idle":
                    return observed
                return None

            original = wait_for(adopted, "the attached Pi worker and saved profile")
        else:
            connected = cli("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--enroll", ROLE)
            require("Saved the host Pi wake grant" in connected, "Enrollment did not install the first host grant")
            original = status()
        require(original["stream"] == "ready" and original["pi_wake"]["retained_phase"] == "closed_idle",
                "The enrolled role did not expose a ready listener and its ordinary close")
        require(not provider.requested.is_set(), "The worker started Pi before an eligible arrival")

        if mode == "relocation":
            verify_relocation(cli, status, work, workspace, source, session)
            require(not provider.calls, "Relocation made a model request")
            return

        if mode == "rapid_exit":
            provider.release.set()
        if exchange is None:
            message = arrive()
        else:
            grant, _ = exchange.issue(work, rb, mailbox, env, cli, ROLE, ownership_registry=registry)
            wake = grant["wake"]
            require(wake["state"] == "observed" and wake["stream"] == "ready" and wake["owned"],
                    "The coordinator did not observe the recovered Pi listener")
            message = grant["delivery"]["notice_message"]
        if mode == "early_exit":
            wait_for(lambda: launcher_is("failed"), "an early stock Pi exit without a native lease", timeout=15)
            failed = status()
            require(failed["pi_wake"]["launcher"]["reason"] == "native_owner_unconfirmed"
                    and failed["pi_wake"]["retained_phase"] == "closed_idle"
                    and failed["stream"] == "ready" and failed["owner"] == original["owner"],
                    "An early Pi exit was reported as success or affected the ordinary ready watcher")
            require(not provider.calls and receipt("status")["status"] == "idle" and queued(message),
                    "The refused Pi recovery changed the queued arrival or reached the provider")
            print("A clean stock Pi exit before native ownership was reported as unconfirmed and retained its mail.")
            return

        if mode == "unclaimed_owner":
            wait_for(lambda: launcher_is("process_started"), "a stock Pi child without a follower")
            pid, _ = fixture_child(launches, original["owner"], source)
            wait_for(lambda: launcher_is("failed"), "the native ownership startup deadline", timeout=40)
            failed = status()
            require(failed["pi_wake"]["launcher"]["reason"] == "native_owner_unconfirmed",
                    "The worker reported a different launch failure")
            wait_for(lambda: not native_process(pid), "the worker reaping its unclaimed native child")
            require(failed["stream"] == "ready" and failed["owner"] == original["owner"]
                    and failed["pi_wake"]["retained_phase"] == "closed_idle",
                    "The unclaimed start changed the listener or retained native closure")
            require(not provider.calls and receipt("status")["status"] == "idle" and queued(message),
                    "The unclaimed start consumed the queued message or reached the provider")
            print("Stock Pi without an owner claim hit the startup deadline, was reaped, and kept its mailbox ready.")
            return

        wait_for(provider.requested.is_set, "one stock Pi model request")
        if mode == "rapid_exit":
            lease = source.parent / ".reasonbraid-pi-owner" / sha256(session.encode()).hexdigest() / "state.json"
            wait_for(lambda: lease.is_file() and json.loads(lease.read_text()) is None,
                     "the stock Pi lease to be released before the supervisor polls")
            require(launcher_is("process_started"), "The rapid wake control did not release before live ownership observation")
            finish_wake(message, 1)
            require(queued(message), "The rapid wake lost the queued message")
            print("A rapid stock Pi wake exited after releasing its verified native lease between supervisor observations.")
            return

        wait_for(lambda: launcher_is("native_owner_confirmed"), "the worker's verified native Pi owner")
        pending = receipt("status")
        require(pending["status"] == "pending" and pending["receipt"]["message_id"] == message,
                "The stock Pi native owner did not reserve the exact arrival")
        if mode == "stopped_worker":
            pid, _ = fixture_child(launches, original["owner"], source)

            wait_for(lambda: descendant_is_live(descendant),
                     "the stock Pi recovery's deliberately live descendant")
            provider.disconnect_expected.set()
            if stop_instance is not None:
                stop_instance()
            else:
                stopped = json.loads(cli("listener", "stop", "--as", ROLE))
                require(stopped["stop_requested"], "The operator stop did not target the active mailbox worker")
            wait_for(listener_stopped, "explicit mailbox worker and supervisor cleanup")
            wait_for(lambda: not native_process(pid), "the worker reaping its Pi child before shutdown")
            retired_with_worker = not descendant_is_live(descendant)
            if not retired_with_worker:
                wait_for(lambda: not descendant_is_live(descendant),
                         "the time-limited test descendant to retire", timeout=22)
            require(retired_with_worker, "The worker reported shutdown with its Pi descendant still alive")
            if stop_instance is not None:
                require(receipt("status") == pending and len(provider.calls) == 1,
                        "Instance shutdown changed the pending Pi receipt or restarted its wake")
                return
            later = arrive()
            cli("listener", "reconcile", "--as", ROLE)
            require(listener_stopped(), "A queued arrival or reconciliation restarted the stopped listener")
            require(receipt("status") == pending and queued(message) and queued(later) and len(provider.calls) == 1,
                    "Stopping the mailbox changed its pending receipt, queued messages, or request count")
            print("Explicit listener stop reaped the stock Pi group and preserved its pending receipt and both queued messages.")
            return

        if mode == "interrupted_owner":
            child = fixture_child(launches, original["owner"], source)
            refuse_contender(rb, pi, work, workspace, source, env)
            require(launcher_is("native_owner_confirmed") and receipt("status") == pending,
                    "The contender changed native ownership or the pending receipt")
            require(fixture_child(launches, original["owner"], source) == child,
                    "The original fixture process changed before its planned interruption")
            pid, _ = child
            provider.disconnect_expected.set()
            os.kill(pid, signal.SIGKILL)
            wait_for(lambda: launcher_is("exited"), "observation of abrupt native departure")
            wait_for(lambda: not native_process(pid), "the worker reaping its interrupted native child")
            interrupted = status()
            require(interrupted["pi_wake"]["launcher"]["successful"] is False
                    and interrupted["pi_wake"]["retained_phase"] == "held",
                    "The interrupted Pi turn did not retain an uncertain session phase")
            require(interrupted["stream"] == "ready" and interrupted["owner"] == original["owner"],
                    "The Pi child interruption changed the mailbox worker")
            require(receipt("status") == pending and queued(message) and len(provider.calls) == 1,
                    "The interrupted turn changed its pending receipt, message, or request count")
            print("Stock Pi refused a contender and preserved the pending arrival after abrupt native departure.")
            return

        finish_wake(message, 1)
        if mode == "retained_repeat":
            provider.release.clear()
            provider.requested.clear()
            later = arrive()
            wait_for(provider.requested.is_set, "the second stock Pi model request from idle")
            wait_for(lambda: launcher_is("native_owner_confirmed"), "the worker's second verified native Pi owner")
            second = receipt("status")
            require(later != message and second["status"] == "pending" and second["receipt"]["message_id"] == later,
                    "The standing watcher did not reserve the exact second arrival")
            finish_wake(later, 2)
            require(queued(later), "Recurring stock Pi wake lost its second arrival")
        if retained:
            require(state.read_bytes() == saved_enrollment, "The wake changed the saved Pi enrollment")
        if exchange is None:
            require(queued(message), "Pi wake lost the original queued message")
        else:
            inbox = json.loads(cli("inbox", "--as", ROLE, "--json"))["messages"]
            require([(item["message_id"], item["kind"]) for item in inbox] == [(message, "other")],
                    "The coordinator grant did not remain the single exact queued arrival")
    finally:
        provider.release.set()
        try:
            supervisor.close()
        finally:
            if state.is_file():
                cli("listener", "stop", "--as", ROLE)
                wait_for(listener_stopped, "the fixture listener and supervisor to stop")
    if exchange is not None:
        print("The original coordinator grant woke the recovered Pi session once and remained queued after ordinary closure.")
    elif retained:
        print("The host adopted the saved Pi enrollment and the same watcher settled two stock Pi wakes across ordinary closes.")
    else:
        print("Stock Pi first enrollment launched and settled one wake with an exact native lease and ordinary close.")


@contextmanager
def pi_provider():
    with ThreadingHTTPServer(("127.0.0.1", 0), Provider) as provider:
        provider.calls = []
        provider.requested = Event()
        provider.release = Event()
        provider.disconnect_expected = Event()
        thread = Thread(target=provider.serve_forever)
        thread.start()
        try:
            yield provider
        finally:
            provider.release.set()
            provider.shutdown()
            thread.join()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--unclaimed-owner", action="store_const", const="unclaimed_owner", dest="mode",
                      help="verify a stock child without the trusted follower")
    mode.add_argument("--interrupted-owner", action="store_const", const="interrupted_owner", dest="mode",
                      help="verify competing and abruptly lost stock ownership")
    mode.add_argument("--stopped-worker", action="store_const", const="stopped_worker", dest="mode",
                      help="verify explicit listener stop during a pending stock wake")
    mode.add_argument("--relocation", action="store_const", const="relocation", dest="mode",
                      help="verify stock preparation and adoption after a work directory move")
    mode.add_argument("--retained-repeat", action="store_const", const="retained_repeat", dest="mode",
                      help="exercise consecutive native wakes from a previously saved enrollment")
    mode.add_argument("--coordinator-wake", action="store_const", const="coordinator_wake", dest="mode",
                      help="exercise native wake from a real coordinator grant after host recovery")
    mode.add_argument("--early-exit", action="store_const", const="early_exit", dest="mode",
                      help="verify a clean stock Pi exit before the native lease is held")
    mode.add_argument("--rapid-exit", action="store_const", const="rapid_exit", dest="mode",
                      help="verify native ownership survives a quick successful stock Pi wake")
    args = parser.parse_args()
    rb = ROOT / "target/debug/rb"
    pi = shutil.which("pi")
    require(os.access(rb, os.X_OK) and pi, "Build the checkout rb and install stock Pi")
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    exchange = CoordinatorExchange(role, sender, tenant) if args.mode == "coordinator_wake" else None
    os.umask(0o077)
    work = Path(mkdtemp(prefix="pi-enrolled-wake.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    with (pi_provider() as provider,
          mailbox_fixture(role, sender, enrollment=(ROLE, tenant),
                          on_request=exchange.handle if exchange is not None else None) as (mailbox, arrive, _)):
        probe(rb, pi, work, provider, mailbox, arrive, role, sender, tenant, str(uuid4()),
              mode=args.mode, exchange=exchange)


if __name__ == "__main__":
    main()
