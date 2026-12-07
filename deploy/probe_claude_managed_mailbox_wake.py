#!/usr/bin/env python3
"""Exercise the checkout Claude Code mod with a managed feed fixture."""

from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import shlex
import shutil
import sys
from tempfile import TemporaryDirectory
from time import sleep

from probe_claude_mailbox_wake import (
    ROOT, claude_fixture, local_directory, no_provider_request, provider_fixture,
    provider_request, require,
)


MOD = ROOT / "crates/reasonbraid-cli/integrations/claude-mailbox"
ROLE = "fixture-claude"
SUBMIT = "submit: (prompt) => $.prompt.submit(prompt),"
PAUSE_BEFORE_SUBMIT = '''submit: async (prompt) => {
                    if (await $.fs.exists("probe-revoke.json")) {
                        const grant = JSON.parse(await $.fs.read("wake.json"));
                        grant.paused = true;
                        await $.fs.write("wake.json", JSON.stringify(grant));
                    }
                    return $.prompt.submit(prompt);
                },'''


def write(path, value):
    temporary = path.with_suffix(".next")
    temporary.write_text(json.dumps(value))
    temporary.replace(path)


def rb_fixture(workspace, args):
    if args == ["mailbox", "listener", "follow", "--events", "--activity", "normal", "--as", ROLE]:
        write(workspace / "probe-following.json", True)
        observed = None
        while True:
            path = workspace / "mailbox-event.json"
            if path.exists():
                notice = json.loads(path.read_text())
                if notice["sequence"] != observed:
                    observed = notice["sequence"]
                    print(json.dumps({"event": notice["event"]}), flush=True)
            sleep(0.05)

    require(args[:4] == ["mailbox", "wake", "--as", ROLE], "unexpected fixture rb command")
    action = args[4]
    if action == "candidates":
        grant = json.loads((workspace / "wake.json").read_text())
        expected = ["--since", grant["since"], "--limit", "200", "--sender", "fixture-sender",
                    "--kind", "reply"]
        require(args[5:] == expected, "wake changed the candidate filter")
        notice = json.loads((workspace / "mailbox-event.json").read_text())
        print(json.dumps({"message_ids": notice["message_ids"], "next": None}))
        return

    session = json.loads((workspace / "wake.json").read_text())["session"]
    require(args[4:9] == ["receipt", "--harness", "claude", "--session", session],
            "wake changed the receipt's harness or session")
    verb, value = args[9:]
    path = workspace / "receipt.json"
    pending = json.loads(path.read_text()) if path.exists() else None
    if verb == "reserve":
        if (workspace / f"probe-settled-{value}.json").exists():
            reply = {"status": "settled"}
        elif pending:
            reply = {"status": "pending", "receipt": pending}
        else:
            pending = {"id": value + "-receipt", "message_id": value}
            write(path, pending)
            reply = {"status": "reserved", "receipt": pending}
    else:
        require(pending and pending["id"] == value, "wake resolved the wrong receipt")
        require(verb in ("settle", "release"), "unknown receipt operation")
        path.unlink()
        write(workspace / f"probe-{verb}d-{pending['message_id']}.json", pending)
        reply = {"status": "settled" if verb == "settle" else "idle"}
    print(json.dumps(reply))


def configure(plugin, workspace, session, environment, settings):
    hooks = plugin / "hooks"
    for module in ("register.js", "wake.js"):
        shutil.copyfile(MOD / "hooks" / module, hooks / module)
    # Arrange a grant change after the mod's preflight and before its native model step.
    adapter = hooks / "register.js"
    source = adapter.read_text()
    require(source.count(SUBMIT) == 1, "the fixture cannot locate the native prompt adapter")
    adapter.write_text(source.replace(SUBMIT, PAUSE_BEFORE_SUBMIT))
    manifest = json.loads((MOD / ".claude-plugin/plugin.json").read_text())
    manifest["userConfig"]["wakeGrant"]["default"] = str((workspace / "wake.json").relative_to(ROOT))
    write(plugin / ".claude-plugin/plugin.json", manifest)
    now = datetime.now(timezone.utc)

    def timestamp(value):
        return value.isoformat(timespec="milliseconds").replace("+00:00", "Z")

    write(workspace / "wake.json", {
        "role": ROLE, "session": session, "senders": ["fixture-sender"], "kinds": ["reply"],
        "since": timestamp(now - timedelta(minutes=1)), "expiresAt": timestamp(now + timedelta(minutes=1)),
    })
    binary = workspace / "rb"
    command = shlex.join([sys.executable, "-B", str(Path(__file__).resolve()), "--rb-fixture", str(workspace)])
    binary.write_text(f'#!/bin/sh\nexec {command} "$@"\n')
    binary.chmod(0o700)
    environment["PATH"] = str(workspace) + os.pathsep + environment["PATH"]
    settings["sandbox"] = {"enabled": True}


def probe(session, requests, resume_busy):
    def arrive(sequence, event, *messages):
        write(session.work / "mailbox-event.json", {"sequence": sequence, "event": event,
                                                    "message_ids": messages})

    session.control("initialize")
    require(session.witness("following"), "the checkout mod did not attach to the managed follower")
    arrive(1, "ready", "msg_first")
    provider_request(requests, "wake")
    session.witness("settled-msg_first")

    session.prompt("Hold for message")
    provider_request(requests, "busy")
    arrive(2, "mailbox_changed", "msg_first", "msg_second")
    no_provider_request(requests)
    resume_busy.set()
    provider_request(requests, "wake")
    session.witness("settled-msg_second")
    arrive(3, "ready", "msg_first", "msg_second")
    no_provider_request(requests)

    write(session.work / "probe-revoke.json", True)
    arrive(4, "mailbox_changed", "msg_revoked")
    session.witness("released-msg_revoked")
    no_provider_request(requests)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--rb-fixture"]:
        rb_fixture(Path(sys.argv[2]), sys.argv[3:])
    else:
        claude = shutil.which("claude")
        require(claude, "claude must be available on PATH")
        with TemporaryDirectory(dir=local_directory(ROOT, "target/claude-managed-mailbox-probe")) as temporary:
            with provider_fixture() as (port, requests, resume_busy, _):
                work = Path(temporary)
                try:
                    with claude_fixture(claude, work, port, configure) as session:
                        probe(session, requests, resume_busy)
                except RuntimeError:
                    debug = work / "claude-debug.log"
                    if debug.exists():
                        for line in debug.read_text().splitlines()[-125:]:
                            if any(word in line for word in ("[mod", "ERROR", "sandbox", "ReasonBraid")):
                                print(line[:700], file=sys.stderr)
                    raise
        print("CLAUDE-MANAGED-MAILBOX-WAKE: catch-up, repeated arrivals, busy hold, exact receipts and revocation passed")
