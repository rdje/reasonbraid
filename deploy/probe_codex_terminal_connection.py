#!/usr/bin/env python3
"""Observe the stock Codex client's paired App Server connection in isolation."""

import argparse
from contextlib import contextmanager, suppress
from itertools import count
import json
from pathlib import Path
import shutil
import signal
import socket
from socketserver import BaseRequestHandler, ThreadingUnixStreamServer
from tempfile import mkdtemp
from threading import Thread

from probe_codex_mailbox_wake import ROOT, app_server, isolate_codex, local_directory, provider_fixture, require
from probe_codex_terminal_lifecycle import seed, type_line, wait_for_history
from probe_pi_listener_exit import terminal, wait_for


THREAD_METHODS = {"thread/resume", "thread/start", "thread/fork", "thread/unsubscribe"}


class Frames:
    def __init__(self):
        self.buffer = bytearray()
        self.handshake = True

    def append(self, data):
        self.buffer.extend(data)
        if self.handshake:
            boundary = self.buffer.find(b"\r\n\r\n")
            if boundary < 0:
                return
            del self.buffer[:boundary + 4]
            self.handshake = False
        while len(self.buffer) >= 2:
            first, second = self.buffer[:2]
            size = second & 127
            offset = 2
            if size >= 126:
                offset += 2 if size == 126 else 8
                if len(self.buffer) < offset:
                    return
                size = int.from_bytes(self.buffer[2:offset], "big")
            masked = second & 128
            start = offset + (4 if masked else 0)
            if len(self.buffer) < start + size:
                return
            payload = self.buffer[start:start + size]
            if masked:
                key = self.buffer[offset:start]
                payload = bytes(byte ^ key[index % 4] for index, byte in enumerate(payload))
            del self.buffer[:start + size]
            yield first & 15, payload


def observe(frames, data, records, connection, direction):
    for opcode, payload in frames.append(data):
        if opcode == 8:
            code = int.from_bytes(payload[:2], "big") if len(payload) >= 2 else None
            records.append({"connection": connection, "from": direction, "close": True, "code": code})
        elif opcode == 1:
            try:
                frame = json.loads(payload)
            except (UnicodeError, ValueError):
                continue
            if not isinstance(frame, dict):
                continue
            method = frame.get("method")
            if direction == "terminal" and isinstance(method, str) and method in THREAD_METHODS:
                params = frame.get("params") or {}
                selected = {key: params[key] for key in ("threadId", "cwd") if key in params}
                records.append({"connection": connection, "from": direction, "method": method,
                                "id": frame.get("id"), **selected})
            elif direction == "server" and "id" in frame and "method" not in frame:
                request = next((entry for entry in records if entry.get("method") in THREAD_METHODS
                                and entry["connection"] == connection and entry.get("id") == frame["id"]), None)
                result = frame.get("result") or {}
                thread = result.get("thread") if isinstance(result, dict) else None
                if request and isinstance(thread, dict):
                    records.append({"connection": connection, "from": direction, "id": frame["id"],
                                    "threadId": thread.get("id"), "cwd": thread.get("cwd")})


@contextmanager
def terminal_connection(endpoint, backend, records):
    connections = count(1)

    def forward(source, destination, connection, direction):
        frames = Frames()
        try:
            while data := source.recv(65536):
                observe(frames, data, records, connection, direction)
                destination.sendall(data)
        except (BrokenPipeError, ConnectionResetError):
            pass
        finally:
            with suppress(OSError):
                destination.shutdown(socket.SHUT_WR)
            records.append({"connection": connection, "from": direction, "eof": True})

    class Handler(BaseRequestHandler):
        def handle(self):
            connection = next(connections)
            with socket.socket(socket.AF_UNIX) as upstream:
                try:
                    upstream.connect(str(backend))
                except (ConnectionRefusedError, FileNotFoundError):
                    # A reconnect after the isolated App Server is killed has no upstream.
                    records.append({"connection": connection, "from": "server", "unavailable": True})
                    return
                sender = Thread(target=forward, args=(self.request, upstream, connection, "terminal"))
                sender.start()
                try:
                    forward(upstream, self.request, connection, "server")
                finally:
                    sender.join(timeout=5)
                    require(not sender.is_alive(), "The isolated terminal connection did not drain")

    with ThreadingUnixStreamServer(str(endpoint), Handler) as server:
        worker = Thread(target=server.serve_forever)
        worker.start()
        try:
            yield
        finally:
            server.shutdown()
            worker.join()
            endpoint.unlink()


def thread_result(records, method, workspace, *, requested=None):
    for request in records:
        if request.get("method") != method or (requested and request.get("threadId") != requested):
            continue
        for result in records:
            if (result["from"] == "server" and result["connection"] == request["connection"]
                    and result.get("id") == request["id"] and result.get("cwd") == str(workspace)
                    and (requested is None or result.get("threadId") == requested)):
                return result
    return None


def probe(codex, work, port, requests):
    workspace = work / "workspace"
    workspace.mkdir(mode=0o700)
    env = dict(isolate_codex(work, port), TERM="xterm-256color")
    state = work / "codex" / "config.toml"
    with state.open("a", encoding="utf-8") as settings:
        print(f'\n[projects.{json.dumps(str(ROOT))}]\ntrust_level = "untrusted"', file=settings)
    backend = work / "s"
    endpoint = work / "c"
    with app_server(codex, env, work, backend, "paired-server") as daemon:
        session = seed(codex, workspace, backend, env)
        baseline = len(requests)
        args = [codex, "resume", "--remote", f"unix://{endpoint}", "--no-alt-screen", session]
        for case in ("exit", "quit", "switch", "abrupt", "server-loss"):
            records = []
            transcript = work / f"{case}.tty"
            with terminal_connection(endpoint, backend, records):
                with terminal(args, env, transcript, cwd=workspace) as tui:
                    wait_for_history(tui, transcript)
                    paired = wait_for(lambda: thread_result(records, "thread/resume", workspace, requested=session),
                                      "the exact thread/resume result", tui)
                    if case == "switch":
                        type_line(tui, "/new")
                        new = wait_for(lambda: thread_result(records, "thread/start", workspace),
                                       "a different active Codex thread", tui)
                        require(new["threadId"] != session, "The active thread did not switch")
                    if case == "server-loss":
                        daemon.kill()
                        daemon.wait(timeout=5)
                        wait_for(lambda: any(event["from"] == "server" and event.get("eof") for event in records),
                                 "the App Server connection loss", tui)
                        if tui.process.poll() is None:
                            type_line(tui, "/quit")
                    elif case == "abrupt":
                        tui.kill_group()
                    else:
                        type_line(tui, f"/{case if case != 'switch' else 'quit'}")
                    wait_for(lambda: tui.process.poll() is not None, f"native {case} completion", tui)
                    if case != "server-loss":
                        require(tui.process.returncode == (-signal.SIGKILL if case == "abrupt" else 0),
                                f"Unexpected process outcome for {case}")
            if case != "server-loss":
                require(daemon.poll() is None, "The client departure stopped the persistent App Server")
            connection = [event for event in records if event["connection"] == paired["connection"]]
            departed = [event for event in connection if event.get("method") == "thread/unsubscribe"]
            closing = [event for event in connection if event["from"] == "terminal" and event.get("close")]
            if case in ("exit", "quit", "switch"):
                require(len(closing) == 1 and closing[0]["code"] in (None, 1000), "Expected a terminal close frame")
                require(any(event["threadId"] == session and connection.index(event) < connection.index(closing[0])
                            for event in departed), "Expected the original thread's unsubscribe before terminal close")
                if case == "switch":
                    require(connection.index(new) < connection.index(departed[0]),
                            "The thread switch did not precede the old thread's unsubscribe")
                else:
                    require(not any(event.get("method") in {"thread/start", "thread/fork"} for event in connection),
                            "The paired terminal changed threads before exit")
            else:
                require(not closing and not departed, f"{case} looked like a deliberate terminal exit")
        print("Codex reattached the exact saved thread and worktree without a model prompt.")
        print("Both terminal exit aliases sent an exact unsubscribe and a client close. A thread switch also unsubscribed the old thread.")
        print("Abrupt terminal loss and App Server loss produced no terminal close or unsubscribe on the paired connection.")
        require(len(requests) == baseline, "Reattaching without a prompt requested model work")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--codex", default=shutil.which("codex"))
    args = parser.parse_args()
    require(args.codex is not None, "Install Codex or pass --codex")
    work = Path(mkdtemp(prefix="cx-", dir=local_directory(ROOT, "target")))
    print(f"Isolated diagnostics: {work.relative_to(ROOT)}", flush=True)
    with provider_fixture() as (port, requests):
        probe(Path(args.codex).resolve(), work, port, requests)


if __name__ == "__main__":
    main()
