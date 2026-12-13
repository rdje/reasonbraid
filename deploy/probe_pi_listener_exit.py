#!/usr/bin/env python3
"""Exercise stock Pi terminal exit and reopen with a built ReasonBraid CLI."""

import argparse
import contextlib
import datetime
import errno
import fcntl
import http.server
import json
import os
from pathlib import Path
import select
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
import uuid

from probe_native_capacity_gate import pause_at_idle

ROOT = Path(__file__).resolve().parents[1]
ROLE_NAME = "pi-listener-terminal-trial"
ROLE_ID = f"rol_{uuid.uuid4()}"
TENANT_ID = f"ten_{uuid.uuid4()}"
SENDER_ID = f"rol_{uuid.uuid4()}"
SESSION_ID = str(uuid.uuid4())
MESSAGE_ID = f"msg_{uuid.uuid4().hex}"
MESSAGE_BODY = "Queued while the stock Pi terminal was closed."


class MailboxFixture(http.server.BaseHTTPRequestHandler):
    def log_message(self, message, *values):
        with self.server.diagnostics.open("a", encoding="utf-8") as log:
            print(message % values, file=log)

    def reply(self, body):
        encoded = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(encoded)))
        self.end_headers()
        self.wfile.write(encoded)

    def do_POST(self):
        scenario = getattr(self.server, "model_scenario", None)
        if self.path.partition("?")[0] == "/v1/chat/completions" and scenario:
            self.rfile.read(int(self.headers["Content-Length"]))
            self.server.model_contact.set()
            if scenario == "abort":
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.end_headers()
                self.server.closed.wait(15)
                return
            payload = b'{"error":{"type":"invalid_request_error","message":"isolated fixture error"}}'
            self.send_response(400)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)
            return
        if self.path != "/v1/enrollments":
            self.send_error(404)
            return
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if request["name"] != ROLE_NAME or request["tenant_id"] != TENANT_ID:
            self.send_error(400)
            return
        self.reply({"kind": "role", "name": ROLE_NAME, "tenant_id": TENANT_ID, "principal_id": ROLE_ID})

    def do_GET(self):
        if self.headers.get("x-reasonbraid-principal") != ROLE_ID:
            self.send_error(403)
            return
        path = self.path.partition("?")[0]
        if path == "/v1/messages/events":
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            self.wfile.write(b"event: ready\ndata: {}\n\n")
            self.wfile.flush()
            self.server.closed.wait(45)
        elif path in ("/v1/messages", "/v1/messages/metadata"):
            message = self.server.waiting
            if message and path.endswith("/metadata"):
                message = {key: value for key, value in message.items() if key != "body"}
            self.reply({"messages": [message] if message else [], "next": None})
        else:
            self.send_error(404)


def iso_now(offset=0):
    return (datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(seconds=offset)).isoformat()


def write_json(path, value):
    path.write_text(json.dumps(value) + "\n", encoding="utf-8")


def wait_for(predicate, description, terminal=None, *, timeout=10):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if terminal:
            terminal.drain()
        result = predicate()
        if result:
            return result
        time.sleep(0.05)
    raise RuntimeError(f"Timed out waiting for {description}")


class Terminal:
    def __init__(self, process, master, transcript):
        self.process = process
        self.master = master
        self.transcript = transcript
        self.group_stopped = False

    def drain(self):
        if not select.select([self.master], [], [], 0)[0]:
            return
        try:
            self.transcript.write(os.read(self.master, 65536))
            self.transcript.flush()
        except OSError as error:
            if error.errno != errno.EIO:
                raise

    def send(self, command):
        os.write(self.master, (command + "\r").encode())

    def kill_group(self):
        if self.group_stopped:
            return
        # Only the isolated fixture owns this process group.
        with contextlib.suppress(ProcessLookupError):
            os.killpg(self.process.pid, signal.SIGKILL)
        self.group_stopped = True


@contextlib.contextmanager
def terminal(args, env, transcript_path, *, cwd=ROOT):
    with transcript_path.open("wb") as transcript:
        master, slave = os.openpty()
        try:
            try:
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
                process = subprocess.Popen(args, cwd=cwd, env=env, stdin=slave, stdout=slave,
                                           stderr=slave, start_new_session=True)
            finally:
                os.close(slave)
            session = Terminal(process, master, transcript)
            try:
                yield session
            finally:
                session.kill_group()
                process.wait(timeout=5)
                session.drain()
        finally:
            os.close(master)


def run_probe(server, directory, rb, pi, *, check_catalog=False, terminal_failure=False):
    base = f"http://127.0.0.1:{server.server_port}"
    state = directory / "cli"
    state.mkdir(mode=0o700)
    state_path = state / "state.json"
    write_json(state_path, {"version": 3, "principals": {
        "another-saved-role": {"kind": "role", "id": f"rol_{uuid.uuid4()}", "tenant": TENANT_ID, "server": base},
    }, "threads": {}})
    state_path.chmod(0o600)
    agent = directory / "pi-agent"
    sessions = agent / "sessions"
    sessions.mkdir(parents=True)
    session_file = sessions / "original.jsonl"
    write_json(session_file, {"type": "session", "version": 3, "id": SESSION_ID,
                              "cwd": str(ROOT), "timestamp": iso_now()})
    write_json(agent / "models.json", {"providers": {"fixture": {
        "baseUrl": f"{base}/v1", "api": "openai-completions", "apiKey": "fixture", "models": [{"id": "fixture"}],
    }}})
    write_json(agent / "settings.json", {"defaultProvider": "fixture", "defaultModel": "fixture",
                                         "defaultProjectTrust": "always"})
    profile = directory / "profile.json"
    write_json(profile, {"server": base, "tenant_id": TENANT_ID, "role": ROLE_NAME,
                         "grant": {"session": SESSION_ID, "senders": [SENDER_ID], "kinds": ["question"],
                                   "since": iso_now(-5), "expiresAt": iso_now(300), "paused": True},
                         "recovery": {"agent_directory": str(agent.relative_to(ROOT)),
                                      "session_file": str(session_file.relative_to(ROOT))}})
    audit = directory / "events.jsonl"
    follower = ROOT / "crates/reasonbraid-cli/integrations/pi/mailbox.mjs"
    extension = directory / "terminal-probe.mjs"
    extension.write_text(
        f"import mailbox from {json.dumps(str(follower))};\n"
        'import { appendFileSync } from "node:fs";\n'
        "export default pi => {\n"
        f"  mailbox(pi, {{ role: {json.dumps(ROLE_ID)}, follow: true }});\n"
        '  for (const kind of ["session_start", "session_shutdown"]) {\n'
        f"    pi.on(kind, (event, ctx) => appendFileSync({json.dumps(str(audit))},\n"
        '      JSON.stringify({kind, reason: event.reason, session: ctx.sessionManager.getSessionId()}) + "\\n"));\n'
        "  }\n};\n",
        encoding="utf-8",
    )
    bin_dir = directory / "bin"
    bin_dir.mkdir()
    shim = bin_dir / "rb"
    shim.write_text('#!/bin/sh\nexec "$PROBE_RB" "$@" 2>>"$PROBE_RB_ERRORS"\n', encoding="utf-8")
    shim.chmod(0o700)
    env = {**os.environ, "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
           "PROBE_RB": str(rb), "PROBE_RB_ERRORS": str(directory / "rb-errors.log"),
           "REASONBRAID_CLI_STATE": str(state.relative_to(ROOT)),
           "REASONBRAID_PI_ONBOARDING_PROFILE": str(profile.relative_to(ROOT)),
           "PI_CODING_AGENT_DIR": str(agent), "TMPDIR": str(directory), "TMP": str(directory),
           "TEMP": str(directory), "BUN_INSTALL_CACHE_DIR": str(directory / "bun-cache"),
           "XDG_CACHE_HOME": str(directory / "cache"), "NO_PROXY": "localhost,127.0.0.1",
           "TERM": "xterm-256color"}
    for key in ("REASONBRAID_SERVER", "REASONBRAID_CODEX_ONBOARDING_PROFILE",
                "REASONBRAID_CLAUDE_ONBOARDING_PROFILE", "REASONBRAID_KIMI_ONBOARDING_PROFILE",
                "REASONBRAID_DSH_ONBOARDING_PROFILE", "REASONBRAID_PI_SUPERVISOR_BINDING"):
        env.pop(key, None)

    def cli(*args):
        result = subprocess.run([rb, "mailbox", *args], cwd=ROOT, env=env, text=True,
                                capture_output=True, timeout=10)
        if result.returncode:
            raise RuntimeError(result.stderr.strip() or result.stdout.strip())
        return result.stdout

    def status():
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", ROLE_NAME))

    def inspect_catalog(expected=SESSION_ID):
        catalog = directory / "host-mailboxes.json"
        write_json(catalog, {"enrollments": [{
            "working_directory": ".",
            "state_directory": str(state.relative_to(ROOT)),
            "role": ROLE_NAME,
            "native_session": f"pi:{expected}",
        }]})
        command = [
            sys.executable, "-B", "deploy/supervise_mailboxes.py",
            "--catalog", str(catalog.relative_to(ROOT)), "--check-health",
        ]
        result = subprocess.run(command, cwd=ROOT, env=env, text=True, capture_output=True, timeout=20)
        assert SESSION_ID not in result.stdout and expected not in result.stdout, "Catalog health exposed the native session"
        assert result.returncode in (0, 1), result.stderr or "The catalog check could not run"
        row, = json.loads(result.stdout)["enrollments"]
        assert row["role"] == ROLE_NAME
        assert result.returncode == (0 if row["ok"] else 1)
        return (row["ok"], row["supervision"]["state"], row["native_pairing"]["state"],
                row["lifecycle"]["state"], row["compliance"]["state"])

    def observed(kind, reason):
        events = audit.read_text().splitlines() if audit.exists() else []
        return sum(json.loads(line) == {"kind": kind, "reason": reason, "session": SESSION_ID}
                   for line in events)

    def ready(previous=None):
        current = status()
        if current["stream"] != "ready":
            return None
        registration = current["owner"]["worker"]["registration"]
        return registration if registration != previous else None

    def stopped(registration):
        current = status()
        return not current["owned"] and current.get("session_exit") == {
            "registration": registration, "native": {"harness": "pi", "session": SESSION_ID},
        }

    args = [pi, "--offline", "--approve", "--no-extensions", "--no-mcp", "--no-tools",
            "--no-context-files", "--provider", "fixture", "--model", "fixture", "--thinking", "off",
            "--session", str(session_file), "--extension", str(extension)]
    running_health = (True, "supervised", "matching", "clear", "healthy")
    try:
        cli("connect", f"{base}/onboarding?tenant_id={TENANT_ID}", "--enroll", ROLE_NAME)
        assert set(json.loads(state_path.read_text())["principals"]) == {ROLE_NAME, "another-saved-role"}
        first = wait_for(ready, "the original listener")
        write_json(directory / "original-listener.json", status())
        if check_catalog:
            assert inspect_catalog() == running_health and ready() == first
        with terminal(args, env, directory / "first.tty") as first_pi:
            wait_for(lambda: observed("session_start", "startup"), "the original Pi startup", first_pi)
            if terminal_failure:
                first_pi.send("Read the fixture greeting.")
                failure = wait_for(lambda: status()["pi_wake"].get("last_interruption"),
                                   "the settled Pi failure observation", first_pi)
                assert failure.keys() == {"outcome", "observed_at", "source"}
                assert failure["outcome"] == "error" and failure["source"] == "agent_settled"
                assert server.model_contact.is_set(), "Pi did not reach the isolated failure provider"
                server.model_contact.clear()
                server.model_scenario = "abort"
                first_pi.send("Read the second fixture greeting.")
                wait_for(server.model_contact.is_set, "the second fixture request starting", first_pi)
                os.write(first_pi.master, b"\x1b")

                def aborted():
                    entry = status()["pi_wake"].get("last_interruption", {})
                    return entry if entry.get("outcome") == "aborted" else None

                interruption = wait_for(aborted, "the settled Pi cancellation", first_pi)
                assert interruption["source"] == "agent_settled"
            if check_catalog:
                assert inspect_catalog() == running_health and ready() == first
                pause_at_idle("pi", SESSION_ID, first)
            first_pi.send("/quit")
            wait_for(lambda: first_pi.process.poll() is not None, "Pi /quit", first_pi)
            assert first_pi.process.returncode == 0
            assert observed("session_shutdown", "quit") == 1
        wait_for(lambda: stopped(first), "the original listener releasing its lock")
        print("Native /quit released the exact listener and retained its exit registration.", flush=True)
        if terminal_failure:
            assert status()["pi_wake"]["last_interruption"] == interruption
            print("PI-TERMINAL-FAILURE: the paired owner distinguished error from abort and retained the outcome after quit.", flush=True)
            return
        if check_catalog:
            assert inspect_catalog() == (False, "absent", "matching", "expected_session_exit", "intentional_exit")
            assert inspect_catalog(str(uuid.uuid4())) == (
                False, "absent", "mismatched", "different_session_exit", "host_attention",
            )
            assert stopped(first), "Catalog inspection changed the retained stop"

        server.waiting = {"message_id": MESSAGE_ID, "sender_id": SENDER_ID, "kind": "question",
                          "body": MESSAGE_BODY, "created_at": iso_now(), "expires_at": iso_now(300)}
        with terminal(args, env, directory / "reopened.tty") as reopened:
            wait_for(lambda: observed("session_start", "startup") == 2, "the same Pi session reopening", reopened)
            second = wait_for(lambda: ready(first), "the replacement listener", reopened)
            if check_catalog:
                assert inspect_catalog() == running_health and ready() == second
                print("Catalog health tracked the live worker, exact quit and verification after native reopen.", flush=True)
            messages = json.loads(cli("inbox", "--as", ROLE_NAME, "--json"))["messages"]
            assert [(message["message_id"], message["body"]) for message in messages] == [(MESSAGE_ID, MESSAGE_BODY)]
            print("The same Pi session restored its listener and queued mail by canonical role ID with two saved roles.", flush=True)
            reopened.send("/reload")
            wait_for(lambda: observed("session_start", "reload"), "Pi /reload", reopened)
            assert observed("session_shutdown", "reload") == 1 and ready() == second
            reopened.process.kill()
            reopened.process.wait(timeout=5)
            assert observed("session_shutdown", "quit") == 1 and ready() == second
            if check_catalog:
                assert inspect_catalog() == running_health and ready() == second
            print("Reload and abrupt loss preserved the active listener generation.", flush=True)
    finally:
        cli("listener", "stop", "--as", ROLE_NAME)
        wait_for(lambda: status()["owned"] is False, "the fixture listener stopping")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--catalog-health", action="store_true", help="inspect host catalog health during the native lifecycle")
    mode.add_argument("--terminal-failure", action="store_true", help="verify the paired terminal reports a settled provider error")
    args = parser.parse_args()
    rb = ROOT / "target/debug/rb"
    pi = shutil.which("pi")
    if not rb.is_file() or not pi:
        raise SystemExit("Build the checkout rb and install stock Pi before running this probe.")
    os.umask(0o077)
    directory = Path(tempfile.mkdtemp(prefix="pi-terminal-exit.", dir=ROOT / "target"))
    print(f"Probe diagnostics: {directory.relative_to(ROOT)}", flush=True)
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), MailboxFixture) as server:
        server.waiting = None
        server.model_scenario = "error" if args.terminal_failure else None
        server.model_contact = threading.Event()
        server.closed = threading.Event()
        server.diagnostics = directory / "mailbox.log"
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            run_probe(server, directory, rb, pi, check_catalog=args.catalog_health, terminal_failure=args.terminal_failure)
        finally:
            server.closed.set()
            server.shutdown()
            thread.join(timeout=5)


if __name__ == "__main__":
    main()
