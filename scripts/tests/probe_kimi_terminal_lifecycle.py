#!/usr/bin/env python3
"""Verify stock Kimi terminal lifecycle and wake before and after host recovery."""

from contextlib import ExitStack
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
from probe_coordinator_grant_wake import CoordinatorExchange
from probe_mailbox_host_supervisor import local_supervisor
from probe_native_capacity_gate import pause_at_idle
from probe_pi_listener_exit import terminal, wait_for

ROLE = "fixture-kimi-lifecycle"
TERMINAL_TURN = "Complete the enrolled terminal control."


class FailureModel(Model):
    def do_POST(self):
        if not self.server.reject_fixture_turn:
            return super().do_POST()
        self.rfile.read(int(self.headers["Content-Length"]))
        payload = b'{"error":{"type":"invalid_request_error","message":"isolated fixture error"}}'
        self.send_response(400)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)


def observe(path):
    event = json.load(sys.stdin)
    fields = ("hook_event_name", "source", "reason", "session_id", "client_type", "turn_id")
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


def wait_for_input(pty, *, after_session=None):
    # Lifecycle hooks can fire before Kimi can accept terminal input.
    transcript = Path(pty.transcript.name)

    def prompt_ready():
        output = transcript.read_bytes()
        if after_session is not None:
            marker = f"Started a new session ({after_session}).".encode()
            _, matched, output = output.rpartition(marker)
            if not matched:
                return False
        return b" > \x1b[7m" in output

    wait_for(prompt_ready, "the ready Kimi input prompt", pty)


def probe(binary, work, model, mode):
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
    lifecycle = ("SessionStart", "SessionEnd", "Stop")
    if mode == "--terminal-failure":
        lifecycle += ("StopFailure",)
    (home / "config.toml").write_text("\n".join(
        f"[[hooks]]\nevent = {json.dumps(event)}\ncommand = {json.dumps(command)}\n"
        for event in lifecycle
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

    if mode in ("--enrolled-wake", "--retained-wake", "--coordinator-wake"):
        probe_listener_exit(work, env, session, events, leave, enrolled_model=model,
                            retained=mode == "--retained-wake", coordinator_wake=mode == "--coordinator-wake")
        return
    if mode == "--terminal-failure":
        probe_listener_exit(work, env, session, events, leave, failure_model=model)
        return

    command = [binary, "--session", session]
    with terminal(command, env, work / "quit.tty") as pty:
        wait_for(lambda: resumed(1, session), "the exact Kimi resume", pty)
        wait_for_input(pty)
        leave(pty, "/quit", session)
    print("Kimi Code /exit and /quit emitted SessionEnd(exit). The exact session emitted SessionStart(resume).")

    with terminal(command, env, work / "switch.tty") as pty:
        wait_for(lambda: resumed(2, session), "the second Kimi resume", pty)
        wait_for_input(pty)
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
        wait_for_input(pty, after_session=replacement)
        send(pty, BASELINE)
        wait_for(lambda: any(event["hook_event_name"] == "Stop" and event["session_id"] == replacement
                             for event in events()), "the new session's first fixture turn", pty)
        leave(pty, "/quit", replacement)
    require(all(event.get("client_type") == "kimi_code_cli" for event in events()),
            "Kimi Code changed the hook's native client identity")
    print("Kimi Code /new emitted the same exit reason for the old session and kept its terminal process alive.")
    if mode == "--linked":
        probe_listener_exit(work, env, session, events, leave)


def probe_listener_exit(work, env, session, events, leave, *, enrolled_model=None, retained=False,
                        failure_model=None, coordinator_wake=False):
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb for the linked listener probe")
    role, sender, tenant = (f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "ten"))
    exchange = CoordinatorExchange(role, sender, tenant) if coordinator_wake else None
    state = work / "cli"
    snapshot = state / "state.json"
    env["REASONBRAID_CLI_STATE"] = str(state.relative_to(ROOT))
    config = work / "kimi/config.toml"
    observer = shlex.join([str(rb), "mailbox", "listener", "kimi-hook", "--as", ROLE])
    lifecycle = ("SessionStart", "SessionEnd", "Stop") if enrolled_model is not None else ("SessionStart", "SessionEnd")
    if failure_model is not None:
        lifecycle += ("Stop", "StopFailure")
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
        if not retained:
            env["REASONBRAID_KIMI_LAUNCH_ID"] = launch
        args = ("connect", f"{mailbox}/onboarding?tenant_id={tenant}", "--enroll", ROLE)
        grant = {"session_id": session, "kimi_home": str((work / "kimi").relative_to(ROOT)),
                 "senders": [sender], "kinds": ["other" if coordinator_wake else "question"], "since": timestamp(-60),
                 "expires_at": timestamp(300)}
        if enrolled_model is not None:
            profile = work / "onboarding.json"
            write_private(profile, {"server": mailbox, "tenant_id": tenant, "role": ROLE,
                                    "launch_id": launch, "grant": grant})
            if retained:
                state.mkdir(mode=0o700)
                write_private(snapshot, {"version": 3, "principals": {
                    ROLE: {"kind": "role", "id": role, "tenant": tenant, "server": mailbox},
                }, "threads": {}})
                require(not status()["owned"], "The saved Kimi enrollment already had a watcher")
                cli("listener", "save-wake-profile", "--as", ROLE, "--harness", "kimi", "--profile",
                    str(profile.relative_to(ROOT)))
            else:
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
        wait_for_input(pty)
        return event["launch_id"]

    def released(registration):
        report = status()
        return not report["owned"] and report.get("session_exit") == {
            "registration": registration, "native": {"harness": "kimi", "session": session},
        }

    catalog = work / "host-mailboxes.json"

    def verify_catalog(compliance, supervision, lifecycle):
        command = [sys.executable, "-B", "deploy/supervise_mailboxes.py", "--check-health",
                   "--catalog", catalog.relative_to(ROOT).as_posix()]
        catalog_env = {**env, "PATH": f"{rb.parent}{os.pathsep}{env['PATH']}"}
        result = subprocess.run(command, cwd=ROOT, env=catalog_env, text=True, capture_output=True, timeout=15)
        healthy = compliance == "healthy"
        require(result.returncode == (0 if healthy else 1), result.stderr or result.stdout)
        row, = json.loads(result.stdout)["enrollments"]
        require(row["ok"] == healthy and row["role"] == ROLE and session not in result.stdout
                and row["native_pairing"]["state"] == "matching" and row["supervision"]["state"] == supervision
                and row["lifecycle"]["state"] == lifecycle and row["compliance"]["state"] == compliance,
                f"Unexpected lifecycle or compliance in the Kimi Code catalog: {row}")

    def completed(message):
        report = status()
        wake = report["harness"]["wake"]
        attempt = wake.get("last_attempt") or {}
        if attempt.get("status") != "completed":
            return None
        binding = report["owner"]["binding"]
        settlements = state / "listeners" / binding / "kimi-wake-receipts" / session / "settled-index/state.json"
        entries = json.loads(settlements.read_text(encoding="utf-8"))["entries"]
        return report if message in entries else None

    terminal_args = [rb, "mailbox", "listener", "kimi-terminal", "--as", ROLE]
    with (mailbox_fixture(role, sender, enrollment=(ROLE, tenant),
                          on_request=exchange.handle if exchange is not None else None) as (mailbox, arrive, _),
          ExitStack() as supervisor):
        env["REASONBRAID_SERVER"] = mailbox
        try:
            configure(mailbox)
            if retained:
                saved_enrollment = snapshot.read_bytes()
                host_command = [sys.executable, "-B", str(ROOT / "deploy/supervise_mailboxes.py"),
                                "--worktree", "--saved-state-dir", str(state.relative_to(ROOT))]
                host_env = env | {"PATH": os.pathsep.join((str(rb.parent), env["PATH"]))}
                supervisor.enter_context(local_supervisor(host_command, ROOT, host_env, work / "host-recovery.log"))
                wait_for(lambda: (status().get("harness") or {}).get("wake"), "the recovered saved Kimi wake grant")
            registration = wait_for(ready, "the initial managed Kimi listener")
            if failure_model is not None:
                begin = len(events())
                with terminal(terminal_args, env, work / "terminal-failure.tty") as pty:
                    launch = native_resume(pty, begin)
                    failure_model.reject_fixture_turn = True
                    try:
                        send(pty, TERMINAL_TURN)
                        event = wait_for(lambda: next((record for record in events()[begin:]
                                                      if record["hook_event_name"] == "StopFailure"
                                                      and record["session_id"] == session
                                                      and record["launch_id"] == launch), None),
                                         "the paired native failure hook", pty)
                    finally:
                        failure_model.reject_fixture_turn = False
                    print(f"KIMI-TERMINAL-FAILURE: native hook supplied turn ID: {event.get('turn_id') is not None}")
                    failure = wait_for(lambda: status()["harness"].get("last_failure"),
                                       "the protected terminal failure observation", pty)
                    require(failure.get("turn_id") == event.get("turn_id")
                            and failure.keys() <= {"turn_id", "source", "observed_at"}
                            and failure.get("source") == "StopFailure" and failure.get("observed_at"),
                            "the observation carried an unexpected turn identity or fields")
                    send(pty, BASELINE)
                    wait_for(lambda: status()["harness"]["state"] == "idle", "a later ordinary turn", pty)
                    require(status()["harness"]["last_failure"] == failure, "a later turn replaced the failure")
                    leave(pty, "/exit", session)
                wait_for(lambda: released(registration), "an exact intentional exit")
                require(status()["harness"]["last_failure"] == failure, "exit lost the failure observation")
                print("KIMI-TERMINAL-FAILURE: the exact terminal retained its failure after recovery and exit.")
                return
            if enrolled_model is not None:
                begin = len(events())
                with terminal(terminal_args, env, work / "enrolled-wake.tty") as pty:
                    launch = native_resume(pty, begin)
                    send(pty, TERMINAL_TURN)
                    wait_for(lambda: any(event["hook_event_name"] == "Stop" and event["session_id"] == session
                                         and event["launch_id"] == launch for event in events()[begin:]),
                             "the enrolled terminal's ordinary turn", pty)
                    wait_for(lambda: status()["harness"]["state"] == "idle", "the enrolled idle observation", pty)
                    if retained:
                        pause_at_idle("kimi", session, registration)
                    request_count = len(enrolled_model.calls)
                    if exchange is None:
                        message = arrive()
                    else:
                        grant, _ = exchange.issue(work, rb, mailbox, env, cli, ROLE)
                        wake = grant["wake"]
                        require(wake["state"] == "observed" and wake["stream"] == "ready" and wake["owned"],
                                "The coordinator did not observe the paired Kimi Code listener")
                        message = grant["delivery"]["notice_message"]
                    sleep(2.1)
                    require(status()["harness"]["wake"]["state"] == "awaiting_close"
                            and len(enrolled_model.calls) == request_count,
                            "An arrival started another turn while the native terminal was alive")
                    pty.kill_group()
                    pty.process.wait(timeout=5)

                arrivals = [message]
                for turn in range(2 if retained else 1):
                    if turn:
                        request_count = len(enrolled_model.calls)
                        message = arrive()
                        arrivals.append(message)
                    report = wait_for(lambda: completed(message), f"exact settlement of enrolled wake {turn + 1}")
                    require(report["harness"]["wake"].get("close_source") == "host_process_departure"
                            and report["owner"]["worker"]["registration"] == registration
                            and report["stream"] == "ready", "The wake lost its departure evidence or listener")
                    require(report.get("session_exit") is None, "Abrupt departure was reported as intentional exit")
                    calls = enrolled_model.calls[request_count:]
                    require(len(calls) == 1 and BASELINE in json.dumps(calls[0])
                            and TERMINAL_TURN in json.dumps(calls[0])
                            and "ReasonBraid mail is waiting. Check your enrolled inbox." in json.dumps(calls[0]),
                            "The wake did not run once in the saved conversation")
                messages = json.loads(cli("inbox", "--as", ROLE, "--json"))["messages"]
                require(sorted(item["message_id"] for item in messages) == sorted(arrivals),
                        "The enrolled wake lost or duplicated its queued mail")
                if coordinator_wake:
                    require(messages[0]["kind"] == "other", "The exact coordinator grant changed its notice kind")
                if retained:
                    binding = state / "listeners" / report["owner"]["binding"]
                    child = binding / "kimi-terminal-child/state.json"
                    departure = json.loads(child.read_text(encoding="utf-8"))
                    grant = binding / "kimi-managed-wake/state.json"
                    saved_grant = json.loads(grant.read_text(encoding="utf-8"))["grant"]
                    try:
                        write_private(child, departure | {"session_id": f"session_{uuid4()}"})
                        refused = subprocess.run(terminal_args, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                                 capture_output=True, text=True, timeout=10)
                        require(refused.returncode != 0 and "fresh host launch UUID" in refused.stderr,
                                "The terminal accepted departure evidence for a different session")
                    finally:
                        write_private(child, departure)
                    begin = len(events())
                    with terminal(terminal_args, env, work / "retained-exit.tty") as pty:
                        replacement = native_resume(pty, begin)
                        require(replacement != launch, "Kimi reused the departed launch UUID")
                        require(json.loads(grant.read_text(encoding="utf-8"))["grant"] == saved_grant,
                                "The recovered Kimi launch changed the saved grant")
                        leave(pty, "/exit", session)
                    wait_for(lambda: released(registration), "the recovered listener releasing on an intentional exit")
                    sleep(0.35)
                    require(released(registration), "Host recovery restarted an intentionally exited listener")
                    require(snapshot.read_bytes() == saved_enrollment, "Host recovery rewrote the saved Kimi enrollment")
                    print("Stock Kimi Code settled two saved-session wakes on one recovered listener and retained /exit.")
                elif coordinator_wake:
                    print("The coordinator grant stayed queued while the Kimi Code terminal was alive. "
                          "After native departure, the exact saved session woke once.")
                else:
                    print("Stock Kimi Code first enrollment held mail while its terminal lived, then woke the saved session once.")
                return

            write_private(catalog, {"enrollments": [{
                "working_directory": ".", "state_directory": state.relative_to(ROOT).as_posix(),
                "role": ROLE, "native_session": f"kimi:{session}",
            }]})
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
                wait_for_input(pty, after_session=new_session)
                send(pty, BASELINE)
                wait_for(lambda: any(event["hook_event_name"] == "Stop" and event["session_id"] == new_session
                                     for event in events()[begin:]), "the switched session's first fixture turn", pty)
                leave(pty, "/quit", new_session)
            require(ready() == registration, "Quitting a switched Kimi session stopped the enrolled listener")
            verify_catalog("healthy", "supervised", "clear")

            configure(mailbox)
            begin = len(events())
            with terminal(terminal_args, env, work / "linked-exit.tty") as pty:
                native_resume(pty, begin)
                leave(pty, "/exit", session)
            wait_for(lambda: released(registration), "the exact Kimi listener's retained exit")
            verify_catalog("intentional_exit", "absent", "expected_session_exit")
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
                verify_catalog("healthy", "supervised", "clear")
                leave(pty, "/quit", session)
            wait_for(lambda: released(replacement), "the resumed listener's recorded exit")
            verify_catalog("intentional_exit", "absent", "expected_session_exit")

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
    modes = ("--linked", "--enrolled-wake", "--retained-wake", "--coordinator-wake", "--terminal-failure")
    require(len(sys.argv) == 1 or (len(sys.argv) == 2 and sys.argv[1] in modes),
            "Use --linked, --enrolled-wake, --retained-wake, --coordinator-wake, or --terminal-failure")
    mode = sys.argv[1] if len(sys.argv) == 2 else None
    os.umask(0o077)
    work = Path(mkdtemp(prefix="kimi-terminal-lifecycle.", dir=ROOT / "target"))
    print(f"Probe diagnostics: {work.relative_to(ROOT)}", flush=True)
    handler = FailureModel if mode == "--terminal-failure" else Model
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as model:
        model.calls = []
        model.reject_fixture_turn = False
        thread = Thread(target=model.serve_forever)
        thread.start()
        try:
            probe(binary, work, model, mode)
        finally:
            model.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
