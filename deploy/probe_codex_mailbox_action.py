#!/usr/bin/env python3
"""Verify that a woken native Codex peer reads and acknowledges its own mail."""

import argparse
from contextlib import ExitStack
from datetime import datetime
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import mkdtemp
from urllib.parse import urlsplit


TOOLS = [
    {"name": "read_inbox", "description": "Open waiting messages and read their sender, kind, body and reply target.",
     "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False},
     "annotations": {"readOnlyHint": False}},
    {"name": "acknowledge", "description": "Acknowledge one previously opened ReasonBraid message by exact ID.",
     "inputSchema": {"type": "object", "properties": {"message_id": {"type": "string"}},
                     "required": ["message_id"], "additionalProperties": False}},
]
COORDINATOR_TOOLS = [
    {"name": name, "description": description,
     "inputSchema": {"type": "object", "properties": {field: {"type": "string"} for field in fields},
                     "required": fields, "additionalProperties": False}}
    for name, description, fields in (
        ("submit_host_request", "Submit one synthetic shared host request for this test peer.",
         ["trigger_message"]),
        ("query_host_request", "Ask the coordinator for this peer's exact original request status.",
         ["trigger_message", "source_message"]),
        ("withdraw_host_request", "Withdraw this peer's exact original queued request.",
         ["trigger_message", "source_message"]),
    )
]


def coordinator_action(name, arguments):
    from coordinate_host_mailbox import REQUEST_TYPE, STATUS_QUERY_TYPE, WITHDRAW_TYPE

    fields = ("trigger_message",) if name == "submit_host_request" else ("trigger_message", "source_message")
    if (not isinstance(arguments, dict) or set(arguments) != set(fields)
            or any(not isinstance(value, str) or re.fullmatch(r"msg_[0-9a-f]{32}", value) is None
                   for value in arguments.values())):
        raise ValueError("Use the exact original message IDs with the fixture coordinator tool.")
    if name == "submit_host_request":
        terms = {"type": REQUEST_TYPE, "peak_bytes": 64 * 1024**2, "duration_seconds": 600,
                 "shared": True, "pausable": True}
    else:
        terms = {"type": STATUS_QUERY_TYPE if name == "query_host_request" else WITHDRAW_TYPE,
                 "source_message": arguments["source_message"]}
    return f"native-{name}-{arguments['trigger_message']}", json.dumps(terms)


def mailbox_action(binary, origin, role, params, coordinator=None):
    env = {"PATH": os.defpath, "REASONBRAID_CLI_STATE": ".mailbox/cli", "NO_PROXY": "127.0.0.1"}
    name = params.get("name")
    arguments = params.get("arguments", {})
    body = None
    if name == "read_inbox" and arguments == {}:
        command = ("inbox", "--as", role, "--json")
    elif (name == "acknowledge" and isinstance(arguments, dict) and set(arguments) == {"message_id"}
          and isinstance(arguments["message_id"], str) and arguments["message_id"].startswith("msg_")):
        command = ("ack", "--as", role, "--json", "--", arguments["message_id"])
    elif coordinator is not None and name in {tool["name"] for tool in COORDINATOR_TOOLS}:
        key, body = coordinator_action(name, arguments)
        command = ("send", coordinator, "--as", role, "--kind", "other", "--idempotency-key", key, "--json")
    else:
        raise ValueError("Use the configured mailbox tool with its exact input fields.")
    result = subprocess.run([binary, f"--server={origin}", "mailbox", *command], env=env, input=body,
                            capture_output=True, text=True, timeout=8)
    if result.returncode:
        raise ValueError(result.stderr.strip() or "The ReasonBraid mailbox command failed.")
    response = json.loads(result.stdout)
    if name == "read_inbox":
        fields = ("message_id", "sender_id", "kind", "body", "reply_to")
        messages = [{field: row[field] for field in fields} for row in response["messages"]]
        return {"messages": messages}, {"tool": name, "message_ids": [row["message_id"] for row in messages],
                                        "messages": messages}
    if body is not None:
        return {"message_id": response["message_id"]}, {"tool": name, "body": body, **response, **arguments}
    return response, {"tool": name, **response}


def fixture_coordinator(origin, coordinator):
    endpoint = urlsplit(origin)
    if (endpoint.scheme != "http" or endpoint.hostname != "127.0.0.1" or endpoint.username is not None
            or not endpoint.port or endpoint.path or endpoint.query or endpoint.fragment):
        raise ValueError("The test mailbox adapter requires its own bare loopback origin.")
    if coordinator is None:
        return None
    from coordinate_host import enrolled_role

    return enrolled_role(coordinator)


def serve(binary, origin, role, audit, coordinator=None):
    coordinator = fixture_coordinator(origin, coordinator)
    tools = TOOLS if coordinator is None else TOOLS + COORDINATOR_TOOLS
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
                reply["result"] = {"tools": tools}
            elif method == "tools/call" and isinstance(params, dict):
                try:
                    result, evidence = mailbox_action(binary, origin, role, params, coordinator)
                except (ValueError, subprocess.TimeoutExpired) as error:
                    reply["result"] = {"content": [{"type": "text", "text": str(error)}], "isError": True}
                else:
                    print(json.dumps(evidence), file=log, flush=True)
                    reply["result"] = {"content": [{"type": "text", "text": json.dumps(result)}]}
            else:
                reply["error"] = {"code": -32601, "message": "Unsupported fixture method"}
            print(json.dumps(reply), flush=True)


def mcp_config(binary, peer, audit, *, coordinator=None):
    args = ["-B", str(Path(__file__).resolve()), "--stdio", str(binary), peer.origin, peer.name, str(audit)]
    tools = TOOLS
    if coordinator is not None:
        args.extend(("--coordinator", coordinator))
        tools = TOOLS + COORDINATOR_TOOLS
    return (
        "\n[mcp_servers.reasonbraid_mailbox]\n"
        f"command = {json.dumps(sys.executable)}\n"
        f"args = {json.dumps(args)}\n"
        f"cwd = {json.dumps(str(peer.workspace))}\n"
        f'enabled_tools = {json.dumps([tool["name"] for tool in tools])}\n'
        'default_tools_approval_mode = "approve"\n'
        'required = true\ntool_timeout_sec = 10\n'
    )


def exercise():
    from probe_multi_peer_mailbox import (
        RB, ROOT, Peer, codex_session, empty_inbox, exchange_message, local_directory,
        local_service, relay, require, send_message, settle_message, wait_for,
    )

    os.umask(0o077)
    work = Path(mkdtemp(prefix="ma-", dir=local_directory(ROOT, "target")))
    print(f"Isolated Codex mailbox action trial: {work.relative_to(ROOT)}", flush=True)
    audit = work / "native-mailbox-actions.jsonl"

    def evidence():
        return [json.loads(line) for line in audit.read_text().splitlines()] if audit.is_file() else []

    with local_service(work) as service, relay(service.onboarding) as (onboarding, link):
        receiver = Peer(work, "action-codex", onboarding)
        sender = Peer(work, "handoff-maintainer", service.onboarding)
        reviewer = Peer(work, "handoff-reviewer", service.onboarding)
        kinds = ("question", "bug_report", "feature_request", "other", "reply")
        with (codex_session(receiver, sender, live=True, mailbox_mcp=mcp_config(RB, receiver, audit),
                            wake_senders=(reviewer.role_id,), wake_kinds=kinds) as wake,
              ExitStack() as listeners):
            registrations = []
            for peer in (receiver, sender, reviewer):
                listeners.callback(peer.stop)
                peer.mailbox("listener", "start", "--as", peer.name)
                registrations.append(wait_for(peer.ready, f"the {peer.name} fixture listener to become ready"))
            baseline = evidence()
            native_turns = set()
            require(all(call == {"tool": "read_inbox", "message_ids": [], "messages": []} for call in baseline),
                    "The ordinary baseline unexpectedly opened or acknowledged mail")

            def verify(delivery, before, expected_sender, kind, reply_to=None):
                message_id, body = delivery
                wake(message_id)
                calls = evidence()[before:]
                require([call["tool"] for call in calls] == ["read_inbox", "acknowledge"],
                        "The native peer did not read and acknowledge exactly once")
                opened, acknowledged = calls
                original = {"message_id": message_id, "sender_id": expected_sender.role_id, "kind": kind,
                            "body": body, "reply_to": reply_to}
                require(opened["messages"] == [original] and opened["message_ids"] == [message_id],
                        "The native peer did not read the exact notification content and reason")
                require(acknowledged["message_id"] == message_id and not acknowledged["replayed"],
                        "The native peer did not first acknowledge the exact notification")
                last_wake = receiver.status()["codex_wake"]["last_wake"]
                turn = last_wake["turn"]
                status = last_wake["read_status"]
                require(last_wake["message_id"] == message_id and turn["status"] == "completed"
                        and turn["id"] and turn["id"] not in native_turns,
                        "The listener did not retain the exact distinct terminal wake")
                require(status and status["opened_at"] and status["acknowledged_at"] and status["expired"] is False
                        and datetime.fromisoformat(status["acknowledged_at"])
                        == datetime.fromisoformat(acknowledged["acknowledged_at"]),
                        "The listener did not retain the recipient's read and original acknowledgement evidence")
                native_turns.add(turn["id"])
                archived = json.loads(receiver.mailbox("read-acknowledged", message_id, "--as", receiver.name, "--json"))
                require(all(archived[field] == value for field, value in original.items())
                        and archived["acknowledged_at"] == acknowledged["acknowledged_at"],
                        "The server did not retain the native acknowledgement and original notification")
                empty_inbox(receiver)
                return archived

            initial = send_message(sender, receiver, body="The parser build is ready. Could you verify signed integer literals?")
            first = verify(initial, len(baseline), sender, "question")
            for restart, origin, kind, body in (
                (False, reviewer, "bug_report", "The build accepts a trailing sign without digits. Please check the lexer."),
                (True, sender, "feature_request", "Please add a signed hexadecimal case to the parser handoff."),
            ):
                before = len(evidence())
                require(link.block_streams(), "The native receiver had no active link to interrupt")
                wait_for(lambda: receiver.reconnecting(registrations[0]), "the native receiver to report reconnecting")
                queued = send_message(origin, receiver, body=body, kind=kind)
                exchange_message(receiver, sender)
                require(len(evidence()) == before and sender.ready() == registrations[1]
                        and reviewer.ready() == registrations[2],
                        "The held receiver invoked a mailbox tool or disrupted its sibling")
                if restart:
                    service.stop()
                    wait_for(lambda: sender.reconnecting(registrations[1]), "the sibling to observe the service outage")
                    service.start()
                    wait_for(lambda: sender.ready() == registrations[1], "the sibling to recover after restart")
                link.restore_streams()
                wait_for(lambda: receiver.ready() == registrations[0], "the original native receiver to reconnect")
                verify(queued, before, origin, kind)

            before = len(evidence())
            update = send_message(reviewer, receiver, kind="other",
                                  body="The lexer fix is committed. The checksum in the handoff is current.")
            verify(update, before, reviewer, "other")

            question = send_message(receiver, sender, body="Which test should I run against the lexer fix?")
            settle_message(sender, question, None)
            before = len(evidence())
            body = "Run the signed-literal regression and report the first failing input if any."
            reply = json.loads(sender.mailbox("reply", question[0], body, "--as", sender.name, "--json"))
            verify((reply["message_id"], body), before, sender, "reply", question[0])
            restored = json.loads(receiver.mailbox("read-acknowledged", initial[0], "--as", receiver.name, "--json"))
            require(restored == first and len(evidence()) == len(baseline) + 2 * len(kinds),
                    "The restart changed the original native receipt")
    print("Stock GPT-6 Luna read the exact reasons and bodies for five notifications from two peers in its original thread.")
    print("The listener reported five distinct completed native turns and the matching read and acknowledgement evidence.")
    print("The compiler handoff kept its first acknowledgement across stream recovery and retained PostgreSQL restart.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--stdio", nargs=4, metavar=("RB", "ORIGIN", "ROLE", "AUDIT"))
    modes.add_argument("--call", nargs=4, metavar=("RB", "ORIGIN", "ROLE", "AUDIT"))
    parser.add_argument("--coordinator")
    args = parser.parse_args()
    if args.stdio:
        binary, origin, role, audit = args.stdio
        serve(binary, origin, role, Path(audit), args.coordinator)
    elif args.call:
        binary, origin, role, audit = args.call
        coordinator = fixture_coordinator(origin, args.coordinator)
        result, evidence = mailbox_action(binary, origin, role, json.load(sys.stdin), coordinator)
        with Path(audit).open("a", encoding="utf-8") as log:
            print(json.dumps(evidence), file=log)
        print(json.dumps(result))
    else:
        exercise()


if __name__ == "__main__":
    main()
