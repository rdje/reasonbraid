#!/usr/bin/env python3
"""Verify the checkout wake watcher with an owned Codex daemon and local fixtures."""

import argparse
from contextlib import contextmanager
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
from queue import Empty, Queue
from select import select
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event, Lock, Thread
from time import monotonic, sleep
from urllib.parse import urlsplit
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from probe_harness_startup import MODEL, provider_fixture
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
def mailbox_fixture(role, sender):
    notices = Queue()
    messages = []
    lock = Lock()
    stopping = Event()

    def arrive():
        with lock:
            messages.insert(0, {
                "message_id": f"msg_{uuid4()}", "sender_id": sender, "kind": "question",
                "created_at": timestamp(), "body": PRIVATE_MAIL,
            })
        notices.put_nowait(b"event: mailbox_changed\ndata: {}\n\n")

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            if self.headers.get("x-reasonbraid-principal") != role:
                self.send_error(403)
                return
            path = urlsplit(self.path).path
            if path == "/v1/messages/events":
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.end_headers()
                try:
                    self.wfile.write(b"event: ready\ndata: {}\n\n")
                    self.wfile.flush()
                    while not stopping.is_set():
                        try:
                            notice = notices.get(timeout=0.1)
                        except Empty:
                            continue
                        self.wfile.write(notice)
                        self.wfile.flush()
                except (BrokenPipeError, ConnectionResetError):
                    return
            elif path == "/v1/messages":
                with lock:
                    self.write_json({"messages": messages, "next": None})
            elif path == "/v1/directory/mailbox-peers/resolve":
                self.write_json({"role_id": role})
            else:
                self.send_error(404)

        def write_json(self, payload):
            body = json.dumps(payload).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}", arrive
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


@contextmanager
def app_server(codex, env, work, endpoint, label):
    if endpoint.is_socket():
        endpoint.unlink()
    args = [codex, "app-server", "--listen", f"unix://{endpoint}"]
    with process(args, env, work / f"{label}.log", cwd=work / "workspace") as daemon:
        deadline = monotonic() + 10
        while not endpoint.is_socket() and daemon.poll() is None and monotonic() < deadline:
            sleep(0.02)
        require(endpoint.is_socket() and daemon.poll() is None, "Codex socket did not come up")
        yield daemon


def isolate_codex(work, provider):
    state = work / "codex"
    temporary = work / "temporary"
    state.mkdir(mode=0o700)
    temporary.mkdir(mode=0o700)
    config = (
        f'model = "{MODEL}"\n'
        'model_provider = "reasonbraid-probe"\n'
        'approval_policy = "never"\n'
        'sandbox_mode = "read-only"\n'
        'cli_auth_credentials_store = "file"\n'
        'web_search = "disabled"\n'
        'check_for_update_on_startup = false\n'
        'project_root_markers = []\n'
        'project_doc_max_bytes = 0\n'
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


def probe(codex, rb, work, provider, requests, mailbox, arrive, role, sender):
    endpoint = work / "s"
    workspace = work / "workspace"
    workspace.mkdir(mode=0o700)
    env = isolate_codex(work, provider)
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
            "wake-probe": {"id": role, "kind": "role", "tenant": f"ten_{uuid4()}"},
        },
    }))
    snapshot.chmod(0o600)
    grant = {
        "pairing": {
            "role_id": role, "thread_id": thread, "workspace": str(workspace), "socket": str(endpoint),
        },
        "senders": [sender], "kinds": ["question"],
        "since": timestamp(-60), "expires_at": timestamp(90),
    }
    watch_env = dict(env, REASONBRAID_CLI_STATE=str(state), REASONBRAID_SERVER=mailbox)
    args = [rb, "mailbox", "wake", "codex-watch", "--as", "wake-probe"]
    with process(args, watch_env, work / "watcher.log", interactive=True) as watcher:
        send(watcher, grant)
        watcher.stdin.close()

        def observe(status):
            return read_until(watcher, lambda row: row.get("status") == status, status)

        observe("waiting_for_mail")
        with app_server(codex, env, work, endpoint, "without-frontend"):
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
        with app_server(codex, env, work, endpoint, "recovered"):
            observe("submitted")
            observe("waiting_for_mail")

    posts = [row for row in requests if row["method"] == "POST"]
    require(len(posts) == 3, "Expected exactly three synthetic provider requests")
    require(all(WAKE in row["body"] for row in posts[1:]), "Expected the fixed wake input")
    require(all(PRIVATE_MAIL not in row["body"] and not row["authorization_present"]
                for row in posts), "Unexpected mailbox text or authentication in provider requests")
    print("CODEX-MAILBOX-WAKE: unloaded thread and recovered daemon each ran one inbox check")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rb", type=Path, default=ROOT / "target/debug/rb")
    parser.add_argument("--codex", default=shutil.which("codex"))
    args = parser.parse_args()
    require(args.codex is not None, "Install Codex or pass --codex")
    require(args.rb.is_file(), "Build the checkout rb binary first or pass --rb")
    scratch = local_directory(ROOT, "target")
    role, sender = f"rol_{uuid4()}", f"rol_{uuid4()}"
    with (
        TemporaryDirectory(dir=scratch, prefix="cw-") as directory,
        provider_fixture() as (provider, requests),
        mailbox_fixture(role, sender) as (mailbox, arrive),
    ):
        probe(Path(args.codex).resolve(), args.rb.resolve(), Path(directory),
              provider, requests, mailbox, arrive, role, sender)


if __name__ == "__main__":
    main()
