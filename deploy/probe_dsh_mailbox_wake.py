#!/usr/bin/env python3
"""Exercise the stock DSH ACP session contract needed by mailbox wake."""

from contextlib import contextmanager
import json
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


APPROVAL_CALL = ("bash", {
    "description": "Write a private fixture marker",
    "command": "printf fixture > permission-canary",
})


class AcpControl:
    def __init__(self, child):
        self.child = child
        self.sequence = 0
        self.session = None
        self.assistant_updates = 0
        self.replies = {}

    def send(self, method, params):
        self.sequence += 1
        send(self.child, {"jsonrpc": "2.0", "id": self.sequence, "method": method, "params": params})
        return self.sequence

    def wait(self, matches, description):
        def observe(frame):
            if frame.get("method") == "session/update":
                params = frame["params"]
                require(params["sessionId"] == self.session, "ACP published an update for a different session")
                if params["update"].get("sessionUpdate") == "agent_message_chunk":
                    self.assistant_updates += 1
            if matches(frame):
                return True
            if "id" in frame and "method" not in frame:
                self.replies[frame["id"]] = frame
            return False

        return read_until(self.child, observe, description)

    def response(self, request):
        if request in self.replies:
            return self.replies.pop(request)
        return self.wait(lambda frame: frame.get("id") == request and "method" not in frame,
                         f"ACP response {request}")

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


def approval_policy(work):
    module = work / "approval-policy.mjs"
    module.write_text('''export const inject = ["tools"];
export function apply(ctx) {
    ctx.on("tools/pre-execute", async (call, next) => {
        if (call.name === "bash") return { kind: "ask", reason: "Fixture operator must decide." };
        return next();
    });
}
''')
    patch = work / "approval.patch.yml"
    patch.write_text(f"- insert:\n    - id: rb-fixture-approval\n      name: {json.dumps(module.as_uri())}\n")
    return patch


@contextmanager
def acp(binary, work, env, patch, label, *, exit_status=0):
    with process([binary, "--profile", "acp", "--patch", str(patch)], env, work / f"{label}.log",
                 cwd=work / "workspace", interactive=True) as child:
        client = AcpControl(child)
        result = client.call("initialize", {"protocolVersion": 1, "clientCapabilities": {}})
        require(result["protocolVersion"] == 1, "Expected the published ACP v1 runtime")
        yield client
        child.stdin.close()
        require(child.wait(timeout=8) == exit_status, "Unexpected exit of the owned DSH ACP runtime")


def request_approval(client, requests):
    pending = client.prompt("Request approval")
    provider_request(requests, "approval")
    frame = client.wait(lambda item: item.get("method") == "session/request_permission",
                        "the stock ACP permission request")
    require(frame["params"]["sessionId"] == client.session, "Permission arrived for a different session")
    return pending, frame


def approval_hold(client, work, requests, observe=None):
    pending, frame = request_approval(client, requests)
    options = frame["params"]["options"]
    reject = next((option["optionId"] for option in options if option["kind"] == "reject_once"), None)
    require(reject, "The native permission request offered no one-time denial")
    if observe is not None:
        observe()
    overlap = client.response(client.prompt(WAKE))
    require("error" in overlap and pending not in client.replies,
            "The native approval hold settled or admitted a second turn")
    no_provider_request(requests)
    canary = work / "workspace" / "permission-canary"
    require(not canary.exists(), "The tool executed before the permission decision")
    send(client.child, {"jsonrpc": "2.0", "id": frame["id"],
                        "result": {"outcome": {"outcome": "selected", "optionId": reject}}})
    provider_request(requests, "approval-result")
    client.completed(pending)
    require(not canary.exists(), "The denied tool executed")


def probe(binary, work, env, requests, release_busy, history):
    scope = {"cwd": str(work / "workspace"), "mcpServers": []}
    patch = approval_policy(work)
    with acp(binary, work, env, patch, "original") as client:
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
        approval_hold(client, work, requests)

        eligible = client.prompt(WAKE)
        provider_request(requests, "wake")
        client.completed(eligible)
        no_provider_request(requests)
        client.call("session/close", {"sessionId": identity})

    history.clear()
    with acp(binary, work, env, patch, "resumed") as client:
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
          provider_fixture(resumed_history=history, approval_call=APPROVAL_CALL) as (port, requests, release_busy, _)):
        work = Path(scratch)
        env = dsh_environment(work, port)
        version = subprocess.run([binary, "--version"], cwd=work, env=env, text=True, capture_output=True,
                                 timeout=10, check=True).stdout.strip()
        probe(binary, work, env, requests, release_busy, history)
    print(f"DSH ACP {version}: preserved busy and approval holds, then settled wake in the exact session")


if __name__ == "__main__":
    main()
