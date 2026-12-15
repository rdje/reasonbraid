#!/usr/bin/env python3
"""Verify authenticated stock peers use the shared host coordinator mailbox."""

import argparse
from contextlib import ExitStack, contextmanager
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import mkdtemp
import time
from uuid import uuid4

from probe_codex_mailbox_action import COORDINATOR_TOOLS, TOOLS, mcp_config
from probe_coordinator_multi_peer import Request, Trial, dispatcher
from probe_multi_peer_mailbox import (
    RB, ROOT, Peer, codex_session, configure_live_pi, empty_inbox, exchange_message, local_directory,
    local_service, require, wait_for, watch_worktree,
)


INSTRUCTIONS = (
    "This is a synthetic ReasonBraid fixture. On the baseline reply MAILBOX_FIXTURE_READY. "
    "When ReasonBraid wakes you, call read_inbox exactly once. There is one message. "
    "Acknowledge its exact message_id exactly once, then inspect its JSON body. "
    "For fixture_action submit, call submit_host_request once with the inbox message ID as trigger_message. "
    "For fixture_action query, call query_host_request once with the inbox message ID as trigger_message "
    "and the given source_message. "
    "For reasonbraid.host.request.status-result.v1 with state ready, call withdraw_host_request once "
    "with the inbox message ID as trigger_message and the status result's source_message. "
    "For a grant notice, the acknowledgement is the final action. "
    "Then reply MAILBOX_FIXTURE_DONE. Use only these fixture mailbox tools."
)


def send_trigger(sender, peer, action, *, source=None):
    body = {"fixture_action": action}
    if source is not None:
        body["source_message"] = source
    result = json.loads(sender.mailbox("send", peer.role_id, json.dumps(body), "--as", sender.name,
                                       "--kind", "question", "--idempotency-key", f"native-host-trigger-{uuid4().hex}",
                                       "--json"))
    return result["message_id"]


def status_delivery(trial, query):
    for frame in trial.frames():
        for row in frame["intake"].get("accepted", ()):
            if row["message_id"] == query.message_id and row["acknowledged"]:
                return row.get("status_message")
    return None


@contextmanager
def native_session(harness, peer, sibling, coordinator, audit, *, ordinary_wake):
    wake_policy = {"wake_senders": (coordinator,), "wake_kinds": ("question", "other")}
    if harness == "codex":
        config = mcp_config(RB, peer, audit, coordinator=coordinator)
        with codex_session(peer, sibling, live=True, mailbox_mcp=config, developer_instructions=INSTRUCTIONS,
                           **wake_policy) as wake:
            yield wake
        return

    tools = TOOLS + COORDINATOR_TOOLS
    active_audit = audit.with_name("pi-active-tools.jsonl")
    provider_audit = audit.with_name("pi-provider-wakes.jsonl")

    def install(extensions):
        helper = ROOT / "deploy/probe_codex_mailbox_action.py"
        shutil.copyfile(ROOT / "deploy/probe_pi_coordinator_tools.ts", extensions / "fixture-coordinator-tools.ts")
        (extensions / "fixture-coordinator-tools.json").write_text(
            json.dumps({"tools": tools, "python": sys.executable, "instructions": INSTRUCTIONS,
                        "activeAudit": str(active_audit), "providerAudit": str(provider_audit),
                        "ordinaryWake": ordinary_wake,
                        "args": ["-B", str(helper), "--call", str(RB), peer.origin, peer.name, str(audit),
                                 "--coordinator", coordinator]}), encoding="utf-8",
        )

    wake = configure_live_pi(peer, sibling, prepare_extensions=install, **wake_policy)
    with watch_worktree(peer, peer.env):
        wait_for(lambda: peer.status().get("pi_wake", {}).get("retained_phase") == "closed_idle",
                 "the host to recover the original Pi session")
        yield wake
    active = [json.loads(line) for line in active_audit.read_text().splitlines()]
    names = sorted(tool["name"] for tool in tools)
    receipts = {turn["receipt"] for turn in active}
    require(len(receipts) == 5 and all(turn["tools"] == names for turn in active),
            "Pi did not use the exact five wake receipts and fixture tool selection")
    requests = [json.loads(line) for line in provider_audit.read_text().splitlines()]
    if ordinary_wake:
        require({row["receipt"] for row in requests if row["visibleWake"] and not row["requireRead"]} == receipts,
                "The provider did not receive five ordinary wake prompts with their current receipts")
    else:
        require({row["receipt"] for row in requests if row["requireRead"] and row["freshPrompt"]} == receipts,
                "The provider did not receive the current wake marker and required inbox read for every receipt")


def exercise(harness, *, ordinary_wake):
    os.umask(0o077)
    work = Path(mkdtemp(prefix="ca-", dir=local_directory(ROOT, "target")))
    print(f"Isolated native coordinator trial: {work.relative_to(ROOT)}", flush=True)
    audit = work / "native-coordinator-actions.jsonl"

    def evidence():
        return [json.loads(line) for line in audit.read_text().splitlines()] if audit.is_file() else []

    with local_service(work) as service:
        peer, sibling, witness = (Peer(work, name, service.onboarding)
                                  for name in (f"coordinator-{harness}", "coordinator-sibling", "coordinator-witness"))
        trial = Trial(work, service.onboarding, (peer, sibling, witness))
        trial.pressure()
        with (native_session(harness, peer, sibling, trial.role_id, audit, ordinary_wake=ordinary_wake) as wake,
              ExitStack() as listeners):
            registrations = []
            for role in (peer, sibling, witness):
                listeners.callback(role.stop)
                if role is not peer or harness != "pi":
                    role.mailbox("listener", "start", "--as", role.name)
                registrations.append(wait_for(role.ready, f"the {role.name} fixture listener to become ready"))
            baseline = evidence()
            require(all(call == {"tool": "read_inbox", "message_ids": [], "messages": []} for call in baseline),
                    "The baseline unexpectedly used coordinator mail")
            observed = len(baseline)

            def settle(message, action=None):
                nonlocal observed
                wake(message)
                calls = evidence()[observed:]
                observed += len(calls)
                expected = ["read_inbox", "acknowledge"] + ([action] if action else [])
                require([call["tool"] for call in calls] == expected, "The native turn used a different tool sequence")
                opened, ack = calls[:2]
                require(opened["message_ids"] == [message] and ack["message_id"] == message and not ack["replayed"],
                        "The native turn changed the original mailbox identity")
                archived = json.loads(peer.mailbox("read-acknowledged", message, "--as", peer.name, "--json"))
                require(archived["acknowledged_at"] == ack["acknowledged_at"],
                        "The native acknowledgement was absent from the archive")
                empty_inbox(peer)
                operation = None
                if action:
                    call = calls[2]
                    require(call["trigger_message"] == message and call["sender_id"] == peer.role_id
                            and call["recipient_role"] == trial.role_id and not call.get("replayed", False),
                            "The native turn sent a request outside its exact coordinator route")
                    operation = Request(peer, call["message_id"], call["body"])
                return json.loads(archived["body"]), operation

            with trial.watch("dispatcher-before-restart") as worker:
                first = send_trigger(sibling, peer, "submit")
                _, original = settle(first, "submit_host_request")
                trial.intake(original)
                trial.hold(worker, "monitor_unsafe", state="native_pressure")

            trigger = send_trigger(sibling, peer, "query", source=original.message_id)
            _, query = settle(trigger, "query_host_request")
            require(trial.sent_receipt(query).get("acknowledged_at") is None,
                    "The native query did not wait for the coordinator to return")
            exchange_message(sibling, witness)

            with trial.watch("dispatcher-after-restart") as worker:
                status = wait_for(lambda: status_delivery(trial, query), "the coordinator to answer the native query")
                body, withdrawal = settle(status, "withdraw_host_request")
                require(body["type"] == dispatcher.STATUS_RESULT_TYPE and body["query_message"] == query.message_id
                        and body["source_message"] == original.message_id and body["state"] == "ready"
                        and json.loads(withdrawal.body)["source_message"] == original.message_id,
                        "The native peer used a different request status or withdrawal")
                trial.acknowledged(query)
                trial.acknowledged(withdrawal)
                state = json.loads(trial.command(trial.fixture_command("host", "status", "--request", original.id)))
                require(state["request"]["state"] == "cancelled" and state["request"]["grant_id"] is None,
                        "The native withdrawal did not cancel its original ungranted request")

                again = send_trigger(sibling, peer, "submit")
                _, requested = settle(again, "submit_host_request")
                require(requested.message_id != original.message_id, "The replacement used the withdrawn request ID")
                trial.intake(requested)
                trial.clock.set(int(time.time()))
                trial.pressure()
                grant = trial.observe_grant(worker, requested)
                notice, _ = settle(grant["notice_message"])
                require(notice["type"] == dispatcher.GRANT_TYPE and notice["source_message"] == requested.message_id
                        and notice["grant_id"] == grant["grant_id"], "The native peer acknowledged a different grant")
                trial.release(worker, grant)
                trial.verify_requests((requested,), (grant,))
            trial.archive(original)
            require(len(evidence()) == observed and [role.ready() for role in (peer, sibling, witness)] == registrations,
                    "The native trial replaced a listener or performed an extra mailbox action")
    print(f"Authenticated stock {harness} submitted, queried and withdrew its own request and acknowledged its next exact grant.")
    print("Five native wakes, one dispatcher restart and an independent sibling exchange settled.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--harness", choices=("codex", "pi"), required=True)
    parser.add_argument("--ordinary-wake", action="store_true", help="use Pi's ordinary wake prompt and tool choice")
    args = parser.parse_args()
    if args.ordinary_wake and args.harness != "pi":
        parser.error("--ordinary-wake requires --harness pi")
    exercise(args.harness, ordinary_wake=args.ordinary_wake)
