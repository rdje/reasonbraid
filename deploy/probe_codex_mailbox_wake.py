#!/usr/bin/env python3
"""Verify the checkout wake watcher with an owned Codex daemon and local fixtures."""

import argparse
from contextlib import contextmanager
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from itertools import count
import json
import os
from pathlib import Path
from queue import Empty, Queue
from select import select
import shlex
import shutil
import signal
import socket
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event, Lock, Thread
from time import monotonic, sleep
from urllib.parse import parse_qs, urlsplit
from uuid import uuid4

from probe_owned_descendant import descendant_is_live, launch_descendant
from probe_wake_receipts import codex_settled_messages

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from probe_harness_startup import MODEL, provider_fixture, response_stream
from probe_harness_action_fixture import CALL_ID, function_response
from project_env import local_directory


WAKE = (
    "Check the ReasonBraid mailbox for newly arrived coordination messages "
    "and summarize what needs attention."
)
PRIVATE_MAIL = "synthetic mailbox text stays in the mailbox"


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def timestamp(shift=0):
    return (datetime.now(timezone.utc) + timedelta(seconds=shift)).isoformat()


@contextmanager
def mailbox_fixture(role, sender, *, enrollment=None, on_identity=None, on_request=None, port=0):
    subscribers = set()
    messages = []
    lock = Lock()
    stopping = Event()
    one_shot_ready = Event()

    def arrive(*, kind="question", body=PRIVATE_MAIL):
        message_id = f"msg_{uuid4().hex}"
        with lock:
            messages.insert(0, {
                "message_id": message_id, "sender_id": sender,
                "kind": kind, "created_at": timestamp(), "body": body,
            })
            publish_change()
        return message_id

    def publish_change():
        # The caller holds the lock that serializes changes to the inbox.
        for subscriber in subscribers:
            subscriber.put_nowait(b"event: mailbox_changed\ndata: {}\n\n")

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            if on_request is not None and on_request(self, arrive):
                return
            if self.headers.get("x-reasonbraid-principal") != role:
                self.send_error(403)
                return
            url = urlsplit(self.path)
            if url.path == "/v1/messages/events":
                self.stream("subscription_checks" not in parse_qs(url.query))
            elif url.path == "/v1/messages/identity" and enrollment is not None:
                if on_identity is not None:
                    on_identity(role)
                name, tenant = enrollment
                self.write_json({"name": name, "tenant_id": tenant, "principal_id": role})
            elif url.path in ("/v1/messages", "/v1/messages/metadata"):
                with lock:
                    page = messages if url.path == "/v1/messages" else [
                        {key: value for key, value in message.items() if key != "body"} for message in messages
                    ]
                    self.write_json({"messages": page, "next": None})
            elif url.path == "/v1/directory/mailbox-peers/resolve":
                self.write_json({"role_id": role})
            else:
                self.send_error(404)

        def stream(self, one_shot):
            notices = Queue()
            with lock:
                subscribers.add(notices)
            try:
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.end_headers()
                self.wfile.write(b"event: ready\ndata: {}\n\n")
                self.wfile.flush()
                if one_shot:
                    one_shot_ready.set()
                heartbeat_at = monotonic() + 10
                while not stopping.is_set():
                    remaining = heartbeat_at - monotonic()
                    if remaining <= 0:
                        notice = b"event: heartbeat\ndata: {}\n\n"
                        heartbeat_at = monotonic() + 10
                    else:
                        try:
                            notice = notices.get(timeout=min(0.1, remaining))
                        except Empty:
                            continue
                    self.wfile.write(notice)
                    self.wfile.flush()
            except (BrokenPipeError, ConnectionResetError):
                return
            finally:
                with lock:
                    subscribers.remove(notices)

        def do_POST(self):
            if on_request is not None and on_request(self, arrive):
                return
            if self.path == "/v1/enrollments" and enrollment is not None:
                name, tenant = enrollment
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                if request.get("name") == name and request.get("tenant_id") == tenant:
                    self.write_json({"kind": "role", "name": name, "tenant_id": tenant, "principal_id": role})
                else:
                    self.send_error(400)
                return
            if self.headers.get("x-reasonbraid-principal") != role:
                self.send_error(403)
                return
            with lock:
                for index, message in enumerate(messages):
                    message_id = message["message_id"]
                    if self.path == f"/v1/messages/{message_id}/ack":
                        messages.pop(index)
                        publish_change()
                        self.write_json({"message_id": message_id, "state": "acknowledged",
                                         "acknowledged_at": timestamp(), "replayed": False})
                        return
            self.send_error(404)

        def write_json(self, payload, status=200):
            body = json.dumps(payload).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    with ThreadingHTTPServer(("127.0.0.1", port), Handler) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}", arrive, one_shot_ready
        finally:
            stopping.set()
            server.shutdown()
            thread.join()


@contextmanager
def process(command, env, log, *, cwd=ROOT, interactive=False):
    pipe = subprocess.PIPE if interactive else subprocess.DEVNULL
    with log.open("wb") as errors, subprocess.Popen(
        command, cwd=cwd, env=env, stdin=pipe, stdout=pipe, stderr=errors, bufsize=0,
    ) as child:
        try:
            yield child
        except Exception:
            errors.flush()
            if log.stat().st_size:
                print(log.read_text(errors="replace")[-2000:], flush=True)
            raise
        finally:
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()


def send(child, payload):
    child.stdin.write(json.dumps(payload).encode() + b"\n")


def read_until(child, matches, description, timeout=15):
    deadline = monotonic() + timeout
    while monotonic() < deadline:
        readable, _, _ = select([child.stdout], [], [], max(0, deadline - monotonic()))
        if not readable:
            break
        line = child.stdout.readline()
        if not line:
            raise RuntimeError(f"Child ended while waiting for {description}")
        frame = json.loads(line)
        if matches(frame):
            return frame
    raise RuntimeError(f"Timed out waiting for {description}")


def accepts_connections(endpoint):
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(0.1)
        try:
            client.connect(str(endpoint))
        except (FileNotFoundError, ConnectionRefusedError, TimeoutError):
            return False
        return True


@contextmanager
def app_server(codex, env, work, endpoint, label, *, clear_closed_socket=True):
    if clear_closed_socket and endpoint.is_socket():
        endpoint.unlink()
    args = [codex, "app-server", "--listen", f"unix://{endpoint}"]
    with process(args, env, work / f"{label}.log", cwd=work / "workspace") as daemon:
        deadline = monotonic() + 10
        while not accepts_connections(endpoint) and daemon.poll() is None and monotonic() < deadline:
            sleep(0.02)
        require(accepts_connections(endpoint) and daemon.poll() is None, "Codex socket did not come up")
        yield daemon


def isolate_codex(work, provider, *, cooperative_wait=False):
    state = work / "codex"
    temporary = work / "temporary"
    state.mkdir(mode=0o700)
    temporary.mkdir(mode=0o700)
    # The cooperative fixture's native command must reach its loopback mailbox.
    sandbox = "workspace-write" if cooperative_wait else "read-only"
    network = '[sandbox_workspace_write]\nnetwork_access = true\n' if cooperative_wait else ""
    config = (
        f'model = "{MODEL}"\n'
        'model_provider = "reasonbraid-probe"\n'
        'approval_policy = "never"\n'
        f'sandbox_mode = "{sandbox}"\n'
        'cli_auth_credentials_store = "file"\n'
        'web_search = "disabled"\n'
        'check_for_update_on_startup = false\n'
        'project_root_markers = []\n'
        'project_doc_max_bytes = 0\n'
        f'{network}'
        '[analytics]\nenabled = false\n'
        '[feedback]\nenabled = false\n'
        '[features]\nhooks = false\napps = false\nplugins = false\n'
        'shell_snapshot = false\nenable_request_compression = false\n'
        '[model_providers.reasonbraid-probe]\n'
        'name = "ReasonBraid local fixture"\n'
        f'base_url = "http://127.0.0.1:{provider}/v1"\n'
        'wire_api = "responses"\n'
        'requires_openai_auth = false\n'
        'supports_websockets = false\n'
        'request_max_retries = 0\nstream_max_retries = 0\nstream_idle_timeout_ms = 5000\n'
    )
    (state / "config.toml").write_text(config)
    return {
        "PATH": os.defpath, "CODEX_HOME": str(state), "TMPDIR": str(temporary),
        "TMP": str(temporary), "TEMP": str(temporary), "NO_PROXY": "127.0.0.1,localhost",
        "HTTP_PROXY": "http://127.0.0.1:0", "HTTPS_PROXY": "http://127.0.0.1:0",
    }


def prepare_probe(codex, work, provider, mailbox, role, sender, *, cooperative_wait=False, tenant=None):
    endpoint = work / "s"
    workspace = work / "workspace"
    workspace.mkdir(mode=0o700)
    env = isolate_codex(work, provider, cooperative_wait=cooperative_wait)
    with app_server(codex, env, work, endpoint, "baseline"):
        seed = subprocess.run(
            [codex, "exec", "--remote", f"unix://{endpoint}", "--json", "synthetic baseline"],
            cwd=workspace, env=env, stdin=subprocess.DEVNULL, capture_output=True,
            text=True, timeout=25,
        )
        require(seed.returncode == 0, f"Could not seed the saved thread: {seed.stderr[-2000:]}")
        events = [json.loads(line) for line in seed.stdout.splitlines() if line.strip()]
        started = [event for event in events if event["type"] == "thread.started"]
        ended = [event for event in events if event["type"] == "turn.completed"]
        require(len(started) == len(ended) == 1, "Expected one completed baseline turn")
        thread = started[0]["thread_id"]

    state = work / "mailbox"
    state.mkdir(mode=0o700)
    snapshot = state / "state.json"
    snapshot.write_text(json.dumps({
        "version": 1, "threads": {}, "principals": {
            "wake-probe": {"id": role, "kind": "role", "tenant": tenant or f"ten_{uuid4()}"},
        },
    }))
    snapshot.chmod(0o600)
    grant = {
        "pairing": {
            "role_id": role, "thread_id": thread, "workspace": str(workspace), "socket": str(endpoint),
        },
        "senders": [sender], "kinds": ["question"],
        "since": timestamp(-60), "expires_at": timestamp(120),
    }
    return grant, dict(env, REASONBRAID_CLI_STATE=str(state), REASONBRAID_SERVER=mailbox)


def provider_posts(requests, expected_count=None):
    posts = [row for row in requests if row["method"] == "POST"]
    if expected_count is not None:
        require(len(posts) == expected_count,
                f"Expected {expected_count} synthetic provider requests, saw {len(posts)}")
    require(all(PRIVATE_MAIL not in row["body"] and not row["authorization_present"]
                for row in posts), "Unexpected mailbox text or authentication in provider requests")
    return posts


@contextmanager
def terminal_provider_fixture(responses):
    requests = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            if self.path != "/v1/responses":
                self.send_error(404)
                return
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 2 * 1024 * 1024:
                self.send_error(413)
                return
            requests.append({"method": "POST", "body": self.rfile.read(length).decode(),
                             "authorization_present": "Authorization" in self.headers})
            try:
                respond = responses.get_nowait()
            except Empty:
                status, content_type, body = 200, "text/event-stream", response_stream()
            else:
                status, content_type, body = respond()
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            try:
                self.end_headers()
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                # The controlled interruption can close the request first.
                pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            yield server.server_port, requests
        finally:
            server.shutdown()
            thread.join()


def probe(codex, rb, work, grant, watch_env, requests, arrive):
    endpoint = Path(grant["pairing"]["socket"])
    args = [rb, "mailbox", "wake", "codex-watch", "--as", "wake-probe"]
    with process(args, watch_env, work / "watcher.log", interactive=True) as watcher:
        send(watcher, grant)
        watcher.stdin.close()

        def observe(status):
            return read_until(watcher, lambda row: row.get("status") == status, status)

        observe("waiting_for_mail")
        with app_server(codex, watch_env, work, endpoint, "without-frontend"):
            observed = subprocess.run(
                [rb, "mailbox", "session-state", "wake-probe", "--as", "wake-probe", "--json"],
                cwd=ROOT, env=watch_env, input=json.dumps(grant["pairing"]),
                capture_output=True, text=True, timeout=10,
            )
            require(observed.returncode == 0, f"Could not read the saved thread: {observed.stderr}")
            require(json.loads(observed.stdout).get("reason") == "saved_only",
                    f"Expected an unloaded saved thread: {observed.stdout}")
            arrive()
            observe("submitted")
            observe("waiting_for_mail")

        arrive()
        observe("daemon_unavailable")
        with app_server(codex, watch_env, work, endpoint, "recovered"):
            observe("submitted")
            observe("waiting_for_mail")

    posts = provider_posts(requests, expected_count=3)
    require(all(WAKE in row["body"] for row in posts[1:]), "Expected the fixed wake input")
    print("CODEX-MAILBOX-WAKE: unloaded thread and recovered daemon each ran one inbox check")


def daemon_restart_probe(codex, rb, work, grant, env, requests, arrive):
    endpoint = Path(grant["pairing"]["socket"])
    args = [rb, "mailbox", "wake", "codex-watch", "--as", "wake-probe"]
    launched = [codex, "app-server", "--listen", f"unix://{endpoint}"]
    with process(args, env, work / "restart-watcher.log", interactive=True) as watcher:
        send(watcher, grant)
        watcher.stdin.close()

        def observe(status):
            read_until(watcher, lambda row: row.get("status") == status, status)

        def wake_and_settle():
            observe("submitted")
            observe("waiting_for_mail")

        observe("waiting_for_mail")
        with app_server(codex, env, work, endpoint, "before-normal-exit", clear_closed_socket=False) as daemon:
            before = endpoint.stat()
            duplicate = subprocess.run(launched, cwd=work / "workspace", env=env,
                                       stdin=subprocess.DEVNULL, capture_output=True, timeout=8)
            after = endpoint.stat()
            require(duplicate.returncode != 0, "A second launch did not refuse the live socket")
            require(daemon.poll() is None and (before.st_dev, before.st_ino) == (after.st_dev, after.st_ino),
                    "A second launch replaced the live daemon or its socket")
            arrive()
            wake_and_settle()
            daemon.terminate()
            daemon.wait(timeout=5)

        arrive()
        observe("daemon_unavailable")
        with app_server(codex, env, work, endpoint, "after-normal-exit", clear_closed_socket=False) as daemon:
            wake_and_settle()
            daemon.kill()
            daemon.wait(timeout=5)

        stale = endpoint.is_socket()
        arrive()
        observe("daemon_unavailable")
        with app_server(codex, env, work, endpoint, "after-crash", clear_closed_socket=False):
            wake_and_settle()

    posts = provider_posts(requests, expected_count=4)
    require(all(WAKE in row["body"] for row in posts[1:]), "Expected the fixed wake input")
    print(f"CODEX-DAEMON-RESTART: live owner kept, normal exit and crash recovered (stale_socket={stale})")


def managed_daemon_probe(codex, rb, work, grant, env, requests, arrive, *, stop_instance=None):
    endpoint = Path(grant["pairing"]["socket"])
    state = Path(env["CODEX_HOME"]).relative_to(ROOT)
    mailbox_state = Path(env["REASONBRAID_CLI_STATE"])
    session = grant["pairing"]["thread_id"]
    binary_dir = work / "bin"
    binary_dir.mkdir(mode=0o700)
    launches = work / "daemon-pids"
    daemon_log = work / "managed-daemon.log"
    attach_fixture = work / "attach-test-descendant"
    descendant = work / "daemon-descendant.lock"
    wrapper = binary_dir / "codex"
    wrapper.write_text(f'#!/bin/sh\nprintf "%s\\n" "$$" >> {shlex.quote(str(launches))}\n'
                       f'if [ -f {shlex.quote(str(attach_fixture))} ]; then\n'
                       + launch_descendant(descendant) + 'fi\n'
                       f'exec {shlex.quote(str(codex))} "$@" 2>> {shlex.quote(str(daemon_log))}\n')
    wrapper.chmod(0o700)
    env = dict(env, PATH=str(binary_dir) + os.pathsep + env["PATH"])
    base = [rb, "mailbox"]
    native_command = f"{codex} app-server --listen unix://{endpoint}"

    def run(*args, input=None):
        return subprocess.run(base + list(args) + ["--as", "wake-probe"], cwd=ROOT, env=env,
                              input=input, text=True, capture_output=True, timeout=5)

    def configure(paused, directory=state):
        return run("wake", "codex-configure", "--daemon-state", str(directory),
                   input=json.dumps(dict(grant, paused=paused)))

    def observed_pids():
        return [int(line) for line in launches.read_text().splitlines()] if launches.exists() else []

    def is_daemon(pid):
        result = subprocess.run(["ps", "-p", str(pid), "-o", "command="],
                                text=True, capture_output=True, timeout=2)
        return result.stdout.strip() == native_command

    def signal_daemon(pid, how):
        if is_daemon(pid):
            os.kill(pid, how)
            return True
        return False

    def wait_for(status_check, description):
        deadline = monotonic() + 16
        while monotonic() < deadline:
            status = run("listener", "status", "--stream", "--owner", "--harness")
            require(status.returncode == 0, f"Could not read managed status: {status.stderr}")
            report = json.loads(status.stdout)
            if status_check(report):
                return report
            sleep(0.1)
        native_error = daemon_log.read_text(errors="replace")[-1600:] if daemon_log.exists() else ""
        posts = len([row for row in requests if row["method"] == "POST"])
        native_state = run("session-state", "wake-probe", "--json", input=json.dumps(grant["pairing"]))
        raise RuntimeError(f"Timed out waiting for {description}. Last status: {status.stdout.strip()}. "
                           f"Native state: {native_state.stdout.strip() or native_state.stderr.strip()}. "
                           f"Fixture launches: {len(observed_pids())}. Provider requests: {posts}. {native_error}")

    def settled(expected, after, owner, messages):
        def exact(status):
            attempt = status.get("codex_wake", {}).get("last_attempt") or {}
            return (attempt.get("status") == "waiting_for_mail"
                    and datetime.fromisoformat(attempt["at"]) > after
                    and len([row for row in requests if row["method"] == "POST"]) == expected)
        report = wait_for(exact, f"managed wake {expected - 1} settlement")
        require(report["stream"] == "ready" and report["owner"] == owner,
                "A daemon restart replaced the original ready mailbox worker")
        require(codex_settled_messages(mailbox_state, session) == messages,
                "The paired Codex thread did not retain the exact settlements")

    invalid = configure(False, Path(".."))
    require(invalid.returncode != 0, "The host accepted a daemon state outside the worktree")
    unrelated = work / "unrelated-socket"
    unrelated.symlink_to(work / "unrelated-target")
    malformed = dict(grant, pairing=dict(grant["pairing"], socket=str(unrelated)))
    invalid = run("wake", "codex-configure", "--daemon-state", str(state), input=json.dumps(malformed))
    require(invalid.returncode != 0, "The host accepted an unrelated socket link")
    paused = configure(True)
    require(paused.returncode == 0, f"Could not configure managed wake: {paused.stderr}")
    args = base + ["listener", "run", "--as", "wake-probe"]
    try:
        with process(args, env, work / "managed-daemon-watcher.log"):
            ready = wait_for(lambda status: status["stream"] == "ready" and
                             (status.get("owner") or {}).get("worker") is not None, "ready managed listener")
            original_owner = ready["owner"]
            messages = {arrive()}
            wait_for(lambda status: (status.get("codex_wake", {}).get("last_attempt") or {}).get("status")
                     == "inactive_grant", "the paused grant")
            require(not observed_pids(), "A paused grant started a daemon")
            run_started = datetime.now(timezone.utc)
            resumed = configure(False)
            require(resumed.returncode == 0, f"Could not resume managed wake: {resumed.stderr}")
            settled(2, run_started, original_owner, messages)
            for expected, how in ((3, signal.SIGTERM), (4, signal.SIGKILL)):
                previous = observed_pids()
                require(len(previous) == expected - 2, "Managed wake launched more than one daemon")
                require(signal_daemon(previous[-1], how), "Expected the exact owned daemon to be running")
                deadline = monotonic() + 4
                while accepts_connections(endpoint) and monotonic() < deadline:
                    sleep(0.05)
                require(not accepts_connections(endpoint), "The owned daemon did not exit")
                run_started = datetime.now(timezone.utc)
                if stop_instance is not None and how == signal.SIGKILL:
                    attach_fixture.touch()
                messages.add(arrive())
                settled(expected, run_started, original_owner, messages)
            require(len(observed_pids()) == 3, "Managed recovery launched an unexpected process")
        require(accepts_connections(endpoint) and is_daemon(observed_pids()[-1]),
                "Stopping the mailbox worker stopped its paired daemon")
        if stop_instance is not None:
            with process(args, env, work / "replacement-daemon-watcher.log"):
                replacement = wait_for(lambda status: status["stream"] == "ready", "the replacement listener")
                require(replacement["owner"]["worker"]["registration"] != original_owner["worker"]["registration"],
                        "The original mailbox worker unexpectedly survived replacement")
                pid = observed_pids()[-1]
                require(accepts_connections(endpoint) and is_daemon(pid),
                        "The existing native daemon did not survive listener replacement")
                require(descendant_is_live(descendant), "The managed daemon's test descendant did not start")
                stop_instance(pid)
                deadline = monotonic() + 6
                while is_daemon(pid) and monotonic() < deadline:
                    sleep(0.05)
                require(not is_daemon(pid) and not accepts_connections(endpoint),
                        "The selected instance kept its managed Codex App Server alive")
                require(not descendant_is_live(descendant), "The selected daemon's descendant survived shutdown")
    finally:
        for pid in observed_pids():
            if signal_daemon(pid, signal.SIGTERM):
                deadline = monotonic() + 4
                while is_daemon(pid) and monotonic() < deadline:
                    sleep(0.05)
                if signal_daemon(pid, signal.SIGKILL):
                    deadline = monotonic() + 4
                    while is_daemon(pid) and monotonic() < deadline:
                        sleep(0.05)
                require(not is_daemon(pid), "The fixture's managed daemon did not exit")
        deadline = monotonic() + 21
        while descendant_is_live(descendant) and monotonic() < deadline:
            sleep(0.05)
        require(not descendant_is_live(descendant), "The time-limited test descendant did not depart")

    posts = provider_posts(requests, expected_count=4)
    require(all(WAKE in row["body"] for row in posts[1:]), "Expected the fixed wake input")
    print("CODEX-MANAGED-DAEMON: three exact wakes kept the original worker and thread through two daemon departures")


@contextmanager
def control_connection(binary, endpoint, env, work):
    with process([binary, endpoint], env, work / "control.log", interactive=True) as control:
        ids = count(1)

        def call(method, params):
            request_id = next(ids)
            send(control, {"id": request_id, "method": method, "params": params})
            reply = read_until(control, lambda row: row.get("id") == request_id, method)
            require("result" in reply, f"App Server rejected {method}: {reply.get('error')}")
            return reply["result"]

        call("initialize", {"clientInfo": {"name": "reasonbraid_probe", "version": "1.0"},
                            "capabilities": {"experimentalApi": True}})
        send(control, {"method": "initialized"})
        yield call


def wait_for_turn(call, thread, status, match):
    deadline = monotonic() + 10
    while monotonic() < deadline:
        page = call("thread/turns/list", {"threadId": thread, "itemsView": "summary", "limit": 20})
        for turn in page["data"]:
            if turn["status"] == status and match(turn):
                return turn
        sleep(0.05)
    raise RuntimeError(f"Stock Codex history did not show the expected {status} turn")


def quota_probe(codex, control, work, grant, env, requests, responses):
    endpoint = Path(grant["pairing"]["socket"])
    thread = grant["pairing"]["thread_id"]

    def quota_reply():
        error = {"type": "usage_limit_reached", "message": "Synthetic limited window",
                 "resets_at": int(datetime.now(timezone.utc).timestamp()) + 30, "plan_type": "plus"}
        return 429, "application/json", json.dumps({"error": error}).encode()

    def status(call):
        reply = call("thread/read", {"threadId": thread, "includeTurns": False})
        return reply["thread"]["status"]["type"]

    def queue_turn(call, outcome):
        client_id = str(uuid4())
        result = call("thread/queue/add", {"threadId": thread, "clientUserMessageId": client_id,
                                          "input": [{"type": "text", "text": WAKE}]})
        require(result["queuedSubmission"]["clientUserMessageId"] == client_id,
                "Codex did not accept the exact correlated input")
        turn = wait_for_turn(call, thread, outcome, lambda row: any(
            item["type"] == "userMessage" and item.get("clientId") == client_id for item in row["items"]
        ))
        return turn, client_id

    def check_rejection(call, turn, client_id):
        require(turn["status"] == "failed" and turn["error"]["codexErrorInfo"] == "usageLimitExceeded",
                "Codex did not retain the typed usage limit")
        require([(item["type"], item.get("clientId")) for item in turn["items"]]
                == [("userMessage", client_id)], "The quota turn recorded work beyond its input")
        result = call("thread/items/list", {"threadId": thread, "turnId": turn["id"], "limit": 2})
        require(result["nextCursor"] is None and len(result["data"]) == 1,
                "Expected one complete saved item in the quota turn")
        entry = result["data"][0]
        require(entry["turnId"] == turn["id"] and entry["item"]["type"] == "userMessage"
                and entry["item"].get("clientId") == client_id,
                "Saved item identity differs from the rejected wake")

    with app_server(codex, env, work, endpoint, "quota"), control_connection(control, endpoint, env, work) as call:
        call("thread/resume", {"threadId": thread, "excludeTurns": True})
        responses.put(quota_reply)
        rejected, original_id = queue_turn(call, "failed")
        check_rejection(call, rejected, original_id)
        require(status(call) == "systemError", "Expected the live native quota state")
        call("thread/resume", {"threadId": thread, "excludeTurns": True})
        require(status(call) == "systemError", "Resuming changed the live native quota state")
        recovered, _ = queue_turn(call, "completed")
        require(recovered["id"] != rejected["id"], "Recovery must have a distinct native turn")
        responses.put(quota_reply)
        saved, saved_id = queue_turn(call, "failed")
        check_rejection(call, saved, saved_id)

    with app_server(codex, env, work, endpoint, "quota-retained"), control_connection(control, endpoint, env, work) as call:
        require(status(call) == "notLoaded", "Expected the session to remain saved after restart")
        retained = wait_for_turn(call, thread, "failed", lambda turn: turn["id"] == saved["id"])
        check_rejection(call, retained, saved_id)
        call("thread/resume", {"threadId": thread, "excludeTurns": True})
        require(status(call) == "idle", "Expected the reopened thread to be idle")
        ordinary = call("turn/start", {"threadId": thread, "input": [
            {"type": "text", "text": "Synthetic resumed work"},
        ]})["turn"]["id"]
        wait_for_turn(call, thread, "completed", lambda turn: turn["id"] == ordinary)

    with app_server(codex, env, work, endpoint, "quota-resumed"), control_connection(control, endpoint, env, work) as call:
        recent = call("thread/turns/list", {"threadId": thread, "itemsView": "notLoaded",
                                             "sortDirection": "desc", "limit": 2})["data"]
        require([turn["id"] for turn in recent] == [ordinary, saved["id"]],
                "The newer completion and exact rejection did not survive restart")

    provider_posts(requests, expected_count=5)
    print("CODEX-QUOTA: the exact rejection and its single input survived restart, and stock Codex completed the queued recovery")


def terminal_probe(codex, rb, control, work, grant, env, requests, arrive, responses):
    endpoint = Path(grant["pairing"]["socket"])
    thread = grant["pairing"]["thread_id"]
    state = Path(env["REASONBRAID_CLI_STATE"])

    def observe(expected):
        result = subprocess.run([rb, "mailbox", "wake", "codex-once", "--as", "wake-probe"],
                                cwd=ROOT, env=env, input=json.dumps(grant), capture_output=True,
                                text=True, timeout=15)
        require(result.returncode == 0, f"Codex wake check failed: {result.stderr}")
        actual = json.loads(result.stdout)["status"]
        require(actual == expected, f"Expected wake status {expected}, saw {actual}")

    def receipt():
        (path,) = state.glob("listeners/*/wake-receipts/*/state.json")
        return json.loads(path.read_text())

    def wait_wake(call, status, message_id):
        pending = receipt()["pending"]
        require(pending["message_id"] == message_id, "Expected the exact pending mailbox message")

        def matches(turn):
            return any(item["type"] == "userMessage" and item.get("clientId") == pending["client_id"]
                       for item in turn["items"])

        return wait_for_turn(call, thread, status, matches)

    with app_server(codex, env, work, endpoint, "terminal-outcomes"), control_connection(
        control, endpoint, env, work
    ) as call:
        for status in ("interrupted", "failed"):
            started, release = Event(), Event()

            def paused_reply():
                started.set()
                release.wait(timeout=10)
                return 200, "text/event-stream", response_stream()

            def failed_reply():
                body = json.dumps({"error": {"message": "Synthetic provider failure",
                                             "type": "invalid_request_error"}}).encode()
                return 400, "application/json", body

            responses.put(paused_reply if status == "interrupted" else failed_reply)
            original = arrive()
            observe("submitted")
            if status == "interrupted":
                try:
                    require(started.wait(timeout=5), "Expected the wake to reach the local provider")
                    active = wait_for_turn(call, thread, "inProgress", lambda _: True)
                    observe("pending")
                    call("turn/interrupt", {"threadId": thread, "turnId": active["id"]})
                    wait_wake(call, status, original)
                finally:
                    release.set()
            else:
                wait_wake(call, status, original)
            observe("waiting_for_mail")
            require(original in receipt()["settled"], "The original wake receipt remained outstanding")
            later = arrive()
            observe("thread_held")
            ordinary = call("turn/start", {"threadId": thread, "input": [
                {"type": "text", "text": "synthetic ordinary turn"},
            ]})["turn"]["id"]
            wait_for_turn(call, thread, "completed", lambda turn: turn["id"] == ordinary)
            observe("submitted")
            wait_wake(call, "completed", later)
            observe("waiting_for_mail")

    provider_posts(requests, expected_count=7)
    print("CODEX-MAILBOX-WAKE: interrupted and failed wakes retired without replay on stock Codex")


def cooperative_wait_probe(codex, rb, work, grant, env, requests, arrive, wait_ready, responses):
    endpoint = Path(grant["pairing"]["socket"])
    thread = grant["pairing"]["thread_id"]
    workspace = work / "workspace"
    args = [str(rb), "mailbox"]
    selected_role = ["--as", "wake-probe"]
    saw_result, finish = Event(), Event()

    def mailbox(*command, input=None):
        result = subprocess.run(args + list(command) + selected_role, cwd=ROOT, env=env,
                                input=input, text=True, capture_output=True, timeout=5)
        require(result.returncode == 0, f"Fixture mailbox command failed: {result.stderr}")
        return result.stdout

    def await_status(matches, description):
        deadline = monotonic() + 6
        while monotonic() < deadline:
            state = json.loads(mailbox("listener", "status", "--stream", "--harness"))
            if matches(state):
                return
            sleep(0.05)
        raise RuntimeError(f"Timed out waiting for {description}: {state}")

    def attempt(state):
        return (state.get("codex_wake", {}).get("last_attempt") or {}).get("status")

    def tool_call():
        command = shlex.join([
            "env", f"REASONBRAID_CLI_STATE={env['REASONBRAID_CLI_STATE']}",
            f"REASONBRAID_SERVER={env['REASONBRAID_SERVER']}",
            *args, "wait", "--until-mail", "--json", *selected_role,
        ])
        arguments = json.dumps({"cmd": command, "yield_time_ms": 10_000, "max_output_tokens": 2048})
        return 200, "text/event-stream", function_response("exec_command", arguments)

    def complete_turn():
        saw_result.set()
        finish.wait(timeout=10)
        return 200, "text/event-stream", response_stream(answer="synthetic work resumed after its wait")

    mailbox("wake", "codex-configure", input=json.dumps(grant))
    turn = [codex, "exec", "resume", "--remote", f"unix://{endpoint}", "--json", thread,
            "synthetic work: wait for coordination mail and then continue"]
    marker = b"synthetic independent job completed\n"
    job = [sys.executable, "-B", "-c", "import sys; sys.stdin.readline(); print(sys.argv[1])",
           marker.decode().strip()]
    with (
        app_server(codex, env, work, endpoint, "cooperative-wait"),
        process([*args, "listener", "run", *selected_role], env, work / "wait-watcher.log"),
        process(job, env, work / "independent-work.log", cwd=workspace, interactive=True) as background,
    ):
        await_status(lambda state: state.get("stream") == "ready", "ready managed listener")
        responses.put(tool_call)
        responses.put(complete_turn)
        with process(turn, env, work / "original-turn.log", cwd=workspace, interactive=True) as original:
            try:
                require(wait_ready.wait(timeout=8) and original.poll() is None,
                        "Expected a mailbox wait tool call in the active turn")
                message_id = arrive()
                require(saw_result.wait(timeout=5), "Incoming mail did not return the waiting tool")
                await_status(lambda state: attempt(state) == "thread_held", "watcher holding the active turn")
                provider_input = json.loads(requests[-1]["body"])["input"]
                results = [item.get("output") for item in provider_input
                           if item.get("type") == "function_call_output" and item.get("call_id") == CALL_ID]
                require(len(results) == 1 and message_id in str(results[0]),
                        "The original turn did not receive the exact arrived message")
                require(background.poll() is None, "The mailbox wait stopped independent work")
                mailbox("ack", message_id)
                follow = [*args, "listener", "follow", "--events", "--activity", "quiet", *selected_role]
                with process(follow, env, work / "empty-mailbox.log", interactive=True) as display:
                    read_until(display, lambda row: row == {"event": "mailbox_changed"},
                               "the worker observing the acknowledgement", timeout=5)
            finally:
                finish.set()
            transcript, _ = original.communicate(timeout=10)
            require(original.returncode == 0, "The original Codex turn failed")
        events = [json.loads(line) for line in transcript.splitlines() if line.strip()]
        require([event["thread_id"] for event in events if event["type"] == "thread.started"] == [thread]
                and sum(event["type"] == "turn.completed" for event in events) == 1,
                "The paired thread did not complete its original turn")
        stdout, _ = background.communicate(input=b"continue\n", timeout=3)
        require(background.returncode == 0 and stdout == marker, "The independent job did not finish")
        posts = [row for row in requests if row["method"] == "POST"]
        require(len(posts) == 3 and all(WAKE not in row["body"] and not row["authorization_present"]
                                      for row in posts), "Unexpected extra wake or provider authentication")
    print("CODEX-COOPERATIVE-WAIT: exact mailbox arrival resumed one turn and independent work finished")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rb", type=Path, default=ROOT / "target/debug/rb")
    parser.add_argument("--codex", default=shutil.which("codex"))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--terminal-control", type=Path,
                      help="verify terminal receipts with the built codex_wake_probe_control example")
    mode.add_argument("--quota-recovery-control", type=Path,
                      help="verify native quota status and recovery with the built Codex control example")
    mode.add_argument("--daemon-restart-control", action="store_true",
                      help="verify native startup after an owned daemon exits or crashes")
    mode.add_argument("--managed-daemon-control", action="store_true",
                      help="verify an owned daemon automatically recovers through the managed mailbox worker")
    mode.add_argument("--cooperative-wait-control", action="store_true",
                      help="verify mail returns to the original Codex turn during its mailbox-aware wait")
    args = parser.parse_args()
    require(args.codex is not None, "Install Codex or pass --codex")
    require(args.rb.is_file(), "Build the checkout rb binary first or pass --rb")
    native_control = args.terminal_control or args.quota_recovery_control
    if native_control is not None:
        require(native_control.is_file(), "Build the terminal probe control example first")
    scratch = local_directory(ROOT, "target")
    role, sender = f"rol_{uuid4()}", f"rol_{uuid4()}"
    responses = Queue()
    scripted_provider = native_control is not None or args.cooperative_wait_control
    provider = terminal_provider_fixture(responses) if scripted_provider else provider_fixture()
    with (
        TemporaryDirectory(dir=scratch, prefix="cw-") as directory,
        provider as (port, requests),
        mailbox_fixture(role, sender) as (mailbox, arrive, wait_ready),
    ):
        codex, rb, work = Path(args.codex).resolve(), args.rb.resolve(), Path(directory)
        grant, env = prepare_probe(codex, work, port, mailbox, role, sender,
                                   cooperative_wait=args.cooperative_wait_control)
        if args.terminal_control is not None:
            terminal_probe(codex, rb, args.terminal_control.resolve(), work, grant, env, requests,
                           arrive, responses)
        elif args.quota_recovery_control is not None:
            quota_probe(codex, args.quota_recovery_control.resolve(), work, grant, env, requests, responses)
        elif args.daemon_restart_control:
            daemon_restart_probe(codex, rb, work, grant, env, requests, arrive)
        elif args.managed_daemon_control:
            managed_daemon_probe(codex, rb, work, grant, env, requests, arrive)
        elif args.cooperative_wait_control:
            cooperative_wait_probe(codex, rb, work, grant, env, requests, arrive, wait_ready, responses)
        else:
            probe(codex, rb, work, grant, env, requests, arrive)


if __name__ == "__main__":
    main()
