#!/usr/bin/env python3
"""Verify the stock Kimi terminal's exit, resume, session switch and enrolled wake."""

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
from probe_claude_cli_mailbox_wake import write_private
from probe_claude_mailbox_wake import require
from probe_codex_mailbox_wake import mailbox_fixture, timestamp
from probe_pi_listener_exit import terminal, wait_for

ROLE = "fixture-kimi-lifecycle"


def observe(path):
    event = json.load(sys.stdin)
    fields = ("hook_event_name", "source", "reason", "session_id", "client_type")
    record = {key: event[key] for key in fields if key in event}
    launch = os.environ.get("REASONBRAID_KIMI_LAUNCH_ID")
    if launch:
        record["launch_id"] = launch
    with path.open("a", encoding="utf-8") as audit:
        print(json.dumps(record), file=audit)


def send(pty, line):
    os.write(pty.master, line.encode())
    sleep(0.25)
    os.write(pty.master, b"\r")


def probe(binary, work, model, linked, enrolled_wake):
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

    if enrolled_wake:
        probe_listener_exit(work, env, session, events, leave, enrolled_model=model)
        return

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


def probe_listener_exit(work, env, session, events, leave, *, enrolled_model=None):
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb for the linked listener probe")
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    env["REASONBRAID_CLI_STATE"] = str((work / "cli").relative_to(ROOT))
    config = work / "kimi/config.toml"
    observer = shlex.join([str(rb), "mailbox", "listener", "kimi-hook", "--as", ROLE])
    lifecycle = ("SessionStart", "SessionEnd", "Stop") if enrolled_model is not None else ("SessionStart", "SessionEnd")
    with config.open("a", encoding="utf-8") as settings:
        for event in lifecycle:
            print(f"\n[[hooks]]\nevent = {json.dumps(event)}\ncommand = {json.dumps(observer)}", file=settings)

    def cli(*args, payload=None):
        result = subprocess.run([rb, "mailbox", *args], cwd=ROOT, env=env, input=payload,
                                text=True, capture_output=True, timeout=10)
        require(result.returncode == 0, result.stderr.strip() or result.stdout)
        return result.stdout

    def configure(mailbox):
        launch = str(uuid4())
        env["REASONBRAID_KIMI_LAUNCH_ID"] = launch
        args = ("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--enroll", ROLE)
        grant = {"session_id": session, "kimi_home": str((work / "kimi").relative_to(ROOT)),
                 "senders": [sender], "kinds": ["question"], "since": timestamp(-60),
                 "expires_at": timestamp(300)}
        if enrolled_model is not None:
            profile = work / "onboarding.json"
            write_private(profile, {"server": mailbox, "tenant_id": tenant, "role": ROLE,
                                    "launch_id": launch, "grant": grant})
            env["REASONBRAID_KIMI_ONBOARDING_PROFILE"] = str(profile.relative_to(ROOT))
            require("Saved the host Kimi Code wake grant" in cli(*args),
                    "Enrollment did not install the first host grant")
        else:
            cli(*args, "--kimi-session", session)
            cli("wake", "kimi-configure", "--as", ROLE, payload=json.dumps(dict(grant, role_id=role, paused=True)))

    def status():
        return json.loads(cli("listener", "status", "--stream", "--owner", "--harness", "--as", ROLE))

    def ready():
        report = status()
        if report["stream"] == "ready":
            return report["owner"]["worker"]["registration"]
        return None

    def native_resume(pty, begin):
        event = wait_for(lambda: next((record for record in events()[begin:]
                                       if record["hook_event_name"] == "SessionStart"
                                       and record.get("source") == "resume"
                                       and record["session_id"] == session), None),
                         "the enrolled Kimi session reopening through its launcher", pty)
        wait_for(lambda: status()["harness"]["state"] == "starting",
                 "the ReasonBraid lifecycle callback for that resume", pty)
        return event["launch_id"]

    def released(registration):
        report = status()
        return not report["owned"] and report.get("session_exit") == {
            "registration": registration, "native": {"harness": "kimi", "session": session},
        }

    terminal_args = [rb, "mailbox", "listener", "kimi-terminal", "--as", ROLE]
    with mailbox_fixture(role, sender, enrollment=(ROLE, tenant)) as (mailbox, arrive, _):
        env["REASONBRAID_SERVER"] = mailbox
        try:
            configure(mailbox)
            registration = wait_for(ready, "the initial managed Kimi listener")
            if enrolled_model is not None:
                begin = len(events())
                with terminal(terminal_args, env, work / "enrolled-wake.tty") as pty:
                    launch = native_resume(pty, begin)
                    send(pty, BASELINE)
                    wait_for(lambda: any(event["hook_event_name"] == "Stop" and event["session_id"] == session
                                         and event["launch_id"] == launch for event in events()[begin:]),
                             "the enrolled terminal's ordinary turn", pty)
                    wait_for(lambda: status()["harness"]["state"] == "idle", "the enrolled idle observation", pty)
                    request_count = len(enrolled_model.calls)
                    message = arrive()
                    sleep(2.1)
                    require(status()["harness"]["wake"]["state"] == "awaiting_close"
                            and len(enrolled_model.calls) == request_count,
                            "An arrival started another turn while the native terminal was alive")
                    pty.kill_group()
                    pty.process.wait(timeout=5)

                def completed():
                    wake = status()["harness"]["wake"]
                    attempt = wake.get("last_attempt") or {}
                    return wake if attempt.get("status") == "completed" else None

                wake = wait_for(completed, "the enrolled saved-session wake completing")
                require(wake.get("close_source") == "host_process_departure" and ready() == registration,
                        "The wake lacked exact departure evidence or replaced the listener")
                require(status().get("session_exit") is None, "Abrupt departure was reported as an intentional exit")
                calls = enrolled_model.calls[request_count:]
                require(len(calls) == 1 and BASELINE in json.dumps(calls[0])
                        and "ReasonBraid mail is waiting. Check your enrolled inbox." in json.dumps(calls[0]),
                        "The wake did not run once in the saved conversation")
                messages = json.loads(cli("inbox", "--as", ROLE, "--json"))["messages"]
                require(any(item["message_id"] == message for item in messages), "The enrolled wake lost its queued mail")
                print("Stock Kimi Code first enrollment held mail while its terminal lived, then woke the saved session once.")
                return

            binding = status()["owner"]["binding"]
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

            message = arrive()
            previous_launch = env["REASONBRAID_KIMI_LAUNCH_ID"]
            begin = len(events())
            with terminal(terminal_args, env, work / "linked-resume.tty") as pty:
                native_launch = native_resume(pty, begin)
                require(native_launch != previous_launch, "Kimi reused the retired host launch")
                replacement = wait_for(ready, "the restored Kimi listener", pty)
                require(replacement != registration, "The old listener registration was reused")
                require(status()["harness"]["wake"]["state"] == "inactive", "Resume changed the paused wake grant")
                messages = json.loads(cli("inbox", "--as", ROLE, "--json"))["messages"]
                require(any(item["message_id"] == message for item in messages), "Queued mail is missing on resume")
                old_exit = {"hook_event_name": "SessionEnd", "reason": "exit", "session_id": session,
                            "client_type": "kimi_code_cli", "cwd": str(ROOT)}
                cli("listener", "kimi-hook", "--as", ROLE, payload=json.dumps(old_exit))
                require(status()["harness"]["state"] == "starting", "A stale launch callback changed the resumed session")
                leave(pty, "/quit", session)
            wait_for(lambda: released(replacement), "the resumed listener's recorded exit")

            # Model interruption after the new grant is durable but before the pairing is updated.
            saved_grant = work / "cli" / "listeners" / binding / "kimi-managed-wake" / "state.json"
            interrupted = json.loads(saved_grant.read_text())
            require(interrupted["launch_id"] == native_launch, "The stored grant has the wrong launch")
            replacement_launch = str(uuid4())
            interrupted.update(launch_id=replacement_launch, replaces_launch_id=native_launch,
                               generation=str(uuid4()))
            write_private(saved_grant, interrupted)
            cli("listener", "stop", "--as", ROLE)
            begin = len(events())
            with terminal(terminal_args, env, work / "linked-manual-stop.tty") as pty:
                require(native_resume(pty, begin) == replacement_launch, "The staged launch was not recovered")
                leave(pty, "/exit", session)
            require(not status()["owned"] and status().get("session_exit") is None,
                    "Reopening after a manual stop restored the listener")
            print("Kimi resumed without re-enrollment, restored queued mail, and recovered a partial launch update while honoring a manual stop.")
        finally:
            cli("listener", "stop", "--as", ROLE)
            wait_for(lambda: not status()["owned"], "the fixture listener stopping")


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--hook":
        observe(Path(sys.argv[2]))
        return
    binary = shutil.which("kimi")
    require(binary, "Install the stock Kimi CLI")
    require(sys.argv[1:] in ([], ["--linked"], ["--enrolled-wake"]),
            "Use --linked to verify the checkout listener or --enrolled-wake for first enrollment")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="kimi-terminal-lifecycle.", dir=ROOT / "target"))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    with ThreadingHTTPServer(("127.0.0.1", 0), Model) as model:
        model.calls = []
        thread = Thread(target=model.serve_forever)
        thread.start()
        try:
            probe(binary, work, model, linked="--linked" in sys.argv[1:], enrolled_wake="--enrolled-wake" in sys.argv[1:])
        finally:
            model.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
