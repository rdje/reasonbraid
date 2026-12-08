#!/usr/bin/env python3
"""Exercise the stock DSH ACP session contract needed by mailbox wake."""

from contextlib import contextmanager
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
from threading import Event

from probe_claude_mailbox_wake import (
    ROOT, WAKE, local_directory, no_provider_request, provider_fixture, provider_request, require,
)
from probe_codex_mailbox_wake import process, read_until, send


class AcpControl:
    def __init__(self, child):
        self.child = child
        self.sequence = 0
        self.session = None
        self.assistant_updates = 0

    def send(self, method, params):
        self.sequence += 1
        send(self.child, {"jsonrpc": "2.0", "id": self.sequence, "method": method, "params": params})
        return self.sequence

    def response(self, request):
        def exact(frame):
            if frame.get("method") == "session/update":
                params = frame["params"]
                require(params["sessionId"] == self.session, "ACP published an update for a different session")
                if params["update"].get("sessionUpdate") == "agent_message_chunk":
                    self.assistant_updates += 1
            return frame.get("id") == request and frame.get("method") is None

        return read_until(self.child, exact, f"ACP response {request}")

    def call(self, method, params):
        response = self.response(self.send(method, params))
        require("result" in response, f"ACP {method} failed: {response.get('error', {}).get('message')}")
        return response["result"]

    def prompt(self, text):
        return self.send("session/prompt", {"sessionId": self.session, "prompt": [{"type": "text", "text": text}]})

    def completed(self, request):
        result = self.response(request)
        require(result.get("result", {}).get("stopReason") == "end_turn",
                f"The exact ACP prompt did not end normally: {result.get('error', {}).get('message')}")


def dsh_environment(work, port):
    for path in ("workspace", "profile", "tmp", "cache", "config", "state", "data"):
        (work / path).mkdir(mode=0o700)
    return {
        "PATH": os.environ["PATH"], "DSH_HOME": str(work / "profile"), "TMPDIR": str(work / "tmp"),
        "XDG_CACHE_HOME": str(work / "cache"), "XDG_CONFIG_HOME": str(work / "config"),
        "XDG_STATE_HOME": str(work / "state"), "XDG_DATA_HOME": str(work / "data"),
        "DEEPSEEK_API_KEY": "reasonbraid-synthetic-fixture",
        "DEEPSEEK_BASE_URL": f"http://127.0.0.1:{port}",
        "NO_PROXY": "127.0.0.1,localhost",
    }


@contextmanager
def acp(binary, work, env, label):
    with process([binary, "--profile", "acp"], env, work / f"{label}.log",
                 cwd=work / "workspace", interactive=True) as child:
        client = AcpControl(child)
        result = client.call("initialize", {"protocolVersion": 1, "clientCapabilities": {}})
        require(result["protocolVersion"] == 1, "Expected the published ACP v1 runtime")
        yield client
        child.stdin.close()
        require(child.wait(timeout=8) == 0, "DSH did not shut down the owned ACP runtime")


def probe(binary, work, env, requests, release_busy, history):
    scope = {"cwd": str(work / "workspace"), "mcpServers": []}
    with acp(binary, work, env, "original") as client:
        identity = client.call("session/new", scope)["sessionId"]
        require(isinstance(identity, str) and identity, "DSH did not return an exact session ID")
        client.session = identity
        ordinary = client.prompt("Initial ordinary prompt")
        provider_request(requests, "ordinary")
        client.completed(ordinary)
        require(client.assistant_updates > 0, "The ordinary response settled without its ACP update")

        busy = client.prompt("Hold for message")
        provider_request(requests, "busy")
        try:
            overlap = client.response(client.prompt(WAKE))
            require("error" in overlap, "DSH accepted an overlapping mailbox prompt")
            no_provider_request(requests)
        finally:
            release_busy.set()
        client.completed(busy)

        eligible = client.prompt(WAKE)
        provider_request(requests, "wake")
        client.completed(eligible)
        no_provider_request(requests)
        client.call("session/close", {"sessionId": identity})

    history.clear()
    with acp(binary, work, env, "resumed") as client:
        client.session = identity
        client.call("session/resume", {**scope, "sessionId": identity})
        no_provider_request(requests)
        eligible = client.prompt(WAKE)
        provider_request(requests, "wake")
        client.completed(eligible)
        require(history.is_set() and client.assistant_updates > 0, "Resumed DSH lost its exact conversation")
        no_provider_request(requests)
        client.call("session/close", {"sessionId": identity})


def main():
    binary = shutil.which("dsh")
    require(binary, "Install DeepSeek Harness before running the native control")
    parent = local_directory(ROOT, "target/dsh-mailbox-wake-probe")
    history = Event()
    with (TemporaryDirectory(prefix="run-", dir=parent) as scratch,
          provider_fixture(resumed_history=history) as (port, requests, release_busy, _)):
        work = Path(scratch)
        env = dsh_environment(work, port)
        version = subprocess.run([binary, "--version"], cwd=work, env=env, text=True, capture_output=True,
                                 timeout=10, check=True).stdout.strip()
        probe(binary, work, env, requests, release_busy, history)
    print(f"DSH ACP {version}: refused overlapping work and resumed a settled wake in the exact session")


if __name__ == "__main__":
    main()
