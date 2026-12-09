#!/usr/bin/env python3
"""Verify the stock Kimi terminal's exit, resume and in-process session switch signals."""

import json
import os
from http.server import ThreadingHTTPServer
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
from tempfile import mkdtemp
from threading import Thread
from time import sleep
from uuid import uuid4

from probe_kimi_channel import BASELINE, ROOT, Model, prepare

sys.path.insert(0, str(ROOT / "deploy"))
from probe_claude_mailbox_wake import require
from probe_codex_mailbox_wake import mailbox_fixture, timestamp
from probe_pi_listener_exit import terminal, wait_for

ROLE = "fixture-kimi-lifecycle"


def observe(path):
    event = json.load(sys.stdin)
    fields = ("hook_event_name", "source", "reason", "session_id", "client_type")
    with path.open("a", encoding="utf-8") as audit:
        print(json.dumps({key: event[key] for key in fields if key in event}), file=audit)


def send(pty, line):
    os.write(pty.master, line.encode())
    sleep(0.25)
    os.write(pty.master, b"\r")


def probe(binary, work, model, linked):
    env = prepare(work, model, "default")
    env.update(
        TMP=env["TMPDIR"], TEMP=env["TMPDIR"], XDG_CACHE_HOME=str(work / "cache"),
        XDG_CONFIG_HOME=str(work / "config"), XDG_DATA_HOME=str(work / "data"),
        XDG_STATE_HOME=str(work / "state"),
    )
    home = work / "kimi"
    (home / "mcp.json").unlink()
    audit = work / "lifecycle.jsonl"
    command = shlex.join([sys.executable, "-B", str(Path(__file__).resolve()), "--hook", str(audit)])
    (home / "config.toml").write_text("\n".join(
        f"[[hooks]]\nevent = {json.dumps(event)}\ncommand = {json.dumps(command)}\n"
        for event in ("SessionStart", "SessionEnd", "Stop")
    ), encoding="utf-8")

    def events():
        if not audit.exists():
            return []
        return [json.loads(line) for line in audit.read_text().splitlines()]

    def leave(pty, slash, session):
        begin = len(events())
        send(pty, slash)
        wait_for(lambda: pty.process.poll() is not None, slash, pty)
        require(pty.process.returncode == 0, f"Kimi Code {slash} failed")
        require(any(event["hook_event_name"] == "SessionEnd" and event.get("reason") == "exit"
                    and event["session_id"] == session for event in events()[begin:]),
                f"Kimi Code {slash} did not emit an exit for the exact session")

    def resumed(count, session):
        return sum(event["hook_event_name"] == "SessionStart" and event.get("source") == "resume"
                   and event["session_id"] == session for event in events()) == count

    transcript = work / "exit.tty"
    with terminal([binary], env, transcript) as pty:
        wait_for(lambda: b"No session yet" in transcript.read_bytes(), "the initial Kimi prompt", pty)
        sleep(0.8)
        send(pty, BASELINE)
        saved = wait_for(lambda: next((event for event in events() if event["hook_event_name"] == "Stop"), None),
                         "the first fixture turn to finish", pty)
        session = saved["session_id"]
        leave(pty, "/exit", session)

    command = [binary, "--session", session]
    with terminal(command, env, work / "quit.tty") as pty:
        wait_for(lambda: resumed(1, session), "the exact Kimi resume", pty)
        leave(pty, "/quit", session)
    print("Kimi Code /exit and /quit emitted SessionEnd(exit). The exact session emitted SessionStart(resume).")

    with terminal(command, env, work / "switch.tty") as pty:
        wait_for(lambda: resumed(2, session), "the second Kimi resume", pty)
        begin = len(events())
        send(pty, "/new")

        def switched():
            received = events()[begin:]
            if any(event["hook_event_name"] == "SessionEnd" and event.get("reason") == "exit"
                   and event["session_id"] == session for event in received):
                return next((event["session_id"] for event in received if event["hook_event_name"] == "SessionStart"
                             and event["session_id"] != session), None)
            return None

        replacement = wait_for(switched, "the native in-process session switch", pty)
        require(pty.process.poll() is None, "Kimi Code /new exited the terminal")
        send(pty, BASELINE)
        wait_for(lambda: any(event["hook_event_name"] == "Stop" and event["session_id"] == replacement
                             for event in events()), "the new session's first fixture turn", pty)
        leave(pty, "/quit", replacement)
    require(all(event.get("client_type") == "kimi_code_cli" for event in events()),
            "Kimi Code changed the hook's native client identity")
    print("Kimi Code /new emitted the same exit reason for the old session and kept its terminal process alive.")
    if linked:
        probe_listener_exit(work, env, session, events, leave)


def probe_listener_exit(work, env, session, events, leave):
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb for the linked listener probe")
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    env["REASONBRAID_CLI_STATE"] = str((work / "cli").relative_to(ROOT))
    config = work / "kimi/config.toml"
    observer = shlex.join([str(rb), "mailbox", "listener", "kimi-hook", "--as", ROLE])
    with config.open("a", encoding="utf-8") as settings:
        for event in ("SessionStart", "SessionEnd"):
            print(f"\n[[hooks]]\nevent = {json.dumps(event)}\ncommand = {json.dumps(observer)}", file=settings)

    def cli(*args, payload=None):
        result = subprocess.run([rb, "mailbox", *args], cwd=ROOT, env=env, input=payload,
                                text=True, capture_output=True, timeout=10)
        require(result.returncode == 0, result.stderr.strip() or result.stdout)
        return result.stdout

    def configure(mailbox):
        env["REASONBRAID_KIMI_LAUNCH_ID"] = str(uuid4())
        cli("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--enroll", ROLE, "--kimi-session", session)
        grant = {"role_id": role, "session_id": session, "kimi_home": str((work / "kimi").relative_to(ROOT)),
                 "senders": [sender], "kinds": ["question"], "since": timestamp(-60),
                 "expires_at": timestamp(300), "paused": True}
        cli("wake", "kimi-configure", "--as", ROLE, payload=json.dumps(grant))

    def status():
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", ROLE))

    def ready():
        report = status()
        if report["stream"] == "ready":
            return report["owner"]["worker"]["registration"]
        return None

    def native_resume(pty, begin):
        wait_for(lambda: any(event["hook_event_name"] == "SessionStart" and event.get("source") == "resume"
                             and event["session_id"] == session for event in events()[begin:]),
                 "the enrolled Kimi session reopening through its launcher", pty)
        wait_for(lambda: status()["harness"]["state"] == "starting",
                 "the ReasonBraid lifecycle callback for that resume", pty)

    def released(registration):
        report = status()
        return not report["owned"] and report.get("session_exit", {}).get("registration") == registration

    terminal_args = [rb, "mailbox", "listener", "kimi-terminal", "--as", ROLE]
    with mailbox_fixture(role, sender, enrollment=(ROLE, tenant)) as (mailbox, _, _):
        env["REASONBRAID_SERVER"] = mailbox
        try:
            configure(mailbox)
            registration = wait_for(ready, "the initial managed Kimi listener")
            begin = len(events())
            with terminal(terminal_args, env, work / "linked-switch.tty") as pty:
                native_resume(pty, begin)
                send(pty, "/new")
                new_session = wait_for(lambda: next((event["session_id"] for event in events()[begin:]
                                                     if event["hook_event_name"] == "SessionStart"
                                                     and event["session_id"] != session), None),
                                       "the different Kimi session", pty)
                require(ready() == registration, "A session switch stopped the listener")
                send(pty, BASELINE)
                wait_for(lambda: any(event["hook_event_name"] == "Stop" and event["session_id"] == new_session
                                     for event in events()[begin:]), "the switched session's first fixture turn", pty)
                leave(pty, "/quit", new_session)
            require(ready() == registration, "Quitting a switched Kimi session stopped the enrolled listener")

            configure(mailbox)
            begin = len(events())
            with terminal(terminal_args, env, work / "linked-exit.tty") as pty:
                native_resume(pty, begin)
                leave(pty, "/exit", session)
            wait_for(lambda: released(registration), "the exact Kimi listener's retained exit")
            print("The linked listener survived /new and quitting the new session, then stopped on the enrolled terminal exit.")
        finally:
            cli("listener", "stop", "--as", ROLE)
            wait_for(lambda: not status()["owned"], "the fixture listener stopping")


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--hook":
        observe(Path(sys.argv[2]))
        return
    binary = shutil.which("kimi")
    require(binary, "Install the stock Kimi CLI")
    require(sys.argv[1:] in ([], ["--linked"]), "Use --linked to verify the checkout listener")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="kimi-terminal-lifecycle.", dir=ROOT / "target"))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    with ThreadingHTTPServer(("127.0.0.1", 0), Model) as model:
        model.calls = []
        thread = Thread(target=model.serve_forever)
        thread.start()
        try:
            probe(binary, work, model, linked="--linked" in sys.argv[1:])
        finally:
            model.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
