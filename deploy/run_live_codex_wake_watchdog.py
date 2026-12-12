#!/usr/bin/env python3
"""Run the bounded, self-addressed live Codex wake qualification independently."""

import argparse
from datetime import datetime, timedelta, timezone
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from time import sleep

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from harness_private_store import Directory


def now():
    return datetime.now(timezone.utc)


def emit(event, **details):
    print(json.dumps({"at": now().isoformat(), "event": event, **details}), flush=True)


class WatchedWait:
    def __init__(self, phase, expected, deadline, **details):
        self.details = {"phase": phase, "expected": expected, **details}
        self.deadline = deadline
        self.released_by = None
        emit("wait_armed", **self.details, deadline=deadline.isoformat())

    def check(self, occurred, at):
        if self.released_by is None:
            if occurred:
                self.released_by = "expected_event"
            elif at >= self.deadline:
                self.released_by = "watchdog_timer"
            if self.released_by:
                emit("wait_resolved", **self.details, released_by=self.released_by)
        return self.released_by


def read(root, path):
    try:
        with root.walk(path.parent.as_posix(), private=True) as directory:
            return json.loads(directory.read_file(path.name))
    except FileNotFoundError:
        return {}


def settled(root, receipts, message):
    node = receipts / "settled-index"
    for component in (*sha256(message.encode()).digest(), None):
        state = read(root, node / "state.json")
        if state != "branch":
            return message in state.get("entries", {})
        if component is None:
            raise ValueError("Invalid managed receipt index depth")
        node /= f"{component:02x}"


def run(root, args, until):
    state = Path(args.state)
    profile = read(root, Path(args.profile))
    role = profile["role"]
    with root.walk(state.as_posix(), private=True):
        env = dict(os.environ, REASONBRAID_CLI_STATE=state.as_posix())

    def cli(*command, input=None):
        result = subprocess.run([ROOT / "target/debug/rb", "mailbox", *command, "--as", role],
                                input=input, text=True, capture_output=True, timeout=8,
                                cwd=ROOT, env=env)
        if result.returncode:
            raise RuntimeError(f"Mailbox command failed: {' '.join(command[:2])}: {result.stderr.strip()}")
        return json.loads(result.stdout)

    def checked_health():
        health = cli("listener", "health", "--expect-enrolled-session")
        if health["lifecycle"]["state"] != "clear" or health["native_pairing"]["state"] != "matching":
            raise ValueError("The saved role has a lifecycle hold or its native pairing changed")
        return health

    binding = checked_health()["binding"]
    if not re.fullmatch(r"[a-f0-9]{64}", binding):
        raise ValueError("Invalid saved mailbox binding")
    identity = cli("listener", "reminder-target", "--if-binding", binding)
    if (identity["server"] != profile["server"] or identity["tenant_id"] != profile["tenant_id"]
            or identity["server"] not in ("http://127.0.0.1:4310", "http://localhost:4310")):
        raise ValueError("The saved mailbox differs from the local approved profile")
    role_id = identity["role_id"]
    listener = state / "listeners" / binding
    managed_file = listener / "codex-managed-wake" / "state.json"
    managed = read(root, managed_file)
    grant = managed["grant"]
    expected = profile["grant"]["pairing"]
    paired = grant["pairing"]
    if (paired != {**expected, "workspace": "" if expected["workspace"] == "." else expected["workspace"],
                   "role_id": role_id} or grant["senders"] != [role_id] or grant["kinds"] != ["other"]
            or grant["paused"] or datetime.fromisoformat(grant["expires_at"]) <= until):
        raise ValueError("The active grant differs from the scoped self-addressed test")
    thread = paired["thread_id"]
    scope = sha256(json.dumps(["codex", thread], separators=(",", ":")).encode()).hexdigest()
    receipts = listener / "wake-receipts" / scope
    pairing = json.dumps({**paired, "workspace": str(ROOT / paired["workspace"]),
                          "socket": str(ROOT / paired["socket"])})
    revision = managed["revision"]

    def check_authority():
        if checked_health()["binding"] != binding or read(root, managed_file) != managed:
            raise ValueError("The mailbox binding or managed grant changed")

    def require_time():
        if now() >= until:
            raise TimeoutError("The watchdog deadline expired")

    def native_state():
        return cli("session-state", role, "--json", input=pairing)["state"]

    if not settled(root, receipts, args.settled_message):
        raise ValueError("The predecessor message has no exact managed settlement")
    check_authority()
    if args.check:
        emit("verified", predecessor=args.settled_message, native_state=native_state())
        return

    emit("armed", predecessor=args.settled_message, expires_at=until.isoformat())
    for phase in ("repeat", "continuation"):
        idle = WatchedWait(phase, "native_idle", until)
        while True:
            check_authority()
            released_by = idle.check(native_state() == "idle", now())
            if released_by == "expected_event":
                break
            if released_by == "watchdog_timer":
                raise TimeoutError("The native thread did not reach idle")
            sleep(2)
        check_authority()
        require_time()
        key = f"rb-live-wake-{args.settled_message}-{phase}"
        text = ("ReasonBraid live wake canary 2. Verify this exact managed wake and let the turn finish so the watchdog can verify settlement."
                if phase == "repeat" else
                "ReasonBraid live wake follow-up. Read the watchdog journal and finish verifying the settled repeat before acknowledging it.")
        queued = cli("send", role_id, "--kind", "other", "--idempotency-key", key, "--json", text)
        if queued["sender_id"] != role_id or queued["recipient_role"] != role_id or queued["kind"] != "other":
            raise ValueError("The accepted message differs from the approved self-addressed scope")
        message = queued["message_id"]
        emit("queued", phase=phase, message_id=message)
        dispatch = WatchedWait(phase, "managed_receipt", min(now() + timedelta(seconds=15), until),
                               message_id=message)
        settlement = WatchedWait(phase, "managed_settlement", until, message_id=message)
        previous = None
        while True:
            check_authority()
            wake = cli("listener", "status", "--stream", "--harness")["codex_wake"]
            worker_status = (wake.get("last_attempt") or {}).get("status")
            pending = read(root, receipts / "state.json").get("pending")
            has_pending = pending is not None
            completed = settled(root, receipts, message)
            observed = (worker_status, has_pending)
            if observed != previous:
                emit("observed", phase=phase, message_id=message, worker_status=worker_status,
                     pending_receipt=has_pending)
                previous = observed
            recovery_due = False
            at = now()
            if dispatch.released_by is None:
                receipt = completed or (has_pending and pending["message_id"] == message)
                recovery_due = dispatch.check(receipt, at) == "watchdog_timer"
            settled_by = settlement.check(completed, at)
            if settled_by == "expected_event":
                break
            if settled_by == "watchdog_timer":
                raise TimeoutError("The exact managed receipt did not settle")
            if recovery_due:
                check_authority()
                require_time()
                if has_pending or wake["state"] not in ("watching", "configured"):
                    emit("recovery_held", phase=phase, message_id=message, reason="managed_receipt_or_grant")
                elif native_state() != "idle":
                    emit("recovery_held", phase=phase, message_id=message, reason="native_thread")
                else:
                    response = cli("wake", "codex-recover", "--revision", revision,
                                   "--before", until.isoformat(), message)
                    emit("recovery_attempt", phase=phase, message_id=message, status=response["status"])
            sleep(2)
        emit("settled", phase=phase, message_id=message)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", required=True, help="private checkout-relative CLI state")
    parser.add_argument("--profile", required=True, help="private checkout-relative wake profile")
    parser.add_argument("--settled-message", required=True, help="exact predecessor wake receipt")
    parser.add_argument("--expires-at", required=True, type=datetime.fromisoformat)
    parser.add_argument("--check", action="store_true", help="verify the pairing and predecessor without dispatch")
    args = parser.parse_args()
    if args.expires_at.tzinfo is None or not now() < args.expires_at <= now() + timedelta(minutes=15):
        parser.error("The watchdog requires an explicit deadline within the next fifteen minutes")
    try:
        with Directory.root() as root:
            run(root, args, args.expires_at)
    except (OSError, RuntimeError, TypeError, ValueError, KeyError, subprocess.SubprocessError) as error:
        emit("stopped", reason=str(error))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
