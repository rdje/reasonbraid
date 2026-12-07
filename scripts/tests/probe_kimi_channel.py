#!/usr/bin/env python3
"""Compare opt-in and default Kimi channel pushes in isolated local terminals."""

import argparse
import errno
import fcntl
import http.server
import json
import os
from pathlib import Path
import pty
from queue import Empty, Queue
import select
import shlex
import shutil
import signal
import struct
import sys
import tempfile
import termios
import threading
import time

ROOT = Path(__file__).resolve().parents[2]
METHOD = "notifications/kimi/channel"
BASELINE = "Complete the isolated baseline."
MARKERS = ("reasonbraid-channel-first", "reasonbraid-channel-second")
PROFILES = {
    "default": {},
    "channel-opt-in": {"KIMI_CODE_EXPERIMENTAL_MCP_CHANNEL": "1"},
    "master-opt-in": {"KIMI_CODE_EXPERIMENTAL_FLAG": "1"},
}


def emit(value):
    print(json.dumps({"jsonrpc": "2.0", **value}), flush=True)


def mcp_server(directory):
    """Answer the stdio handshake and emit only explicitly requested markers."""
    messages = Queue()

    def read_requests():
        for line in sys.stdin:
            messages.put(json.loads(line))
        messages.put(None)

    threading.Thread(target=read_requests, daemon=True).start()
    next_marker = 0
    while True:
        try:
            request = messages.get(timeout=0.1)
        except Empty:
            request = {}
        if request is None:
            return
        if request:
            if request.get("method") == "initialize":
                params = request["params"]
                result = {
                    "protocolVersion": params["protocolVersion"],
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "rb-channel-fixture", "version": "1"},
                }
                channel = "channel" in params.get("capabilities", {}).get("experimental", {})
                (directory / "client-channel").write_text(json.dumps(channel))
            elif request.get("method") == "tools/list":
                result = {"tools": []}
                (directory / "tools-listed").touch()
            else:
                result = {}
            if "id" in request:
                emit({"id": request["id"], "result": result})

        if next_marker < len(MARKERS):
            marker = MARKERS[next_marker]
            if (directory / f"send-{marker}").is_file():
                emit({
                    "method": METHOD,
                    "params": {"text": marker, "chatId": "fixture", "serverName": "rb-channel-fixture"},
                })
                (directory / f"sent-{marker}").touch()
                next_marker += 1


class Model(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        self.server.calls.append(json.loads(body))
        common = {"id": "fixture", "object": "chat.completion.chunk", "created": 1, "model": "rb-fixture"}
        deltas = [({"role": "assistant", "content": "Fixture turn completed."}, None), ({}, "stop")]
        chunks = [
            {**common, "choices": [{"index": 0, "delta": delta, "finish_reason": reason}]}
            for delta, reason in deltas
        ]
        response = ("".join(f"data: {json.dumps(chunk)}\n\n" for chunk in chunks) + "data: [DONE]\n\n").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(response)))
        self.end_headers()
        self.wfile.write(response)


def prepare(directory, model, profile):
    state = directory / "kimi"
    state.mkdir()
    temporary = directory / "tmp"
    temporary.mkdir()
    fixture = [sys.executable, "-B", str(Path(__file__).resolve())]
    hook = shlex.join([*fixture, "--hook", str(directory)])
    events = ("SessionStart", "TurnStarted", "Stop", "StopFailure")
    (state / "config.toml").write_text("\n".join(
        f"[[hooks]]\nevent = {json.dumps(event)}\ncommand = {json.dumps(hook)}\n" for event in events
    ))
    (state / "tui.toml").write_text('tui_mode = "regular"\ndisable_paste_burst = true\n[upgrade]\nauto_install = false\n')
    (state / "mcp.json").write_text(json.dumps({"mcpServers": {"rb-channel-fixture": {
        "command": fixture[0], "args": [*fixture[1:], "--mcp", str(directory)], "deferred": False,
    }}}))
    return {
        "PATH": os.environ["PATH"],
        "TERM": "xterm-256color",
        "TMPDIR": str(temporary),
        "KIMI_CODE_HOME": str(state),
        "KIMI_DISABLE_TELEMETRY": "1",
        "KIMI_CODE_NO_AUTO_UPDATE": "1",
        "KIMI_CODE_TUI_FULL_SCREEN": "0",
        "KIMI_CODE_TRUST_WORKSPACE": "1",
        "KIMI_MODEL_NAME": "rb-fixture",
        "KIMI_MODEL_API_KEY": "fixture-key",
        "KIMI_MODEL_PROVIDER_TYPE": "openai",
        "KIMI_MODEL_BASE_URL": f"http://127.0.0.1:{model.server_port}/v1",
        **PROFILES[profile],
    }


def capture_hook(directory):
    event = json.load(sys.stdin)
    keys = ("hook_event_name", "session_id", "turn_id", "origin_kind", "origin_name", "finish_reason")
    with (directory / "events.jsonl").open("a") as output:
        output.write(json.dumps({key: event[key] for key in keys if key in event}) + "\n")


def probe(binary, directory, profile):
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Model) as model:
        model.calls = []
        environment = prepare(directory, model, profile)
        pid, terminal = pty.fork()
        if pid == 0:
            os.chdir(directory)
            os.execve(binary, [binary], environment)
        fcntl.ioctl(terminal, termios.TIOCSWINSZ, struct.pack("HHHH", 44, 120, 0, 0))
        model_thread = threading.Thread(target=model.serve_forever, daemon=True)
        model_thread.start()
        output = bytearray()
        event_path = directory / "events.jsonl"
        reaped = False

        def events(kind):
            if not event_path.is_file():
                return []
            records = [json.loads(line) for line in event_path.read_text().splitlines()]
            return [record for record in records if record["hook_event_name"] == kind]

        def until(predicate, seconds):
            deadline = time.monotonic() + seconds
            while time.monotonic() < deadline:
                if predicate():
                    return True
                if terminal in select.select([terminal], [], [], 0.15)[0]:
                    try:
                        output.extend(os.read(terminal, 65536))
                    except OSError as error:
                        if error.errno == errno.EIO:
                            raise RuntimeError("The isolated Kimi terminal exited") from error
                        raise
            return bool(predicate())

        def begin_baseline():
            os.write(terminal, BASELINE.encode())
            time.sleep(0.25)
            os.write(terminal, b"\r")

        try:
            assert until(lambda: b"No session yet" in output, 15), "Kimi did not reach its input"
            time.sleep(0.8)
            begin_baseline()
            if not until(lambda: events("Stop"), 6) and not events("TurnStarted"):
                # The first Enter can dismiss the terminal-mode introduction.
                begin_baseline()
            assert until(lambda: len(events("Stop")) == 1, 15), "Baseline turn did not complete"
            assert until((directory / "tools-listed").is_file, 10), "MCP discovery did not complete"
            assert any(BASELINE in json.dumps(call) for call in model.calls), "Baseline did not reach the model"

            detected = []
            for marker in MARKERS:
                previous_turns = len(events("Stop"))
                previous_calls = len(model.calls)
                (directory / f"send-{marker}").touch()
                assert until((directory / f"sent-{marker}").is_file, 5), "MCP server did not emit the marker"
                woke = until(lambda: len(events("Stop")) > previous_turns, 8)
                seen = any(marker in json.dumps(call) for call in model.calls[previous_calls:])
                assert woke == seen, f"Turn and model receipts disagree for {marker}"
                if woke:
                    detected.append(marker)

            turns = events("TurnStarted")
            session = events("SessionStart")[0]["session_id"]
            assert {turn["session_id"] for turn in turns} == {session}, "Kimi changed sessions"
            assert len({turn["turn_id"] for turn in turns}) == len(turns), "Expected distinct turn IDs"
            assert len(turns) == 1 + len(detected), "Unexpected or unfinished turn"
            reaped = os.waitpid(pid, os.WNOHANG)[0] != 0
            assert not reaped, "The original Kimi terminal exited"
            print(json.dumps({
                "profile": profile,
                "advertised_channel": json.loads((directory / "client-channel").read_text()),
                "sent": len(MARKERS),
                "delivered": detected,
                "model_requests": len(model.calls),
                "turn_origins": [turn.get("origin_kind") for turn in turns],
            }), flush=True)
        except Exception:
            print(f"Probe failed for {profile} after {len(model.calls)} model requests", file=sys.stderr)
            print(event_path.read_text() if event_path.exists() else "No lifecycle hooks observed", file=sys.stderr)
            raise
        finally:
            if not reaped:
                try:
                    os.killpg(pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            os.close(terminal)
            if not reaped:
                os.waitpid(pid, 0)
            model.shutdown()
            model_thread.join()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kimi", type=Path, help="Installed Kimi Code binary. Defaults to kimi on PATH.")
    parser.add_argument("--mcp", type=Path, help=argparse.SUPPRESS)
    parser.add_argument("--hook", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.mcp:
        mcp_server(args.mcp)
    elif args.hook:
        capture_hook(args.hook)
    else:
        binary = args.kimi or shutil.which("kimi")
        if not binary:
            parser.error("Kimi Code CLI is required")
        binary = Path(binary).absolute()
        with tempfile.TemporaryDirectory(prefix="kimi-channel-", dir=ROOT / "target") as location:
            for profile in PROFILES:
                directory = Path(location) / profile
                directory.mkdir()
                probe(binary, directory, profile)


if __name__ == "__main__":
    main()
