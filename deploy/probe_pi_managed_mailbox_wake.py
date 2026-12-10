#!/usr/bin/env python3
"""Verify first host enrollment wakes stock Pi through the rebuilt managed listener."""

import argparse
import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import shlex
import shutil
import subprocess
from tempfile import mkdtemp
from threading import Event, Thread
from uuid import uuid4

from probe_codex_mailbox_wake import ROOT, WAKE, local_directory, mailbox_fixture, require, timestamp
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
        self.end_headers()
        self.wfile.write(stream)


def prepare(work, provider, mailbox, sender, tenant, session, *, follower_enabled):
    workspace, agent = work / "workspace", work / "agent"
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
            f"export default pi => mailbox(pi, {{ role: {json.dumps(ROLE)}, follow: true }});\n",
            encoding="utf-8",
        )
    profile = work / "onboarding.json"
    write_json(profile, {
        "server": mailbox, "tenant_id": tenant, "role": ROLE,
        "grant": {"session": session, "senders": [sender], "kinds": ["question"],
                  "since": timestamp(-60), "expiresAt": timestamp(300)},
        "recovery": {"agent_directory": str(agent.relative_to(ROOT)), "session_file": str(source.relative_to(ROOT))},
    })
    env = {
        "PATH": os.environ["PATH"], "NO_PROXY": "localhost,127.0.0.1",
        "TMPDIR": str(work), "TMP": str(work), "TEMP": str(work),
        "BUN_INSTALL_CACHE_DIR": str(work / "bun"), "XDG_CACHE_HOME": str(work / "cache"),
        "PI_CODING_AGENT_DIR": str(agent),
        "REASONBRAID_CLI_STATE": str((work / "cli").relative_to(ROOT)),
        "REASONBRAID_PI_ONBOARDING_PROFILE": str(profile.relative_to(ROOT)),
    }
    return workspace, source, env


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
        print(json.dumps(closed), file=history)
    require(len(provider.calls) == 1 and BASELINE in json.dumps(provider.calls[0]),
            "The fixture provider did not receive the original ordinary turn")
    provider.calls.clear()
    provider.requested.clear()
    provider.release.clear()


def probe(rb, pi, work, provider, mailbox, arrive, sender, tenant, session, *, unclaimed_owner):
    workspace, source, env = prepare(work, provider, mailbox, sender, tenant, session,
                                     follower_enabled=not unclaimed_owner)
    seed_session(pi, workspace, source, env, provider, session)
    if unclaimed_owner:
        launches = work / "native-launch.pid"
        commands = work / "bin"
        commands.mkdir()
        launcher = commands / "pi"
        launcher.write_text(f'#!/bin/sh\nprintf "%s\\n" "$$" > {shlex.quote(str(launches))}\n'
                            f'exec {shlex.quote(pi)} "$@"\n', encoding="utf-8")
        launcher.chmod(0o700)
        env["PATH"] = f'{commands}{os.pathsep}{env["PATH"]}'

    def cli(*args):
        result = subprocess.run([rb, "mailbox", *args], cwd=workspace, env=env, text=True,
                                capture_output=True, timeout=10)
        require(result.returncode == 0, result.stderr.strip() or result.stdout)
        return result.stdout

    def status():
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", ROLE))

    def receipt(*action):
        return json.loads(cli("wake", "--as", ROLE, "receipt", "--session", session, *action))

    def launcher_is(state):
        return status()["pi_wake"].get("launcher", {}).get("state") == state

    def queued(message):
        return any(row["message_id"] == message for row in json.loads(cli("inbox", "--as", ROLE, "--json"))["messages"])

    try:
        connected = cli("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--enroll", ROLE)
        require("Saved the host Pi wake grant" in connected, "Enrollment did not install the first host grant")
        original = status()
        require(original["stream"] == "ready" and original["pi_wake"]["retained_phase"] == "closed_idle",
                "The first enrollment did not expose a ready listener and the enrolled ordinary close")
        require(not provider.requested.is_set(), "The worker started Pi before an eligible arrival")

        message = arrive()
        if unclaimed_owner:
            wait_for(lambda: launcher_is("process_started"), "a stock Pi child without a follower")
            wait_for(launches.is_file, "the native fixture child PID")
            pid = launches.read_text(encoding="utf-8").strip()
            require(pid.isdecimal(), "The fixture supplied an invalid native PID")

            def child_process():
                result = subprocess.run(["ps", "-p", pid, "-o", "ppid=", "-o", "command="],
                                        text=True, capture_output=True, timeout=2)
                return result.stdout.strip()

            process = child_process().split(maxsplit=1)
            require(len(process) == 2 and process[0] == str(original["owner"]["worker"]["pid"])
                    and str(source) in process[1],
                    "The tracked child was not launched by the enrolled worker")
            wait_for(lambda: launcher_is("failed"), "the native ownership startup deadline", timeout=40)
            failed = status()
            require(failed["pi_wake"]["launcher"]["reason"] == "native_owner_unconfirmed",
                    "The worker reported a different launch failure")
            wait_for(lambda: not child_process(), "the worker reaping its unclaimed native child")
            require(failed["stream"] == "ready" and failed["owner"] == original["owner"]
                    and failed["pi_wake"]["retained_phase"] == "closed_idle",
                    "The unclaimed start changed the listener or retained native closure")
            require(not provider.calls and receipt("status")["status"] == "idle" and queued(message),
                    "The unclaimed start consumed the queued message or reached the provider")
            print("Stock Pi without an owner claim hit the startup deadline, was reaped, and kept its mailbox ready.")
            return

        wait_for(provider.requested.is_set, "one stock Pi model request")
        wait_for(lambda: launcher_is("native_owner_confirmed"), "the worker's verified native Pi owner")
        pending = receipt("status")
        require(pending["status"] == "pending" and pending["receipt"]["message_id"] == message,
                "The stock Pi native owner did not reserve the exact arrival")
        provider.release.set()
        wait_for(lambda: launcher_is("exited"), "ordinary exit of the launched Pi process")
        finished = status()
        require(finished["pi_wake"]["launcher"]["successful"] and finished["pi_wake"]["retained_phase"] == "closed_idle",
                "The temporary Pi owner did not restore ordinary closure")
        require(finished["stream"] == "ready" and finished["owner"] == original["owner"],
                "The mailbox worker changed during the stock wake")
        require(receipt("status")["status"] == "idle", "The stock Pi wake left a pending reservation")
        require(receipt("reserve", message)["status"] == "settled", "The exact arrival's receipt did not settle")
        require(len(provider.calls) == 1 and WAKE in json.dumps(provider.calls[0])
                and BASELINE in json.dumps(provider.calls[0]),
                "The stock Pi owner did not execute exactly one fixed inbox check")
        records = [json.loads(line) for line in source.read_text(encoding="utf-8").splitlines()]
        require(records[0]["id"] == session and records[-1]["data"]["phase"] == "closed_idle",
                "Pi did not finish in the exact enrolled session file")
        require(queued(message), "Pi wake lost the queued message")
    finally:
        provider.release.set()
        if (work / "cli/state.json").is_file():
            cli("listener", "stop", "--as", ROLE)
            wait_for(lambda: not status()["owned"] and status().get("supervisor_gap") is None,
                     "the fixture listener and supervisor to stop")
    print("Stock Pi first enrollment launched and settled one wake with an exact native lease and ordinary close.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--unclaimed-owner", action="store_true", help="verify a stock child without the trusted follower")
    args = parser.parse_args()
    rb = ROOT / "target/debug/rb"
    pi = shutil.which("pi")
    require(os.access(rb, os.X_OK) and pi, "Build the checkout rb and install stock Pi")
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    os.umask(0o077)
    work = Path(mkdtemp(prefix="pi-enrolled-wake.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    with (ThreadingHTTPServer(("127.0.0.1", 0), Provider) as provider,
          mailbox_fixture(role, sender, enrollment=(ROLE, tenant)) as (mailbox, arrive, _)):
        provider.calls = []
        provider.requested = Event()
        provider.release = Event()
        thread = Thread(target=provider.serve_forever)
        thread.start()
        try:
            probe(rb, pi, work, provider, mailbox, arrive, sender, tenant, str(uuid4()),
                  unclaimed_owner=args.unclaimed_owner)
        finally:
            provider.release.set()
            provider.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
