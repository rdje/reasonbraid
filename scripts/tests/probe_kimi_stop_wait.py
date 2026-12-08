#!/usr/bin/env python3
"""Check a mailbox-driven Stop continuation in one owned stock Kimi terminal."""

import errno
import fcntl
from http.server import ThreadingHTTPServer
import json
import os
from pathlib import Path
import pty
from select import select
import shlex
import shutil
import signal
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import termios
from threading import Thread
from time import monotonic, sleep
from uuid import uuid4

from probe_kimi_channel import BASELINE, ROOT, Model, prepare

sys.path.insert(0, str(ROOT / "deploy"))
from probe_claude_cli_mailbox_wake import write_private
from probe_claude_mailbox_wake import require
from probe_codex_mailbox_wake import mailbox_fixture


ROLE = "fixture-kimi-wait"
CHECK_INBOX = "ReasonBraid mail is waiting. Check your enrolled inbox."


def observe(directory):
    event = json.load(sys.stdin)
    fields = ("hook_event_name", "session_id", "turn_id", "stop_hook_active", "origin_kind")
    with (directory / "turns.jsonl").open("a") as output:
        output.write(json.dumps({key: event[key] for key in fields if key in event}) + "\n")
    if event["hook_event_name"] != "Stop" or event.get("stop_hook_active"):
        return 0

    result = subprocess.run([os.environ["FIXTURE_RB"], "mailbox", "wait", "--as", ROLE,
                             "--seconds", "12", "--json"], text=True, capture_output=True, timeout=15)
    if result.returncode:
        (directory / "wait-error.txt").write_text(result.stderr)
        return 0
    page = json.loads(result.stdout)
    if page["messages"]:
        write_private(directory / "arrival.json", {"message": page["messages"][0]["message_id"]})
        print(CHECK_INBOX, file=sys.stderr)
        return 2
    return 0


def probe(binary, rb, directory, mailbox, role, arrive, ready, model):
    env = prepare(directory, model, "default")
    home = directory / "kimi"
    (home / "mcp.json").unlink()
    command = shlex.join([sys.executable, "-B", str(Path(__file__).resolve()), "--hook", str(directory)])
    (home / "config.toml").write_text("\n".join(
        f"[[hooks]]\nevent = {json.dumps(event)}\ncommand = {json.dumps(command)}\ntimeout = 20\n"
        for event in ("SessionStart", "TurnStarted", "Stop")
    ))
    state = directory / "mailbox"
    state.mkdir(mode=0o700)
    write_private(state / "state.json", {"version": 1, "threads": {}, "principals": {
        ROLE: {"id": role, "kind": "role", "tenant": f"ten_{uuid4()}"},
    }})
    env.update(FIXTURE_RB=str(rb), REASONBRAID_CLI_STATE=str(state), REASONBRAID_SERVER=mailbox)

    event_path = directory / "turns.jsonl"
    output = bytearray()
    pid, terminal = pty.fork()
    if pid == 0:
        os.chdir(directory)
        os.execve(binary, [binary], env)
    fcntl.ioctl(terminal, termios.TIOCSWINSZ, struct.pack("HHHH", 44, 120, 0, 0))

    def records(kind):
        if not event_path.exists():
            return []
        events = (json.loads(line) for line in event_path.read_text().splitlines())
        return [event for event in events if event["hook_event_name"] == kind]

    def until(check, seconds):
        deadline = monotonic() + seconds
        while monotonic() < deadline:
            if check():
                return True
            if terminal in select([terminal], [], [], 0.1)[0]:
                try:
                    output.extend(os.read(terminal, 65536))
                except OSError as error:
                    if error.errno == errno.EIO:
                        raise RuntimeError("The owned Kimi terminal exited") from error
                    raise
        return bool(check())

    def prompt_baseline():
        os.write(terminal, BASELINE.encode())
        sleep(0.25)
        os.write(terminal, b"\r")

    try:
        require(until(lambda: b"No session yet" in output, 15), "Kimi did not reach its prompt")
        sleep(0.8)
        prompt_baseline()
        if not until(ready.is_set, 6) and not records("TurnStarted"):
            prompt_baseline()
        require(until(ready.is_set, 12), "The Stop hook did not subscribe to the real mailbox wait")
        require(len(model.calls) == 1, "The Stop hook started a provider turn before mail")
        first = arrive()
        require(until(lambda: len(records("Stop")) == 2, 15), "Kimi did not complete the Stop continuation")
        turns = records("TurnStarted")
        require(len(turns) == 2 and len({event["session_id"] for event in turns}) == 1,
                "The mailbox continuation did not use the same terminal session")
        require(json.loads((directory / "arrival.json").read_text())["message"] == first,
                "The native continuation used a different mailbox arrival")
        require(len(model.calls) == 2 and CHECK_INBOX in json.dumps(model.calls[-1]),
                "The continuation did not give the fixed inbox check to the provider")
        require(records("Stop")[-1].get("stop_hook_active") is True,
                "Kimi did not identify the bounded Stop continuation")
        arrive()
        require(not until(lambda: len(model.calls) > 2, 3), "An already idle Kimi terminal started an extra turn")
    finally:
        if os.waitpid(pid, os.WNOHANG)[0] == 0:
            try:
                os.killpg(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
        os.close(terminal)


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--hook":
        return observe(Path(sys.argv[2]))
    binary = shutil.which("kimi")
    rb = ROOT / "target/debug/rb"
    require(binary and rb.is_file(), "Use the stock Kimi CLI and a built checkout rb")
    role, sender = f"rol_{uuid4()}", f"rol_{uuid4()}"
    with (TemporaryDirectory(prefix="kimi-stop-mailbox-", dir=ROOT / "target") as location,
          mailbox_fixture(role, sender) as (mailbox, arrive, ready),
          ThreadingHTTPServer(("127.0.0.1", 0), Model) as model):
        model.calls = []
        server = Thread(target=model.serve_forever)
        server.start()
        try:
            probe(binary, rb, Path(location), mailbox, role, arrive, ready, model)
        finally:
            model.shutdown()
            server.join()
    print("KIMI STOP WAIT: real mail continued the same terminal once during the native Stop hook")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
