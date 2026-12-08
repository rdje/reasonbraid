#!/usr/bin/env python3
"""Exercise the mounted ReasonBraid pairing in an owned stock DSH profile."""

import json
from pathlib import Path
import shutil
import signal
from tempfile import TemporaryDirectory
from threading import Event
from time import monotonic, sleep
from uuid import uuid4

from probe_claude_mailbox_wake import (
    ROOT, local_directory, no_provider_request, provider_fixture, provider_request, require,
)
from probe_dsh_mailbox_wake import (
    APPROVAL_CALL, acp, approval_hold, approval_policy, dsh_environment, request_approval,
)


PAIRING = ROOT / "crates/reasonbraid-cli/integrations/dsh-mailbox/index.mjs"
ROLE = "fixture-dsh"


def pairing_patch(work, identity):
    patch = approval_policy(work)
    client = work / "pairing-client.mjs"
    client.write_text('''import { existsSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
export const inject = ["reasonbraidMailboxPairing", "agents", "sessions"];
export function apply(ctx, { directory }) {
    const request = join(directory, "request.json");
    const result = join(directory, "result.json");
    let seen = existsSync(request) ? JSON.parse(readFileSync(request)).serial : undefined;
    ctx.on("session/event", (session, event) => {
        if (event.type === "user/message" && event.data.source?.kind === "reasonbraid-mailbox") {
            writeFileSync(join(directory, "native-wake.json"), JSON.stringify({
                session: session.id, receipt: event.data.id,
            }));
        }
    });
    const timer = setInterval(async () => {
        if (!existsSync(request)) return;
        const { serial, operation, role, session, receipt } = JSON.parse(readFileSync(request));
        if (serial === seen) return;
        seen = serial;
        const service = ctx.reasonbraidMailboxPairing;
        let status;
        switch (operation) {
        case "reopen": status = await service.reopen(role, session); break;
        case "release": status = await service.release(role, session); break;
        case "queue-native": {
            const agent = ctx.agents.get(session);
            agent.inbox.append("next-turn", {
                id: receipt, role: "user", source: { kind: "reasonbraid-fixture" },
                content: [{ type: "text", text: "Queued native fixture" }],
            });
            await ctx.sessions.flush(agent.session);
            status = "queued";
            break;
        }
        case "submit": status = service.submit(role, session, receipt); break;
        case "outcome": status = await service.outcome(role, session, receipt); break;
        case "confirm": status = service.confirmSettlement(role, session, receipt); break;
        default: status = service.state(role, session);
        }
        writeFileSync(`${result}.next`, JSON.stringify({ serial, status }));
        renameSync(`${result}.next`, result);
    }, 25);
    ctx.effect(() => () => clearInterval(timer));
}
''')
    paired = {"role": ROLE, "session": identity, "managedRecovery": True,
              "workspace": str((work / "workspace").relative_to(ROOT))}
    with patch.open("a") as output:
        output.write(f"    - id: rb-dsh-pairing\n      name: {json.dumps(PAIRING.as_uri())}\n"
                     f"      config: {json.dumps(paired)}\n"
                     f"    - id: rb-dsh-pairing-client\n      name: {json.dumps(client.as_uri())}\n"
                     f"      config: {json.dumps({'directory': str(work)})}\n")
    return patch


def command(work, operation, role, session, receipt=None):
    serial = str(uuid4())
    next_request = work / "request.next"
    next_request.write_text(json.dumps({"serial": serial, "operation": operation,
                                        "role": role, "session": session, "receipt": receipt or str(uuid4())}))
    next_request.replace(work / "request.json")
    deadline = monotonic() + 8
    result = work / "result.json"
    while monotonic() < deadline:
        if result.exists():
            observed = json.loads(result.read_text())
            if observed["serial"] == serial:
                return observed["status"]
        sleep(0.05)
    raise RuntimeError("The mounted DSH pairing did not report its state")


def probe(binary, work, env, requests, release_busy):
    scope = {"cwd": str(work / "workspace"), "mcpServers": []}
    with acp(binary, work, env, approval_policy(work), "baseline") as client:
        identity = client.call("session/new", scope)["sessionId"]
        client.session = identity
        initial = client.prompt("Initial ordinary prompt")
        provider_request(requests, "ordinary")
        client.completed(initial)
        client.call("session/close", {"sessionId": identity})

    def expect(phase, operation="state", role=ROLE, session=identity, receipt=None):
        actual = command(work, operation, role, session, receipt)
        require(actual == phase, f"Expected DSH pairing to report {phase}, got {actual}")

    patch = pairing_patch(work, identity)

    def wait_idle():
        deadline = monotonic() + 8
        while command(work, "state", ROLE, identity) == "held" and monotonic() < deadline:
            sleep(0.05)
        expect("idle")

    with acp(binary, work, env, patch, "paired") as client:
        client.session = identity
        expect("unpaired")
        expect("unpaired", "reopen", role="other-role")
        expect("opened", "reopen")
        wait_idle()
        expect("owned", "reopen")
        no_provider_request(requests)
        expect("released", "release")
        expect("unpaired")

        client.call("session/resume", {**scope, "sessionId": identity})
        wait_idle()
        expect("unpaired", "release")
        expect("unconfirmed", "outcome", receipt=str(uuid4()))
        no_provider_request(requests)

        busy = client.prompt("Hold for message")
        provider_request(requests, "busy")
        try:
            expect("busy", "submit")
            no_provider_request(requests)
        finally:
            release_busy.set()
        client.completed(busy)
        approval_hold(client, work, requests, lambda: expect("approval", "submit"))

        other = client.call("session/new", scope)["sessionId"]
        expect("unpaired", "submit", session=other)
        expect("unpaired", "submit", role="other-role")
        no_provider_request(requests)
        receipt = str(uuid4())
        expect("submitted", "submit", receipt=receipt)
        provider_request(requests, "wake")
        deadline = monotonic() + 12
        while command(work, "state", ROLE, identity) == "busy" and monotonic() < deadline:
            sleep(0.05)
        expect("idle")
        witness = json.loads((work / "native-wake.json").read_text())
        require(witness == {"session": identity, "receipt": receipt}, "DSH lost the exact wake receipt identity")
        expect("unconfirmed", "confirm", receipt=receipt)
        expect("unconfirmed", "outcome", receipt=str(uuid4()))
        expect("completed", "outcome", receipt=receipt)
        expect("receipt_pending", "submit")
        expect("settled", "confirm", receipt=receipt)
        no_provider_request(requests)
        client.call("session/close", {"sessionId": identity})
        expect("unpaired", "submit")
        client.call("session/close", {"sessionId": other})

    with acp(binary, work, env, approval_policy(work), "native-approval", exit_status=-signal.SIGKILL) as native:
        native.session = identity
        native.call("session/resume", {**scope, "sessionId": identity})
        with acp(binary, work, env, pairing_patch(work, identity), "competing-recovery"):
            expect("unavailable", "reopen")
            expect("unpaired")
            no_provider_request(requests)
        request_approval(native, requests)
        native.child.kill()

    with acp(binary, work, env, patch, "native-queue", exit_status=-signal.SIGKILL) as native:
        expect("held", "reopen")
        expect("unpaired")
        no_provider_request(requests)
        native.session = identity
        native.call("session/resume", {**scope, "sessionId": identity})
        ordinary = native.prompt("Ordinary recovery")
        provider_request(requests, "ordinary")
        native.completed(ordinary)
        expect("queued", "queue-native")
        no_provider_request(requests)
        native.child.kill()

    with acp(binary, work, env, patch, "retained-queue"):
        expect("held", "reopen")
        expect("unpaired")
        no_provider_request(requests)


def main():
    binary = shutil.which("dsh")
    require(binary, "Install DeepSeek Harness before running the native control")
    parent = local_directory(ROOT, "target/dsh-mailbox-pairing-probe")
    history = Event()
    with (TemporaryDirectory(prefix="run-", dir=parent) as scratch,
          provider_fixture(resumed_history=history, approval_call=APPROVAL_CALL) as (port, requests, release_busy, _)):
        work = Path(scratch)
        probe(binary, work, dsh_environment(work, port), requests, release_busy)
        require(history.is_set(), "The fixed inbox check lost the paired DSH conversation")
    print("DSH MAILBOX PAIRING: exact wake and promptless reopen passed; native lease, approval and queue were preserved")


if __name__ == "__main__":
    main()
