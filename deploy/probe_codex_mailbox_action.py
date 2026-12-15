#!/usr/bin/env python3
"""Verify that a woken native Codex peer reads and acknowledges its own mail."""

import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import mkdtemp
from urllib.parse import urlsplit


TOOLS = [
    {"name": "read_inbox", "description": "Open the saved test peer's waiting ReasonBraid messages.",
     "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False},
     "annotations": {"readOnlyHint": False}},
    {"name": "acknowledge", "description": "Acknowledge one previously opened ReasonBraid message by exact ID.",
     "inputSchema": {"type": "object", "properties": {"message_id": {"type": "string"}},
                     "required": ["message_id"], "additionalProperties": False}},
]


def mailbox_action(binary, origin, role, params):
    env = {"PATH": os.defpath, "REASONBRAID_CLI_STATE": ".mailbox/cli", "NO_PROXY": "127.0.0.1"}
    name = params.get("name")
    arguments = params.get("arguments", {})
    if name == "read_inbox" and arguments == {}:
        command = ("inbox", "--as", role, "--json")
    elif (name == "acknowledge" and isinstance(arguments, dict) and set(arguments) == {"message_id"}
          and isinstance(arguments["message_id"], str) and arguments["message_id"].startswith("msg_")):
        command = ("ack", "--as", role, "--json", "--", arguments["message_id"])
    else:
        raise ValueError("Use the configured mailbox tool with its exact input fields.")
    result = subprocess.run([binary, f"--server={origin}", "mailbox", *command], env=env,
                            capture_output=True, text=True, timeout=8)
    if result.returncode:
        raise ValueError(result.stderr.strip() or "The ReasonBraid mailbox command failed.")
    response = json.loads(result.stdout)
    if name == "read_inbox":
        messages = [{"message_id": row["message_id"], "body": row["body"]} for row in response["messages"]]
        return {"messages": messages}, {"tool": name, "message_ids": [row["message_id"] for row in messages]}
    return response, {"tool": name, **response}


def serve(binary, origin, role, audit):
    endpoint = urlsplit(origin)
    if (endpoint.scheme != "http" or endpoint.hostname != "127.0.0.1" or endpoint.username is not None
            or not endpoint.port or endpoint.path or endpoint.query or endpoint.fragment):
        raise ValueError("The test mailbox adapter requires its own bare loopback origin.")
    with audit.open("a", encoding="utf-8") as log:
        for line in sys.stdin:
            request = json.loads(line)
            if "id" not in request:
                continue
            reply = {"jsonrpc": "2.0", "id": request["id"]}
            method = request.get("method")
            params = request.get("params", {})
            if method == "initialize":
                protocol = params.get("protocolVersion")
                if protocol not in ("2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"):
                    protocol = "2025-11-25"
                reply["result"] = {"protocolVersion": protocol,
                                   "capabilities": {"tools": {}},
                                   "serverInfo": {"name": "reasonbraid_mailbox_fixture", "version": "1.0"}}
            elif method == "ping":
                reply["result"] = {}
            elif method == "tools/list":
                reply["result"] = {"tools": TOOLS}
            elif method == "tools/call" and isinstance(params, dict):
                try:
                    result, evidence = mailbox_action(binary, origin, role, params)
                except (ValueError, subprocess.TimeoutExpired) as error:
                    reply["result"] = {"content": [{"type": "text", "text": str(error)}], "isError": True}
                else:
                    print(json.dumps(evidence), file=log, flush=True)
                    reply["result"] = {"content": [{"type": "text", "text": json.dumps(result)}]}
            else:
                reply["error"] = {"code": -32601, "message": "Unsupported fixture method"}
            print(json.dumps(reply), flush=True)


def mcp_config(binary, peer, audit):
    args = ["-B", str(Path(__file__).resolve()), "--stdio", str(binary), peer.origin, peer.name, str(audit)]
    return (
        "\n[mcp_servers.reasonbraid_mailbox]\n"
        f"command = {json.dumps(sys.executable)}\n"
        f"args = {json.dumps(args)}\n"
        f"cwd = {json.dumps(str(peer.workspace))}\n"
        'enabled_tools = ["read_inbox", "acknowledge"]\n'
        'default_tools_approval_mode = "approve"\n'
        'required = true\ntool_timeout_sec = 10\n'
    )


def exercise():
    from probe_multi_peer_mailbox import (
        RB, ROOT, Peer, codex_session, empty_inbox, exchange_message, local_directory,
        local_service, relay, require, send_message, wait_for,
    )

    os.umask(0o077)
    work = Path(mkdtemp(prefix="ma-", dir=local_directory(ROOT, "target")))
    print(f"Isolated Codex mailbox action trial: {work.relative_to(ROOT)}", flush=True)
    audit = work / "native-mailbox-actions.jsonl"

    def evidence():
        return [json.loads(line) for line in audit.read_text().splitlines()] if audit.is_file() else []

    with local_service(work) as service, relay(service.onboarding) as (onboarding, link):
        receiver = Peer(work, "action-codex", onboarding)
        sender = Peer(work, "action-sibling", service.onboarding)
        with codex_session(receiver, sender, live=True, mailbox_mcp=mcp_config(RB, receiver, audit)) as wake, ExitStack() as listeners:
            registrations = []
            for peer in (receiver, sender):
                listeners.callback(peer.stop)
                peer.mailbox("listener", "start", "--as", peer.name)
                registrations.append(wait_for(peer.ready, f"the {peer.name} fixture listener to become ready"))
            baseline = evidence()
            require(all(call == {"tool": "read_inbox", "message_ids": []} for call in baseline),
                    "The ordinary baseline unexpectedly opened or acknowledged mail")

            def verify(delivery, before):
                message_id, body = delivery
                wake(message_id)
                calls = evidence()[before:]
                require([call["tool"] for call in calls] == ["read_inbox", "acknowledge"],
                        "The native peer did not read and acknowledge exactly once")
                opened, acknowledged = calls
                require(opened["message_ids"] == [message_id] and acknowledged["message_id"] == message_id
                        and acknowledged["replayed"] is False, "The native tools changed the original mailbox identity")
                archived = json.loads(receiver.mailbox("read-acknowledged", message_id, "--as", receiver.name, "--json"))
                require((archived["message_id"], archived["body"], archived["acknowledged_at"])
                        == (message_id, body, acknowledged["acknowledged_at"]),
                        "The server did not retain the native acknowledgement and original body")
                empty_inbox(receiver)
                return archived

            initial = send_message(sender, receiver)
            first = verify(initial, len(baseline))
            for restart in (False, True):
                before = len(evidence())
                require(link.block_streams(), "The native receiver had no active link to interrupt")
                wait_for(lambda: receiver.reconnecting(registrations[0]), "the native receiver to report reconnecting")
                queued = send_message(sender, receiver)
                exchange_message(receiver, sender)
                require(len(evidence()) == before and sender.ready() == registrations[1],
                        "The held receiver invoked a mailbox tool or disrupted its sibling")
                if restart:
                    service.stop()
                    wait_for(lambda: sender.reconnecting(registrations[1]), "the sibling to observe the service outage")
                    service.start()
                    wait_for(lambda: sender.ready() == registrations[1], "the sibling to recover after restart")
                link.restore_streams()
                wait_for(lambda: receiver.ready() == registrations[0], "the original native receiver to reconnect")
                verify(queued, before)
            restored = json.loads(receiver.mailbox("read-acknowledged", initial[0], "--as", receiver.name, "--json"))
            require(restored == first and len(evidence()) == len(baseline) + 6,
                    "The restart changed the original native receipt")
    print("Stock GPT-6 Luna read and acknowledged three exact messages in its original thread, including after outage and restart.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stdio", nargs=4, metavar=("RB", "ORIGIN", "ROLE", "AUDIT"))
    args = parser.parse_args()
    if args.stdio:
        binary, origin, role, audit = args.stdio
        serve(binary, origin, role, Path(audit))
    else:
        exercise()


if __name__ == "__main__":
    main()
