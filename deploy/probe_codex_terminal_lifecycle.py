#!/usr/bin/env python3
"""Observe stock Codex hooks during orderly terminal departure and return."""

import argparse
from contextlib import nullcontext
import json
import os
from pathlib import Path
from queue import Queue
import re
import signal
import shlex
import shutil
import subprocess
import sys
from tempfile import mkdtemp
from time import monotonic, sleep

from probe_codex_mailbox_wake import (
    ROOT, app_server, isolate_codex, local_directory, require, terminal_provider_fixture,
)
from probe_pi_listener_exit import terminal, wait_for
from probe_harness_startup import ANSWER, response_stream


def record(audit):
    event = json.load(sys.stdin)
    fields = ("hook_event_name", "source", "reason", "session_id")
    row = {field: event[field] for field in fields if field in event}
    with audit.open("a", encoding="utf-8") as output:
        print(json.dumps(row), file=output)


def seed(codex, workspace, endpoint, env):
    result = subprocess.run(
        [codex, "exec", "--remote", f"unix://{endpoint}", "--json", "Synthetic baseline"],
        cwd=workspace, env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=20,
    )
    require(result.returncode == 0, f"Could not seed the local fixture: {result.stderr[-1000:]}")
    events = [json.loads(line) for line in result.stdout.splitlines()]
    require(any(event["type"] == "turn.completed" for event in events), "Fixture baseline did not finish")
    return next(event["thread_id"] for event in events if event["type"] == "thread.started")


def pause_input(tui):
    # Let the renderer drain the PTY and Codex finish its paste-burst window.
    deadline = monotonic() + 0.3
    while monotonic() < deadline:
        tui.drain()
        sleep(0.01)


def type_line(tui, line):
    os.write(tui.master, line.encode())
    pause_input(tui)
    tui.send("")


def wait_for_history(tui, transcript):
    restricted = b"Open restricted"
    review = b"Trust all and continue"
    baseline = ANSWER.encode()
    pending = [restricted, review, baseline]

    def prompt():
        screen = re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", transcript.read_bytes())
        compact = b"".join(screen.split())
        return next((label for label in pending if b"".join(label.split()) in compact), None)

    while True:
        ready = wait_for(prompt, "restored history or fixture startup prompt", tui)
        if ready == baseline:
            return
        pending.remove(ready)
        if ready == review:
            require(b"3 hooks are new or changed" in transcript.read_bytes(), "Unexpected hook source in fixture")
            os.write(tui.master, b"\x1b[B")
            pause_input(tui)
        tui.send("")


def probe(codex, work, port, responses, *, remote):
    workspace = work / "workspace"
    workspace.mkdir(mode=0o700)
    env = isolate_codex(work, port)
    env["TERM"] = "xterm-256color"
    endpoint = work / "s"
    audit = work / "hooks.jsonl"
    state = work / "codex"
    config = state / "config.toml"
    with config.open("a", encoding="utf-8") as settings:
        print(f'\n[projects.{json.dumps(str(ROOT))}]\ntrust_level = "untrusted"', file=settings)
    with app_server(codex, env, work, endpoint, "seed"):
        session = seed(codex, workspace, endpoint, env)
    config.write_text(config.read_text().replace("hooks = false", "hooks = true"), encoding="utf-8")
    callback = shlex.join([sys.executable, "-B", str(Path(__file__).resolve()), "--record", str(audit)])
    (state / "hooks.json").write_text(json.dumps({"hooks": {
        name: [{"hooks": [{"type": "command", "command": callback}]}]
        for name in ("SessionStart", "SessionEnd", "Stop")
    }}), encoding="utf-8")

    def events():
        if not audit.exists():
            return []
        # A concurrent hook may be writing the next record.
        lines = audit.read_text().splitlines(keepends=True)
        return [json.loads(line) for line in lines if line.endswith("\n")]

    server = app_server(codex, env, work, endpoint, "server") if remote else nullcontext()
    transport = ["--remote", f"unix://{endpoint}"] if remote else ["--no-daemon"]
    args = [codex, "resume", *transport, "--no-alt-screen", session]
    with server as daemon:
        for slash in ("/exit", "/quit"):
            transcript = work / f"{slash[1:]}.tty"
            begin = len(events())
            with terminal(args, env, transcript, cwd=workspace) as tui:
                wait_for_history(tui, transcript)
                require(not events()[begin:], "The fixture emitted a lifecycle hook before the first prompt")
                answer = f"Synthetic reply before {slash}"
                responses.put(lambda: (200, "text/event-stream", response_stream(answer=answer)))
                type_line(tui, "Synthetic follow-up")
                wait_for(lambda: answer.encode() in transcript.read_bytes(), "the current fixture reply", tui)
                wait_for(lambda: any(event["hook_event_name"] == "Stop" for event in events()[begin:]),
                         "the current turn's Stop hook", tui)
                type_line(tui, slash)
                wait_for(lambda: tui.process.poll() is not None, slash, tui)
                require(tui.process.returncode == 0, f"Codex {slash} failed")
            require(not remote or daemon.poll() is None, "Closing the Codex terminal stopped its remote server")
            current = events()[begin:]
            expected = [{"hook_event_name": "Stop", "session_id": session}]
            if not remote or slash == "/exit":
                expected.insert(0, {"hook_event_name": "SessionStart", "source": "resume", "session_id": session})
            if not remote:
                expected.append({"hook_event_name": "SessionEnd", "reason": "other", "session_id": session})
            require(current == expected, f"Unexpected lifecycle for {slash}: {current}")

        if remote:
            transcript = work / "client-loss.tty"
            begin = len(events())
            with terminal(args, env, transcript, cwd=workspace) as tui:
                wait_for_history(tui, transcript)
                tui.kill_group()
                require(tui.process.wait(timeout=5) == -signal.SIGKILL, "Expected abrupt client loss")
            require(daemon.poll() is None and not events()[begin:],
                    "Remote client loss ended the fixture session")

    if remote:
        print("Remote: /exit, /quit and abrupt client loss kept App Server alive without an immediate SessionEnd.")
        print("Remote: the first turn emitted SessionStart(resume). Reattaching to the loaded thread emitted none.")
    else:
        print("Embedded: both exit aliases emitted SessionEnd(other) for the exact thread.")
        print("Embedded: each exact reopen emitted SessionStart(resume) on its first turn.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--codex", default=shutil.which("codex"))
    parser.add_argument("--record", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.record:
        record(args.record)
        return
    require(args.codex is not None, "Install Codex or pass --codex")
    directory = Path(mkdtemp(prefix="ce-", dir=local_directory(ROOT, "target")))
    print(f"Isolated diagnostics: {directory.relative_to(ROOT)}", flush=True)
    responses = Queue()
    with terminal_provider_fixture(responses) as (port, _):
        for mode in ("embedded", "remote"):
            work = directory / mode
            work.mkdir(mode=0o700)
            probe(Path(args.codex).resolve(), work, port, responses, remote=mode == "remote")


if __name__ == "__main__":
    main()
