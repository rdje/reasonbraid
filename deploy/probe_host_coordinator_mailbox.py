#!/usr/bin/env python3
"""Verify coordinator intake, grant delivery, and exact holder reports through rb."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from contextlib import closing, contextmanager, ExitStack, nullcontext, redirect_stderr, redirect_stdout
from datetime import datetime, timezone
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from io import StringIO
from pathlib import Path
import plistlib
import re
import sqlite3
import subprocess
import sys
from tempfile import mkdtemp
from threading import Barrier, Event, Thread
from time import monotonic_ns, time
from types import SimpleNamespace
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit
from uuid import uuid4

import coordinate_host_mailbox as adapter
from coordinate_host import (DATABASE, GRANT_CHECK_IN_SCHEMA_VERSION, HELD, LAUNCH_COMPLETION_SCHEMA_VERSION, LAUNCH_RECOVERY_SCHEMA_VERSION,
                             MAILBOX_REQUESTS, PRESSURE_MAX_GAP_SECONDS, SCHEMA_VERSION, TABLE, bind_mailbox_request, cancel,
                             change_grant, clear_claim, coordinator_directory_fingerprint, describe_pressure,
                             grant, native_boot_session, pin_queue_identity, queue_database, record_pressure,
                             sample_host_memory, status, submit)
from coordinate_host_mailbox import CHECK_IN_TYPE, GRANT_TYPE, REPORT_TYPE, REQUEST_TYPE, request_terms
from guard_startup_diagnostic import Memory
from mailbox_host_ownership import (WAKE_OBSERVATION_MAX_AGE_SECONDS, hold_mailbox_claim, locked_owner_record,
                                    open_ownership_store, publish_owned_wake, wake_observation_name)
from probe_codex_mailbox_wake import ROOT, local_directory, require, timestamp
from probe_mailbox_host_supervisor import fixture_cli, fixture_worktree, local_supervisor, native_supervisor
from probe_pi_listener_exit import wait_for
from reconcile_mailbox_launch_agent import NATIVE_NO_SERVICE, launchctl


WORKER = """
import sys
from time import monotonic, sleep
from types import SimpleNamespace
import coordinate_host_mailbox as adapter
from guard_startup_diagnostic import Memory

directory, observed_at, *arguments = sys.argv[1:]
options = {}
if observed_at:
    now = int(observed_at)
    adapter.time = SimpleNamespace(time=lambda: now, monotonic=monotonic, sleep=sleep)
    options = dict(read_memory=lambda: Memory(16 * 1024**3, 8 * 1024**3, "scheduler fixture"),
                   read_boot=lambda: "scheduler fixture boot", ticks=lambda: now * 10**9)
if "--watch" in arguments:
    adapter.DISPATCH_POLL_SECONDS = 0.1
raise SystemExit(adapter.main(arguments, state_directory=directory, **options))
"""

WORKLOAD_RUNNER = """
import sys
import run_host_grant as launcher
from guard_startup_diagnostic import Memory

observed_at, *arguments = sys.argv[1:]
now = int(observed_at)
raise SystemExit(launcher.main(arguments,
    read_memory=lambda: Memory(16 * 1024**3, 8 * 1024**3, "scheduler fixture"),
    read_boot=lambda: "scheduler fixture boot", ticks=lambda: now * 10**9, clock=lambda: now))
"""


def probe_grant_check_in(work):
    queue = work.relative_to(ROOT).as_posix()
    now = int(time())
    coordinator = {"binding": "a" * 64, "role_id": f"rol_{uuid4()}", "tenant_id": f"ten_{uuid4()}",
                   "server": "http://127.0.0.1:4310"}
    holder = {**coordinator, "binding": "b" * 64, "role_id": f"rol_{uuid4()}"}
    pairing = {"binding": holder["binding"], "enrollment_expectation": {
        "state": "verified", "session_digest": "c" * 64}, "lifecycle": {"state": "clear"},
        "native_pairing": {"state": "matching"}}
    env = {"REASONBRAID_CLI_STATE": queue}
    checks = []
    sent = {}
    attempts = []
    after_health = None

    @contextmanager
    def mailbox_scope(args, operation, *, mailbox_kind="coordinator"):
        expected = holder if mailbox_kind == "recipient" else coordinator
        if args.binding != expected["binding"]:
            raise ValueError(f"The saved {mailbox_kind} mailbox does not match the pinned binding.")
        yield Path("rb"), expected, env, lambda: checks.append(mailbox_kind)

    def mailbox_cli(command, **options):
        require(options["env"] == env, "The coordinator used a different saved recipient store.")
        if command[1:5] == ["mailbox", "listener", "health", "--expect-enrolled-session"]:
            if after_health is not None:
                after_health()
            return SimpleNamespace(stdout=json.dumps(pairing))
        require(command[1:4] == ["mailbox", "send", holder["role_id"]],
                "The coordinator did not send through the exact recipient route.")
        key = next(value.removeprefix("--idempotency-key=") for value in command
                   if value.startswith("--idempotency-key="))
        body = json.loads(options["input"])
        attempts.append((key, body))
        if key not in sent:
            sent[key] = f"msg_{uuid4().hex}"
            raise subprocess.TimeoutExpired(command, options["timeout"])
        return SimpleNamespace(returncode=0, stdout=json.dumps({
            "message_id": sent[key], "sender_id": coordinator["role_id"], "recipient_role": holder["role_id"],
            "kind": "other", "reply_to": None, "replayed": True,
        }))

    def issue(at):
        request = SimpleNamespace(request_id=str(uuid4()), role=holder["role_id"],
                                  duration_seconds=180, peak_bytes=2**20, earliest=0, pausable=True, shared=False)
        with queue_database(queue, change=True, create=True) as db:
            submit(db, request, at)
            bind_mailbox_request(db, request.request_id, f"msg_{uuid4().hex}", coordinator)
            decision = grant(db, 86, at, lambda: Memory(16 * 1024**3, 8 * 1024**3, "fixture"), lambda: at)
            require(decision["decision"] == "granted", "The fixture failed to issue a grant.")
            db.execute("UPDATE mailbox_requests SET notice_message_id = ? WHERE request_id = ?",
                       (f"msg_{uuid4().hex}", request.request_id))
        return decision["request"]["grant_id"]

    def invoke(*args, expected_error=None, recipient_binding=holder["binding"]):
        command = ["--mailbox", "coordinator", "--mailbox-state-dir", queue, "--binding", coordinator["binding"],
                   "--allow-role", holder["role_id"], "--recipient-mailbox", "peer", "--recipient-state-dir", queue,
                   "--recipient-binding", recipient_binding, *args]
        with redirect_stdout(StringIO()) as out, redirect_stderr(StringIO()) as error:
            try:
                status = adapter.main(command, state_directory=queue)
            except SystemExit as failure:
                require(expected_error is not None and failure.code == 2 and expected_error in error.getvalue(),
                        error.getvalue())
                return
        require(expected_error is None and status == 0, "The command should have refused.")
        return json.loads(out.getvalue())

    def clock_at(value):
        return datetime.fromtimestamp(value, timezone.utc).isoformat()

    def one_dispatch(at, *, inbox_error=None):
        args = SimpleNamespace(max_used_percent=None, if_queue=None, mailbox="coordinator", mailbox_state_dir=queue,
                               binding=coordinator["binding"], allow_role=[holder["role_id"]], rb_path=None,
                               recipient_mailbox="peer", recipient_state_dir=queue, recipient_binding=holder["binding"],
                               ownership_state_dir=None)
        published = []
        intake = {"next": None}
        with (patch.object(adapter, "time", SimpleNamespace(time=lambda: at)),
              patch.object(adapter, "intake_once", return_value=intake, side_effect=inbox_error),
              patch.object(adapter, "schedule_once", return_value={"decision": "idle"}),
              patch.object(adapter, "dispatch_grant_wake", return_value={"state": "observed"}),
              patch.object(adapter, "publish_dispatch_status", side_effect=lambda _, __, row: published.append(row)),
              redirect_stdout(StringIO())):
            adapter.dispatch(args, queue, None, lambda: "fixture", lambda: at, lambda: bool(published))
        require(len(published) == 1, "The dispatcher did not publish its check-in decision.")
        return published[0]["grant_check_in"]

    first = issue(now)
    with closing(sqlite3.connect(work / DATABASE)) as db, db:
        db.execute("DROP TABLE grant_check_ins")
        db.execute(f"PRAGMA user_version = {LAUNCH_COMPLETION_SCHEMA_VERSION}")
    prior = (work / DATABASE).read_bytes()
    due = clock_at(now + 50)
    child = SimpleNamespace(run=mailbox_cli, DEVNULL=subprocess.DEVNULL, SubprocessError=subprocess.SubprocessError)
    with patch.object(adapter, "pinned_mailbox", mailbox_scope), patch.object(adapter, "subprocess", child):
        require(invoke("--inspect-grant-check-in", first)["state"] == "unarmed"
                and (work / DATABASE).read_bytes() == prior, "Read-only inspection migrated the queue.")
        pairing["native_pairing"]["state"] = "different"
        invoke("--arm-grant-check-in", first, "--check-in-at", due, expected_error="eligible native pairing")
        pairing["native_pairing"]["state"] = "matching"
        invoke("--arm-grant-check-in", first, "--check-in-at", clock_at(now + 180),
               expected_error="time inside the grant")
        armed = invoke("--arm-grant-check-in", first, "--check-in-at", due)
        require(armed == {"grant_id": first, "state": "armed", "due_at": now + 50, "expires_at": now + 180},
                "The check-in did not keep the exact grant window.")
        require(invoke("--arm-grant-check-in", first, "--check-in-at", due) == armed
                and invoke("--inspect-grant-check-in", first) == armed, "Exact retry changed the check-in.")
        invoke("--inspect-grant-check-in", first, recipient_binding="d" * 64,
               expected_error="pinned binding")
        pairing["enrollment_expectation"]["session_digest"] = "d" * 64
        invoke("--arm-grant-check-in", first, "--check-in-at", due, expected_error="different terms")
        pairing["enrollment_expectation"]["session_digest"] = "c" * 64
        with queue_database(queue, change=True) as db:
            change_grant(db, "release", first, now + 5)
        require(invoke("--inspect-grant-check-in", first)["state"] == "released", "Release left a check-in eligible.")
        invoke("--arm-grant-check-in", first, "--check-in-at", due, expected_error="requires a current grant")
        second = issue(now + 5)
        require(invoke("--arm-grant-check-in", second, "--check-in-at", due)["state"] == "armed",
                "The released grant prevented a new check-in.")
        with patch.object(adapter, "time", SimpleNamespace(time=lambda: now + 185)):
            require(invoke("--inspect-grant-check-in", second)["state"] == "expired",
                    "The check-in remained eligible at the end of its grant.")
            invoke("--arm-grant-check-in", second, "--check-in-at", due,
                   expected_error="requires a current grant")
        require(invoke("--cancel-grant-check-in", first)["state"] == "cancelled"
                and invoke("--inspect-grant-check-in", second)["state"] == "armed",
                "A previous grant cancellation affected its successor.")
        cancelled = invoke("--cancel-grant-check-in", second)
        require(invoke("--arm-grant-check-in", second, "--check-in-at", due) == cancelled
                and invoke("--cancel-grant-check-in", second) == cancelled,
                "A cancelled check-in was rearmed or changed on retry.")
        require(one_dispatch(now + 50)["state"] == "no_due_check_in" and not attempts,
                "A released or cancelled schedule was sent.")
        with queue_database(queue, change=True) as db:
            change_grant(db, "release", second, now + 6)
        third = issue(now + 7)
        require(invoke("--arm-grant-check-in", third, "--check-in-at", due)["state"] == "armed",
                "The check-in was not scheduled for delivery.")
        with closing(sqlite3.connect(work / DATABASE)) as db, db:
            db.execute("DROP INDEX one_grant_check_in_delivery")
            db.execute("ALTER TABLE grant_check_ins DROP COLUMN delivery_message_id")
            db.execute(f"PRAGMA user_version = {GRANT_CHECK_IN_SCHEMA_VERSION}")
        legacy = (work / DATABASE).read_bytes()
        require(one_dispatch(now + 49)["state"] == "no_due_check_in" and not attempts
                and (work / DATABASE).read_bytes() == legacy, "An early pass delivered or migrated an armed check-in.")
        pairing["native_pairing"]["state"] = "different"
        require(one_dispatch(now + 50) == {"state": "held", "reason": "pairing_unavailable", "grant_id": third}
                and not attempts, "The dispatcher sent through an unavailable pairing.")
        pairing["native_pairing"]["state"] = "matching"
        pairing["enrollment_expectation"]["session_digest"] = "d" * 64
        require(one_dispatch(now + 50) == {"state": "held", "reason": "pairing_changed", "grant_id": third}
                and not attempts, "The dispatcher sent to a different paired session.")
        pairing["enrollment_expectation"]["session_digest"] = "c" * 64
        require(one_dispatch(now + 50, inbox_error=ValueError("inbox unavailable"))
                == {"state": "held", "reason": "inbox_unavailable"} and not attempts,
                "The dispatcher sent while it could not read coordinator reports.")
        require(one_dispatch(now + 50) == {"state": "unconfirmed", "grant_id": third}
                and len(attempts) == 1, "The dispatcher claimed a timed-out delivery was confirmed.")
        delivered = one_dispatch(now + 51)
        require(delivered["state"] == "delivered" and delivered["delivery_message_id"] == next(iter(sent.values()))
                and len(attempts) == 2 and attempts[0] == attempts[1] and len(sent) == 1,
                "Restarted delivery changed the exact message or created a duplicate.")
        key, body = attempts[0]
        require(key == f"host-check-in-v1-{third}" and body["type"] == CHECK_IN_TYPE
                and body["grant_id"] == third and body["due_at"] == now + 50 and body["expires_at"] == now + 187,
                "The reminder did not carry its exact grant and expiry.")
        require(invoke("--inspect-grant-check-in", third) == delivered
                and one_dispatch(now + 52)["state"] == "no_due_check_in" and len(attempts) == 2,
                "The dispatcher repeated an already confirmed delivery.")
        with queue_database(queue, change=True) as db:
            change_grant(db, "release", third, now + 52)
        final = invoke("--inspect-grant-check-in", third)
        require(final["state"] == "released" and final["delivery_message_id"] == delivered["delivery_message_id"],
                "Release lost the confirmed check-in receipt.")
        fourth = issue(now + 53)
        require(invoke("--arm-grant-check-in", fourth, "--check-in-at", clock_at(now + 55))["state"] == "armed",
                "The expiry control could not schedule its check-in.")
        require(one_dispatch(now + 233)["state"] == "no_due_check_in" and len(attempts) == 2,
                "The dispatcher sent a check-in at its grant expiry.")
        with queue_database(queue, change=True) as db:
            change_grant(db, "release", fourth, now + 233)
        fifth = issue(now + 235)
        require(invoke("--arm-grant-check-in", fifth, "--check-in-at", clock_at(now + 240))["state"] == "armed",
                "The cancellation race control could not schedule its check-in.")

        def cancel_after_observation():
            with queue_database(queue, change=True) as db:
                db.execute("UPDATE grant_check_ins SET cancelled = 1 WHERE grant_id = ?", (fifth,))

        after_health = cancel_after_observation
        require(one_dispatch(now + 240)["state"] == "no_due_check_in" and len(attempts) == 2,
                "The dispatcher sent after a cancellation raced its pairing read.")
    require("coordinator" in checks and "recipient" in checks, "Both mailbox bindings must be rechecked.")
    print("GRANT-CHECK-IN: exact schedule, due dispatch, pairing fence, timeout replay, expiry and cancellation passed.")


def restore_single_grant_schema(path, version):
    with closing(sqlite3.connect(path)) as db, db:
        db.execute("DROP TABLE grant_check_ins")
        db.execute("DROP TABLE launch_recovery")
        db.execute("DROP TABLE managed_launch")
        db.execute("DROP TABLE protected_turn")
        db.execute("DROP TABLE pressure_observation")
        db.execute("DROP TRIGGER compatible_grant_insert")
        db.execute("DROP TRIGGER compatible_grant_update")
        db.execute("DROP INDEX held_grants")
        db.execute("ALTER TABLE requests DROP COLUMN shared")
        db.execute(f"CREATE UNIQUE INDEX one_held_grant ON requests((1)) WHERE {HELD}")
        if version < 4:
            db.execute("DROP TABLE mailbox_grant_reports")
        db.execute(f"PRAGMA user_version = {version}")


@contextmanager
def owning_supervisor(rb, workspace, registry, origin, tenant, role, alias, *, foreground=False):
    private = fixture_worktree(workspace)
    cli, env = fixture_cli(rb, workspace, private / "cli")
    scripts = ROOT / "deploy"
    identity = subprocess.run([sys.executable, "-B", scripts / "supervise_mailboxes.py",
                               "--worktree", "--ownership-worktree-id"], cwd=workspace, env=env,
                              capture_output=True, check=True, timeout=10)
    options = ["--saved-state-dir", ".mailbox/cli", "--report-file", ".mailbox/host.jsonl",
               "--if-worktree", json.loads(identity.stdout)["worktree_id"],
               "--ownership-state-dir", registry.relative_to(ROOT).as_posix()]
    sample_path = registry / wake_observation_name(origin, tenant, role)

    def sample(after=0):
        try:
            row = json.loads(sample_path.read_bytes())["observation"]
        except FileNotFoundError:
            return None
        wake = row["wake"]
        return row if row["observed_tick"] > after and ready_owner_wake(wake) else None

    cli("connect", f"{origin}/onboarding?tenant_id={tenant}", "--enroll", alias, "--save-only")
    try:
        if foreground:
            command = [sys.executable, "-B", scripts / "supervise_mailboxes.py", "--worktree", *options]
            with ExitStack() as owner:
                restart = owner.enter_context(local_supervisor(command, workspace, env, private / "supervisor.log",
                                                               extra_arguments=("--interval", "0.5")))
                yield sample, restart, owner.close
        else:
            with registered_owner(scripts, workspace, private, env, options) as (restart, stop):
                yield sample, restart, stop
    finally:
        cli("listener", "stop", f"--as={alias}")
        wait_for(lambda: not json.loads(cli("listener", "status", "--stream", "--owner", f"--as={alias}"))["owned"],
                 "the detached owning fixture listener to leave")


@contextmanager
def registered_owner(scripts, workspace, private, env, options):
    command = [sys.executable, "-B", scripts / "reconcile_mailbox_launch_agent.py", *options]
    label = "org.reasonbraid.mailbox-host." + sha256(os.fsencode(workspace)).hexdigest()[:20]
    target = f"gui/{os.geteuid()}/{label}"
    definition = Path.home() / "Library" / "LaunchAgents" / f"{label}.plist"
    (private / "launchd-label").write_text(label + "\n", encoding="utf-8")

    def reconcile(*options):
        result = subprocess.run([*command, *options], cwd=workspace, env=env, capture_output=True,
                                text=True, timeout=30)
        require(result.returncode == 0, result.stderr or result.stdout)
        report = json.loads(result.stdout)
        require(report["label"] == label, "The owner reconciliation targeted a different job")
        return report["state"]

    def pid():
        match = re.search(r"^\s*pid = (\d+)$", launchctl("print", target).stdout, re.MULTILINE)
        return match[1] if match else None

    def restart():
        original = wait_for(pid, "the running registered mailbox supervisor")
        result = launchctl("kill", "SIGTERM", target)
        require(result.returncode == 0, result.stderr)
        wait_for(lambda: (current := pid()) is not None and current != original,
                 "the replacement registered mailbox supervisor", timeout=30)

    def stop():
        require(reconcile("--remove") == "removed" and launchctl("print", target).returncode == NATIVE_NO_SERVICE
                and not definition.exists(), "The exact owner fixture registration was not removed")

    require(not definition.exists() and launchctl("print", target).returncode == NATIVE_NO_SERVICE,
            "The mailbox owner fixture label is already in use")
    try:
        require(reconcile() == "loaded", "The host did not load the owning supervisor")
        yield restart, stop
    finally:
        if definition.exists():
            stop()


def ready_owner_wake(wake):
    return (wake.get("state") == "observed" and wake.get("managed") is True
            and wake.get("owned") is True and wake.get("stream") == "ready")


def probe(work, native_dispatcher=False, *, registered_dispatcher=False, live_owner=False, foreground=False):
    state, queue, legacy, previous = (work / name for name in ("mailbox", "queue", "legacy", "previous"))
    for path in (state, queue, legacy, previous):
        path.mkdir(mode=0o700)
    rb = ROOT / "target/debug/rb"
    require(os.access(rb, os.X_OK), "Build the checkout rb before running this probe")
    recipient, alternate, allowed, outsider, tenant = (
        f"{prefix}_{uuid4()}" for prefix in ("rol", "rol", "rol", "rol", "ten"))
    alias = "coordinator fixture"
    alternate_alias = "second coordinator fixture"
    owner_alias = "owned-peer"
    terms = {"type": REQUEST_TYPE, "duration_seconds": 180, "peak_bytes": 536870912, "pausable": True}

    def message(sender, body, *, kind="other", reply_to=None):
        return {"message_id": f"msg_{uuid4().hex}", "sender_id": sender, "kind": kind,
                "body": json.dumps(body), "reply_to": reply_to, "created_at": timestamp()}

    ordinary = message(allowed, {"type": "unrelated"})
    forged = message(outsider, {**terms, "role": allowed})
    spoofed = message(allowed, {**terms, "role": outsider})
    invalid_sharing = message(allowed, {**terms, "shared": "true"})
    good = message(allowed, terms)
    racing = message(allowed, terms)
    accept_during_read = Event()
    incoming = [forged, spoofed, invalid_sharing, good]
    pages = []
    notices = []
    acknowledgements = []
    ack_fail_once = set()
    receipt = {"message_id": f"msg_{uuid4().hex}", "sender_id": recipient, "recipient_role": allowed,
               "kind": "other", "reply_to": None, "replayed": True}
    shared_receipt = {**receipt, "message_id": f"msg_{uuid4().hex}", "replayed": False}
    scheduled_receipt = {**receipt, "message_id": f"msg_{uuid4().hex}"}
    rebind = Event()
    rotate_queue_directory = Event()
    original_queue_directory = work / "original-queue"
    replacement_queue_directory = work / "replacement-queue"
    rotate_queue_database = Event()
    original_queue_database = work / "original-queue.sqlite3"
    replacement_queue_database = work / "replacement-queue.sqlite3"
    state_file = state / "state.json"
    dispatching = Event()
    inbox_outage = Event()
    notice_outage = Event()
    unavailable_notice_role = None
    handoff_receipts = None
    dispatch_receipt = {**receipt, "message_id": f"msg_{uuid4().hex}", "replayed": False}
    stopping_owner_stream = Event()

    def saved_state(origin, principal, *, coordinator_tenant=tenant):
        return json.dumps({"version": 3, "principals": {
            alias: {"kind": "role", "id": principal, "tenant": coordinator_tenant, "server": origin},
            alternate_alias: {"kind": "role", "id": alternate, "tenant": tenant, "server": origin},
        }, "threads": {}})

    class Mailbox(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def send_json(self, status_code, body):
            encoded = json.dumps(body).encode()
            self.send_response(status_code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(encoded)))
            self.end_headers()
            self.wfile.write(encoded)

        def do_GET(self):
            url = urlsplit(self.path)
            principal = self.headers.get("x-reasonbraid-principal")
            if live_owner and principal == allowed:
                self.serve_owner(url.path)
                return
            if url.path != "/v1/messages" or principal not in (recipient, alternate):
                self.send_error(403)
                return
            if inbox_outage.is_set():
                self.send_error(503)
                return
            after = parse_qs(url.query).get("after", [None])[0]
            pages.append(after)
            if after is None:
                page = {"messages": [ordinary], "next": "second"}
            elif after == "second":
                page = {"messages": incoming, "next": None}
                if accept_during_read.is_set():
                    accept_during_read.clear()
                    accepted_terms = request_terms(racing, racing["message_id"], {allowed})
                    authority = {"binding": binding, "role_id": recipient, "tenant_id": tenant}
                    with queue_database(relative_queue, change=True) as db:
                        submit(db, accepted_terms, int(time()))
                        bind_mailbox_request(db, accepted_terms.request_id, racing["message_id"], authority)
                if rebind.is_set():
                    replacement = state / "replacement.json"
                    replacement.write_text(saved_state(origin, outsider), encoding="utf-8")
                    replacement.replace(state_file)
                    rebind.clear()
                if rotate_queue_directory.is_set():
                    rotate_queue_directory.clear()
                    queue.replace(original_queue_directory)
                    replacement_queue_directory.replace(queue)
                if rotate_queue_database.is_set():
                    rotate_queue_database.clear()
                    (queue / DATABASE).replace(original_queue_database)
                    if replacement_queue_database.exists():
                        replacement_queue_database.replace(queue / DATABASE)
            else:
                self.send_error(400)
                return
            self.send_json(200, page)

        def serve_owner(self, path):
            if path == "/v1/messages/identity":
                self.send_json(200, {"name": owner_alias, "tenant_id": tenant, "principal_id": allowed})
            elif path in ("/v1/messages", "/v1/messages/metadata"):
                self.send_json(200, {"messages": [], "next": None})
            elif path == "/v1/messages/events":
                try:
                    self.send_response(200)
                    self.send_header("Content-Type", "text/event-stream")
                    self.end_headers()
                    self.wfile.write(b"event: ready\ndata: {}\n\n")
                    self.wfile.flush()
                    while not stopping_owner_stream.wait(3):
                        self.wfile.write(b"event: heartbeat\ndata: {}\n\n")
                        self.wfile.flush()
                except (BrokenPipeError, ConnectionResetError):
                    return
            else:
                self.send_error(404)

        def do_POST(self):
            if live_owner and self.path == "/v1/enrollments":
                request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                if request.get("name") != owner_alias or request.get("tenant_id") != tenant:
                    self.send_error(400)
                    return
                self.send_json(200, {"kind": "role", "name": owner_alias, "tenant_id": tenant, "principal_id": allowed})
                return
            if self.headers.get("x-reasonbraid-principal") != recipient:
                self.send_error(403)
                return
            if self.path.startswith("/v1/messages/") and self.path.endswith("/ack"):
                wanted = self.path.split("/")[-2]
                with queue_database(ack_queue, change=False) as db:
                    accepted_request = db.execute("SELECT 1 FROM mailbox_requests WHERE message_id = ?",
                                                  (wanted,)).fetchone() is not None
                    accepted_report = db.execute("SELECT 1 FROM mailbox_grant_reports WHERE message_id = ?",
                                                 (wanted,)).fetchone() is not None
                acknowledgements.append((wanted, accepted_request or accepted_report))
                if wanted in ack_fail_once:
                    ack_fail_once.remove(wanted)
                    self.send_error(503)
                    return
                incoming[:] = [row for row in incoming if row["message_id"] != wanted]
                self.send_json(200, {"message_id": wanted, "acknowledged_at": timestamp(),
                                     "state": "acknowledged", "replayed": False})
                return
            if self.path != "/v1/messages":
                self.send_error(403)
                return
            data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            notices.append(data)
            if notice_outage.is_set() or data["recipient_role"] == unavailable_notice_role:
                self.send_error(503)
            elif handoff_receipts is not None:
                key = data["idempotency_key"]
                prior = handoff_receipts.get(key)
                if prior is None:
                    prior = {**receipt, "message_id": f"msg_{uuid4().hex}",
                             "recipient_role": data["recipient_role"], "replayed": False}
                    handoff_receipts[key] = prior
                    self.send_json(201, prior)
                else:
                    self.send_json(200, {**prior, "replayed": True})
            elif dispatching.is_set():
                self.send_json(201, dispatch_receipt)
            elif len(notices) == 1:
                self.send_error(503)
            elif data == notices[0]:
                self.send_json(200, receipt)
            elif len(notices) == 3:
                self.send_json(201, shared_receipt)
            elif len(notices) == 4:
                self.send_error(503)
            elif len(notices) == 5 and data == notices[3]:
                self.send_json(200, scheduled_receipt)
            else:
                self.send_error(409)

    with ThreadingHTTPServer(("127.0.0.1", 0), Mailbox) as server:
        origin = f"http://127.0.0.1:{server.server_port}"
        original = saved_state(origin, recipient)
        state_file.write_text(original, encoding="utf-8")
        env = dict(os.environ, PATH=f"{rb.parent}{os.pathsep}{os.environ['PATH']}",
                   NO_PROXY="127.0.0.1,localhost", REASONBRAID_CLI_STATE=str(state))
        env.pop("REASONBRAID_SERVER", None)
        def observed_binding(saved_alias, state_dir=state):
            binding_env = dict(env, REASONBRAID_CLI_STATE=str(state_dir))
            binding_env.pop("REASONBRAID_SERVER", None)
            health = subprocess.run([rb, "mailbox", "listener", "health", "--as", saved_alias], cwd=ROOT, env=binding_env,
                                    check=True, capture_output=True, text=True, timeout=10)
            return json.loads(health.stdout)["binding"]

        binding = observed_binding(alias)
        alternate_binding = observed_binding(alternate_alias)
        relative_queue = queue.relative_to(ROOT).as_posix()
        ack_queue = relative_queue
        command = [sys.executable, "-B", "-c", WORKER]
        env.update(PYTHONPATH=str(ROOT / "deploy"), REASONBRAID_SERVER="http://127.0.0.1:9")
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()

        def arguments(*operation, pinned=binding, saved_alias=alias, destination=relative_queue,
                      allowed_role=allowed, additional_roles=(), observed_at=""):
            return [*command, destination, str(observed_at), *operation, "--mailbox", saved_alias,
                    "--mailbox-state-dir", state.relative_to(ROOT).as_posix(),
                    "--binding", pinned, "--allow-role", allowed_role,
                    *(f"--allow-role={role}" for role in additional_roles)]

        def invoke(*operation, expected=0, **options):
            result = subprocess.run(arguments(*operation, **options), cwd=ROOT, env=env,
                                    capture_output=True, text=True, timeout=20)
            require(result.returncode == expected, result.stderr or result.stdout)
            return json.loads(result.stdout) if expected == 0 else result.stderr

        def intake(wanted, **options):
            return invoke(wanted["message_id"], **options)

        def deliver(grant_id, **options):
            return invoke("--deliver-grant", grant_id, **options)

        def apply_report(report, **options):
            return invoke("--apply-report", report["message_id"], **options)

        try:
            wrong_binding = "0" * 64
            require(binding != wrong_binding
                    and "pinned binding" in intake(good, expected=2, pinned=wrong_binding) and not pages,
                    "An unverified binding reached the network")
            require("outside" in intake(forged, expected=2), "A claimed identity replaced the recorded sender")
            require("scheduling fields" in intake(spoofed, expected=2), "A body was allowed to supply a role")
            require("scheduling fields" in intake(invalid_sharing, expected=2), "A string was accepted as a sharing mode")
            require("scheduling fields" in intake(ordinary, expected=2) and not (queue / DATABASE).exists(),
                    "An ordinary or refused message reached the queue")
            rebind.set()
            require("changed during inbox inspection" in intake(good, expected=2) and not (queue / DATABASE).exists(),
                    "A mailbox rebound during the inbox read still wrote the queue")
            state_file.write_text(original, encoding="utf-8")
            replacement_queue_directory.mkdir(mode=0o700)
            rotate_queue_directory.set()
            try:
                replaced = intake(good, expected=2)
                require("directory changed" in replaced
                        and not any(queue.iterdir()) and not any(original_queue_directory.iterdir()),
                        "Manual intake initialized a different queue directory")
            finally:
                rotate_queue_directory.clear()
                if original_queue_directory.exists():
                    queue.replace(replacement_queue_directory)
                    original_queue_directory.replace(queue)

            pages.clear()
            accepted = intake(good)
            require(pages == [None, "second"] and accepted["source_message"] == good["message_id"]
                    and accepted["request"]["role"] == allowed and accepted["request"]["grant_id"] is None
                    and accepted["request"]["pausable"] and not accepted["replayed"],
                    "The accepted request lost its exact source, sender, or terms")
            follow_up = message(allowed, terms)
            incoming.append(follow_up)
            accepted_store = (queue / DATABASE).read_bytes()
            for copy_database in (True, False):
                if copy_database:
                    replacement_queue_database.write_bytes(accepted_store)
                rotate_queue_database.set()
                try:
                    replaced = intake(follow_up, expected=2)
                    current_store = (queue / DATABASE).read_bytes() if (queue / DATABASE).exists() else None
                    require("pinned host coordinator store" in replaced
                            and original_queue_database.read_bytes() == accepted_store
                            and current_store == (accepted_store if copy_database else None),
                            "Manual intake changed or reinitialized a replaced database")
                finally:
                    rotate_queue_database.clear()
                    if original_queue_database.exists():
                        original_queue_database.replace(queue / DATABASE)
            empty_queue = work / "empty-db-intake"
            empty_queue.mkdir(mode=0o700)
            (empty_queue / DATABASE).touch(mode=0o600)
            initialized = intake(follow_up, destination=empty_queue.relative_to(ROOT).as_posix())
            require(initialized["source_message"] == follow_up["message_id"] and not initialized["replayed"],
                    "Manual intake could not initialize its original empty database")
            incoming.remove(follow_up)
            incoming.remove(good)
            pages.clear()
            accepted_store = (queue / DATABASE).read_bytes()
            replay = intake(good)
            require(replay == {**accepted, "replayed": True} and not pages
                    and (queue / DATABASE).read_bytes() == accepted_store,
                    "Retry after acknowledgement rescanned the inbox or changed the accepted request")
            require("allowlist" in intake(good, expected=2, allowed_role=outsider),
                    "An acknowledged request bypassed the current allowlist")
            require("different verified mailbox source" in intake(
                good, expected=2, pinned=alternate_binding, saved_alias=alternate_alias),
                "A second coordinator overwrote an accepted message's provenance")
            state_file.write_text(saved_state(origin, recipient, coordinator_tenant=f"ten_{uuid4()}"), encoding="utf-8")
            require("different verified mailbox source" in intake(good, expected=2),
                    "A changed tenant under the same binding overwrote the accepted mailbox source")
            state_file.write_text(original, encoding="utf-8")
            require(not pages, "A refused replay rescanned the waiting inbox")
            incoming.append(good)
            expected_source = [(good["message_id"], binding, recipient, tenant)]
            source_query = "SELECT message_id, mailbox_binding, coordinator_role, tenant_id FROM mailbox_requests"
            with queue_database(relative_queue, change=False) as db:
                retained = status(db, None, accepted["request"]["submitted_at"])
                source = db.execute(source_query).fetchall()
            require(retained == {"holder": None, "holders": [], "queue": [accepted["request"]]},
                    "Intake granted work or changed the number of queued requests")
            require([tuple(row) for row in source] == expected_source,
                    "Durable replay or conflicting intake changed the accepted mailbox source")

            request_id = accepted["request"]["request_id"]
            grant_id = str(uuid4())
            now = accepted["request"]["submitted_at"]
            with closing(sqlite3.connect(legacy / DATABASE)) as db, db:
                db.execute(TABLE)
                db.execute(f"CREATE UNIQUE INDEX one_held_grant ON requests((1)) WHERE {HELD}")
                db.execute("PRAGMA user_version = 1")
                db.execute("""
                    INSERT INTO requests (request_id, role, duration_seconds, peak_bytes, earliest_at, pausable,
                                          submitted_at, grant_id, granted_at, expected_end, admission)
                    VALUES (?, ?, ?, ?, 0, 1, ?, ?, ?, ?, '{}')
                """, (request_id, allowed, terms["duration_seconds"], terms["peak_bytes"], now,
                      grant_id, now, now + terms["duration_seconds"]))
            relative_legacy = legacy.relative_to(ROOT).as_posix()
            with queue_database(relative_legacy, change=False) as db:
                before_upgrade = status(db, None, now)
                require(db.execute("PRAGMA user_version").fetchone()[0] == 1,
                        "Read-only status migrated the older coordinator queue")
            backfill = intake(good, destination=relative_legacy)
            with queue_database(relative_legacy, change=False) as db:
                version = db.execute("PRAGMA user_version").fetchone()[0]
                upgraded = status(db, None, now)
                source = db.execute(source_query).fetchall()
            require(backfill["replayed"] and version == SCHEMA_VERSION and upgraded == before_upgrade
                    and upgraded["holder"]["grant_id"] == grant_id
                    and [tuple(row) for row in source] == expected_source,
                    "Migration or sourced replay changed the existing holder")

            prior_grant = str(uuid4())
            with closing(sqlite3.connect(previous / DATABASE)) as db, db:
                db.execute(TABLE)
                db.execute(f"CREATE UNIQUE INDEX one_held_grant ON requests((1)) WHERE {HELD}")
                db.execute(MAILBOX_REQUESTS)
                db.execute("PRAGMA user_version = 2")
                db.execute("""
                    INSERT INTO requests (request_id, role, duration_seconds, peak_bytes, earliest_at, pausable,
                                          submitted_at, grant_id, granted_at, expected_end, admission)
                    VALUES (?, ?, ?, ?, 0, 1, ?, ?, ?, ?, '{}')
                """, (request_id, allowed, terms["duration_seconds"], terms["peak_bytes"],
                      now - 240, prior_grant, now - 240, now - 60))
                db.execute("INSERT INTO mailbox_requests VALUES (?, ?, ?, ?, ?)", (request_id, *expected_source[0]))
            relative_previous = previous.relative_to(ROOT).as_posix()
            with queue_database(relative_previous, change=False) as db:
                previous_status = status(db, None, now)
                require(db.execute("PRAGMA user_version").fetchone()[0] == 2,
                        "Read-only status migrated the version-two database")
            require("overdue" in deliver(prior_grant, expected=2, destination=relative_previous) and not notices,
                    "An expired grant reached the mailbox service")
            with queue_database(relative_previous, change=True) as db:
                require(db.execute("PRAGMA user_version").fetchone()[0] == SCHEMA_VERSION
                        and status(db, None, now) == previous_status
                        and [tuple(row) for row in db.execute(source_query)] == expected_source,
                        "Delivery schema migration changed the recorded holder or mailbox provenance")

            memory = Memory(16 * 1024**3, 12 * 1024**3, "fixture")
            with queue_database(relative_queue, change=True) as db:
                allocation = grant(db, 86, now, lambda: memory, lambda: now)["request"]
            grant_id = allocation["grant_id"]

            def report(action, sender=allowed, parent=receipt["message_id"], revision=grant_id):
                reply = message(sender, {"type": REPORT_TYPE, "grant_id": revision, "action": action},
                                kind="reply", reply_to=parent)
                incoming.append(reply)
                return reply

            first_start = report("start")
            require("settled grant notice" in apply_report(first_start, expected=2),
                    "An unconfirmed grant notice admitted an actual start")
            require("no longer current" in deliver(str(uuid4()), expected=2)
                    and "outside" in deliver(grant_id, expected=2, allowed_role=outsider)
                    and "no verified source" in deliver(grant_id, expected=2, pinned=alternate_binding,
                                                        saved_alias=alternate_alias) and not notices,
                    "A mismatched grant, holder or coordinator reached the mailbox service")
            require("unconfirmed" in deliver(grant_id, expected=2) and len(notices) == 1,
                    "A lost server response was incorrectly settled")
            accepted_notice = deliver(grant_id)
            require(len(notices) == 2 and notices[0] == notices[1]
                    and notices[0]["idempotency_key"] == f"host-grant-v1-{grant_id}"
                    and notices[0]["recipient_role"] == allowed and notices[0]["kind"] == "other"
                    and json.loads(notices[0]["body"]) == {
                        "type": GRANT_TYPE, "source_message": good["message_id"], "request_id": request_id,
                        "grant_id": grant_id, "granted_at": now, "expected_end": allocation["expected_end"],
                    }
                    and accepted_notice == {"grant_id": grant_id, "source_message": good["message_id"],
                                            "notice_message": receipt["message_id"], "replayed": True},
                    "Retry altered the outbound grant authority, revision, or receipt")
            require(deliver(grant_id) == accepted_notice and len(notices) == 2,
                    "Delivery replay failed to use the settled receipt")

            restore_single_grant_schema(queue / DATABASE, 3)
            first_release = report("release")
            mismatched_sender = report("start", sender=outsider)
            mismatched_parent = report("start", parent=ordinary["message_id"])
            mismatched_grant = report("release", revision=str(uuid4()))
            require("actual start" in apply_report(first_release, expected=2)
                    and "settled grant notice" in apply_report(mismatched_sender, expected=2)
                    and "settled grant notice" in apply_report(mismatched_parent, expected=2)
                    and "current host grant" in apply_report(mismatched_grant, expected=2)
                    and "no verified source" in apply_report(first_start, expected=2, pinned=alternate_binding,
                                                             saved_alias=alternate_alias),
                    "An out-of-order or mismatched report acted on the holder")
            ordinary_deadline = allocation["expected_end"]
            queue_contents = (queue / DATABASE).read_bytes()
            replacement_queue_database.write_bytes(queue_contents)
            rotate_queue_database.set()
            try:
                replaced = apply_report(first_start, expected=2, observed_at=ordinary_deadline)
                require("pinned host coordinator store changed" in replaced
                        and original_queue_database.read_bytes() == queue_contents
                        and (queue / DATABASE).read_bytes() == queue_contents,
                        "A holder reply changed a copied queue or its original")
            finally:
                rotate_queue_database.clear()
                if original_queue_database.exists():
                    original_queue_database.replace(queue / DATABASE)
            started = apply_report(first_start, observed_at=ordinary_deadline)
            require(started["action"] == "start" and started["report_message"] == first_start["message_id"]
                    and started["request"]["started_at"] == ordinary_deadline and not started["replayed"]
                    and started["request"]["state"] == "overdue" and started["request"]["start_observed_after_window"],
                    "The actual late start did not persist across report schema migration")
            repeated_start = report("start")
            require("different mailbox report" in apply_report(repeated_start, expected=2),
                    "A second start report replaced the original")
            incoming.remove(first_start)
            pages.clear()
            require(apply_report(first_start, observed_at=ordinary_deadline + 1) == {**started, "replayed": True}
                    and not pages,
                    "A replay of the retained start still needed the waiting inbox")
            with queue_database(relative_queue, change=True) as db:
                require(db.execute("PRAGMA user_version").fetchone()[0] == SCHEMA_VERSION,
                        "Applying a holder report did not upgrade the prior schema")
            released = apply_report(first_release, observed_at=ordinary_deadline + 2)
            require(released["action"] == "release" and released["report_message"] == first_release["message_id"]
                    and released["request"]["state"] == "released" and not released["replayed"]
                    and released["request"]["start_observed_after_window"],
                    "The exact holder reply did not release its grant with the late observation intact")
            incoming.remove(first_release)
            restore_single_grant_schema(queue / DATABASE, 4)
            later = message(allowed, {**terms, "shared": True})
            incoming.append(later)
            appended = intake(later)["request"]
            require(appended["shared"], "Mailbox intake discarded the request's explicit sharing mode")
            with queue_database(relative_queue, change=True) as db:
                new_holder = grant(db, 86, appended["submitted_at"], lambda: memory,
                                   lambda: appended["submitted_at"])["request"]
                # The queue probe verifies admission. This fixture checks the notice's managed terms.
                new_holder["admission"]["managed_overlap"] = {
                    "protected_request_id": str(uuid4()), "finish_before": new_holder["expected_end"] + 1,
                    "release_grant_ids": [grant_id],
                }
                db.execute("UPDATE requests SET admission = ? WHERE grant_id = ?",
                           (json.dumps(new_holder["admission"]), new_holder["grant_id"]))
            shared_notice = deliver(new_holder["grant_id"])
            require(shared_notice["notice_message"] == shared_receipt["message_id"] and not shared_notice["replayed"]
                    and json.loads(notices[2]["body"])["shared"] is True
                    and json.loads(notices[2]["body"])["trusted_launcher_required"] is True,
                    "The authenticated grant notice lost its sharing or trusted launcher terms")
            pages.clear()
            require(apply_report(first_release) == {**released, "replayed": True} and not pages,
                    "A retained release could not replay after acknowledgement and a later grant")
            require("current host grant" in apply_report(report("release"), expected=2),
                    "A new reply for a released grant changed lifecycle state")
            with queue_database(relative_queue, change=False) as db:
                snapshot = status(db, None, appended["submitted_at"])
            require(snapshot["holder"] == new_holder, "A stale report changed the newer holder")
            require("no longer current" in deliver(grant_id, expected=2) and len(notices) == 3,
                    "A released grant reached the mailbox service")

            late_id = new_holder["grant_id"]
            late_at = new_holder["expected_end"]
            notice_id = shared_notice["notice_message"]
            delayed = report("start", parent=notice_id, revision=late_id)
            require("Only the trusted launcher can record the first start"
                    in apply_report(delayed, observed_at=late_at, expected=2),
                    "An authenticated holder reply bypassed custody for a bounded-overlap grant")
            incoming.remove(delayed)
            with queue_database(relative_queue, change=True) as db:
                require(status(db, new_holder["request_id"], late_at)["request"]["started_at"] is None,
                        "A refused start modified the bounded grant")
                change_grant(db, "release", late_id, late_at + 1)
            manual = SimpleNamespace(request_id=str(uuid4()), role=allowed, duration_seconds=180,
                                     peak_bytes=536870912, earliest=0, pausable=True, shared=False)
            with queue_database(relative_queue, change=True) as db:
                submit(db, manual, int(time()))
            pages.clear()
            accept_during_read.set()
            concurrent = intake(racing)
            require(concurrent["source_message"] == racing["message_id"] and concurrent["replayed"]
                    and concurrent["request"]["role"] == allowed and pages == [None, "second"],
                    "A committed intake was lost when acknowledgement raced the inbox read")
            schedule_now = int(time())

            def schedule(*options, expected=0):
                return invoke("--schedule-once", *options, observed_at=schedule_now, expected=expected)

            def pressure(observed_at, *, level=1, destination=relative_queue):
                with queue_database(destination, change=True, create=True) as db:
                    clock = lambda: observed_at
                    memory = sample_host_memory(
                        lambda: Memory(16 * 1024**3, 8 * 1024**3, "scheduler fixture", pressure_level=level),
                        observed_at, clock)
                    record_pressure(db, describe_pressure(db, 82, observed_at, memory), observed_at,
                                    lambda: "scheduler fixture boot", lambda: observed_at * 10**9, clock)

            require(schedule()["reason"] == "monitor_missing", "Scheduling ran before pressure monitoring")
            pressure(schedule_now - PRESSURE_MAX_GAP_SECONDS - 1)
            require(schedule()["reason"] == "monitor_stale", "Scheduling trusted a stale pressure observation")
            pressure(schedule_now, level=2)
            require(schedule()["reason"] == "monitor_unsafe", "Scheduling ignored native memory pressure")
            pressure(schedule_now)
            require(schedule()["decision"] == "queue_scope_hold" and len(notices) == 3,
                    "Scheduling sent a grant past an unattributed queue head")
            with queue_database(relative_queue, change=True) as db:
                snapshot = status(db, None, schedule_now)
                require(snapshot["holders"] == [] and len(snapshot["queue"]) == 2,
                        "A refused service pass changed the held grants or waiting queue")
                cancel(db, manual.request_id, schedule_now)
            require("unconfirmed" in schedule(expected=2) and len(notices) == 4,
                    "The first scheduled delivery did not expose unconfirmed transport")
            with queue_database(relative_queue, change=False) as db:
                booked = status(db, None, schedule_now)
                require(len(booked["holders"]) == 1 and not booked["queue"], "The grant was lost on send failure")
                reserved = booked["holder"]
                source = db.execute("SELECT * FROM mailbox_requests WHERE request_id = ?",
                                    (reserved["request_id"],)).fetchone()
                require(source["message_id"] == racing["message_id"] and source["notice_message_id"] is None
                        and reserved["admission"]["max_used_percent"] == 82,
                        "The retained reservation failed to preserve the monitored cap or exact source")
            retried = schedule()
            require(retried["decision"] == "retry_notice" and retried["request"] == reserved
                    and retried["notice"]["notice_message"] == scheduled_receipt["message_id"]
                    and len(notices) == 5 and notices[3] == notices[4]
                    and notices[3]["idempotency_key"] == f"host-grant-v1-{reserved['grant_id']}",
                    "The scheduled retry did not reuse the exact held grant and notice")
            require(schedule()["decision"] == "held" and len(notices) == 5,
                    "A subsequent pass repeated an accepted scheduled notice")

            waiting = message(allowed, terms)
            lifecycle = {"type": REPORT_TYPE, "grant_id": reserved["grant_id"]}
            notice_id = scheduled_receipt["message_id"]
            early_release = message(allowed, {**lifecycle, "action": "release"}, kind="reply", reply_to=notice_id)
            wrong_holder = message(outsider, {**lifecycle, "action": "start"}, kind="reply", reply_to=notice_id)
            active_start = message(allowed, {**lifecycle, "action": "start"}, kind="reply", reply_to=notice_id)
            incoming[:] = [forged, waiting, early_release, wrong_holder, active_start]
            ack_fail_once.add(waiting["message_id"])

            def batch(after=None, *, expected=0):
                continuation = [] if after is None else ["--after", after]
                return invoke("--intake-once", *continuation, observed_at=schedule_now, expected=expected)

            first = batch()
            require(first == {"accepted": [], "rejected": [], "ignored": 1, "next": "second", "page_complete": True}
                    and not acknowledgements, "An unrelated page was consumed or had no continuation")
            rebind.set()
            require("changed during coordinator inbox pass" in batch(first["next"], expected=2)
                    and not acknowledgements, "A rebound inbox processed or acknowledged messages")
            state_file.write_text(original, encoding="utf-8")
            processed = batch(first["next"])
            require(processed["accepted"] == [
                        {"message_id": waiting["message_id"], "acknowledged": False, "replayed": False},
                        {"message_id": active_start["message_id"], "acknowledged": True, "replayed": False},
                    ] and processed["next"] is None and processed["page_complete"]
                    and {entry["message_id"] for entry in processed["rejected"]}
                    == {row["message_id"] for row in (forged, early_release, wrong_holder)},
                    "The automatic pass lost a request, consumed a refusal, or applied release before start")
            require(acknowledgements == [(waiting["message_id"], True), (active_start["message_id"], True)],
                    "Automatic acknowledgement preceded its committed request or start")

            retried = batch(batch()["next"])
            require(retried["accepted"] == [
                        {"message_id": waiting["message_id"], "acknowledged": True, "replayed": True},
                        {"message_id": early_release["message_id"], "acknowledged": True, "replayed": False},
                    ] and acknowledgements[-2:] == [(waiting["message_id"], True), (early_release["message_id"], True)]
                    and incoming == [forged, wrong_holder], "A retry did not settle the earlier ACK and linked release")
            with queue_database(relative_queue, change=True) as db:
                waiting_id = request_terms(waiting, waiting["message_id"], {allowed}).request_id
                booked = status(db, None, schedule_now)
                require(not booked["holders"] and [row["request_id"] for row in booked["queue"]] == [waiting_id],
                        "A replay duplicated the request or the exact release left its grant active")
                cancel(db, waiting_id, schedule_now)

            next_request = message(allowed, terms)
            incoming.append(next_request)
            intake(next_request, observed_at=schedule_now)
            require("unconfirmed" in schedule(expected=2) and len(notices) == 6,
                    "The expiry control did not retain an uncertain grant")
            schedule_now += terms["duration_seconds"]
            pressure(schedule_now)
            expired = schedule()
            require(expired["reason"] == "notice_expired_unconfirmed"
                    and expired["request"]["state"] == "overdue" and len(notices) == 6
                    and json.loads(notices[5]["body"])["grant_id"] == expired["request"]["grant_id"],
                    "An expired uncertain grant was resent or lost its exact recovery identity")

            dispatch_queue = work / "dispatch"
            dispatch_queue.mkdir(mode=0o700)
            ack_queue = dispatch_queue.relative_to(ROOT).as_posix()
            pressure(schedule_now, destination=ack_queue)
            dispatched = message(allowed, terms)
            incoming[:] = [dispatched]
            dispatching.set()
            inbox_outage.set()

            @contextmanager
            def watch(report_path, observed_at=schedule_now, additional_roles=(), extra_options=()):
                options = arguments("--watch", "--state-dir", ack_queue, observed_at=observed_at,
                                    additional_roles=additional_roles)
                with report_path.open("w", encoding="utf-8") as output:
                    child = subprocess.Popen([*options, *extra_options], cwd=ROOT, env=env, stdout=output, stderr=output)
                    try:
                        yield
                    finally:
                        if child.poll() is None:
                            child.terminate()
                            try:
                                child.wait(timeout=8)
                            except subprocess.TimeoutExpired:
                                child.kill()
                                child.wait(timeout=5)
                        require(child.returncode == 0, "Coordinator dispatcher did not stop cleanly")

            def report(path, condition):
                def matching():
                    complete, _, _ = path.read_text(encoding="utf-8").rpartition("\n")
                    for line in complete.splitlines():
                        row = json.loads(line)
                        if condition(row):
                            return row
                    return None

                return wait_for(matching, "the coordinator dispatcher status", timeout=15)

            def unconfirmed_notice(row):
                scheduling = row["scheduling"]
                grant_id = scheduling.get("unconfirmed_notice_grant")
                return (scheduling["decision"] == "notice_unconfirmed"
                        and grant_id is not None and grant_id == scheduling.get("grant_id"))

            first_report = work / "dispatcher-first.log"
            with watch(first_report):
                held = report(first_report, lambda row: row["scheduling"].get("reason") == "inbox_unavailable")
                require(held["state_dir"] == ack_queue and len(notices) == 6,
                        "A mailbox outage did not keep scheduling held")
                conflict = invoke("--watch", "--state-dir", ack_queue, observed_at=schedule_now, expected=2)
                require("mailbox dispatcher already owns" in conflict, "Two dispatchers owned the same queue")
                inbox_outage.clear()
                granted = report(first_report, lambda row: row["scheduling"]["decision"] == "granted")
                live = granted["scheduling"]
                require(live["notice_message"] == dispatch_receipt["message_id"]
                        and acknowledgements[-1] == (dispatched["message_id"], True) and len(notices) == 7
                        and json.loads(notices[6]["body"])["trusted_launcher_required"] is True,
                        "Recurring intake and scheduling did not settle one exact request and notice")

            restarted_report = work / "dispatcher-restarted.log"
            wake_registry = work / "dispatcher-owners"
            wake_registry.mkdir(mode=0o700)
            registry = wake_registry.relative_to(ROOT).as_posix()
            wake_binding = sha256(json.dumps([origin, allowed], separators=(",", ":")).encode()).hexdigest()
            wake_owner = {"scope": sha256(b"dispatcher wake fixture").hexdigest(),
                          "worktree": "fixture-peer-worktree", "state_directory": ".mailbox/cli"}
            wake = {"state": "observed", "managed": True, "owned": True, "stream": "ready",
                    "pi_wake": {"state": "inactive", "hold_reason": "paused", "last_attempt_status": "waiting_for_mail"}}
            observed_wake = {"type": "reasonbraid.mailbox.wake-observation.v1", "binding": wake_binding,
                             "role_id": allowed, "tenant_id": tenant, "origin": origin, "owner_scope": wake_owner["scope"],
                             "boot_session": "scheduler fixture boot", "observed_tick": schedule_now * 10**9,
                             "wake": {**wake, "native_session": "private-fixture-session"}}

            def publish_registry_wake(**overrides):
                with (open_ownership_store(registry, identify_volume=False) as store,
                      hold_mailbox_claim(store, wake_binding, wake_owner) as owner):
                    publish_owned_wake(store, owner, {**observed_wake, **overrides})

            def reported_wake(frame):
                grants = frame.get("grant_wake_observations", {}).get("grants", ())
                return grants[0]["wake"] if grants else {}

            publish_registry_wake()
            with watch(restarted_report, extra_options=("--ownership-state-dir", registry)):
                held = report(restarted_report, lambda row: row["scheduling"]["decision"] == "held")
                require(held["scheduling"]["grant_id"] == live["grant_id"] and len(notices) == 7,
                        "A resumed dispatcher duplicated or replaced the current grant")
                evidence = held["grant_wake_observations"]
                require(evidence["state"] == "observed" and len(evidence["grants"]) == 1
                        and evidence["grants"][0]["grant_id"] == live["grant_id"]
                        and evidence["grants"][0]["delivery"] == {"state": "confirmed", "notice_message": live["notice_message"]}
                        and reported_wake(held) == wake,
                        "Registry observation lost the exact grant and receipt or exposed raw session data")
                publish_registry_wake(observed_tick=(schedule_now - 46) * 10**9)
                report(restarted_report, lambda row: reported_wake(row) == {"state": "unavailable", "reason": "stale"})
                publish_registry_wake(boot_session="earlier fixture boot")
                report(restarted_report, lambda row: reported_wake(row) == {"state": "unavailable", "reason": "boot_changed"})
                publish_registry_wake()
                with (open_ownership_store(registry, identify_volume=False) as store,
                      locked_owner_record(store, wake_binding) as (owner, replace)):
                    replace(owner)
                report(restarted_report, lambda row: reported_wake(row) == {"state": "unavailable", "reason": "owner_changed"})

                # Replace only the named fixture database while the dispatcher still pins the original.
                copy = work / "dispatcher-copy.sqlite3"
                with closing(sqlite3.connect(dispatch_queue / DATABASE)) as original, closing(sqlite3.connect(copy)) as new:
                    original.backup(new)
                copy.chmod(0o600)
                (dispatch_queue / DATABASE).replace(work / "dispatcher-original.sqlite3")
                copy.replace(dispatch_queue / DATABASE)
                refused = report(restarted_report,
                                 lambda row: "store changed" in row["scheduling"].get("error", ""))
                require(refused["scheduling"]["reason"] == "scheduling_error" and len(notices) == 7,
                        "A running dispatcher accepted a replacement queue")
            health = invoke("--status", destination=ack_queue, observed_at=schedule_now)
            stale = invoke("--status", destination=ack_queue, observed_at=schedule_now + 46)
            require(not health["writer_active"] and health["fresh"] and not stale["fresh"]
                    and health["observation"] == stale["observation"]
                    and health["observation"]["scheduling"]["reason"] == "scheduling_error",
                    "The saved dispatcher status lost its exact error or freshness boundary")

            expiry_queue = work / "dispatch-expiry"
            expiry_queue.mkdir(mode=0o700)
            ack_queue = expiry_queue.relative_to(ROOT).as_posix()
            pressure(schedule_now, destination=ack_queue)
            unused = message(allowed, terms)
            incoming[:] = [unused]
            notice_outage.set()
            before_attempt = len(notices)
            expiry_log = work / "dispatcher-expiry.log"
            with watch(expiry_log):
                uncertain = report(expiry_log, unconfirmed_notice)
            notice_outage.clear()
            with queue_database(ack_queue, change=False) as db:
                booked = status(db, None, schedule_now)
                unused_grant = booked["holder"]
            require(len(booked["holders"]) == 1 and unused_grant["admission"]["trusted_launcher_required"]
                    and uncertain["scheduling"]["unconfirmed_notice_grant"] == unused_grant["grant_id"]
                    and before_attempt < len(notices)
                    and all(entry["idempotency_key"] == f"host-grant-v1-{unused_grant['grant_id']}"
                            for entry in notices[before_attempt:]),
                    "Uncertain delivery did not retain the exact managed grant")
            unused_id = unused_grant["grant_id"]
            coordinator = [sys.executable, "-B", "deploy/coordinate_host.py", "--state-dir", ack_queue]
            external_gate = subprocess.run([*coordinator, "check-start", unused_id], cwd=ROOT, env=env,
                                           capture_output=True, text=True, timeout=10, check=True)
            manual_start = subprocess.run([*coordinator, "start", unused_id], cwd=ROOT, env=env,
                                          capture_output=True, text=True, timeout=10)
            require(json.loads(external_gate.stdout)["reason"] == "trusted_launcher_required"
                    and manual_start.returncode == 2 and "trusted launcher" in manual_start.stderr,
                    "An unclaimed automatic grant could start outside native custody")

            next_waiting = message(allowed, terms)
            incoming.append(next_waiting)
            expiry = unused_grant["expected_end"]
            next_accepted = intake(next_waiting, observed_at=expiry, destination=ack_queue)["request"]
            pressure(expiry, destination=ack_queue)
            claim = str(uuid4())
            with queue_database(ack_queue, change=True) as db:
                db.execute("INSERT INTO managed_launch (grant_id, claim_id, claimed_at) VALUES (?, ?, ?)",
                           (unused_id, claim, schedule_now))
            before_expiry = len(notices)
            retained = invoke("--schedule-once", observed_at=expiry, destination=ack_queue)
            require(retained["reason"] == "notice_expired_unconfirmed"
                    and retained["request"]["grant_id"] == unused_id and len(notices) == before_expiry,
                    "The expiry pass reclaimed a reservation with an unresolved launch claim")
            with queue_database(ack_queue, change=True) as db:
                clear_claim(db, unused_id, claim)
            pressure(expiry - PRESSURE_MAX_GAP_SECONDS - 1, destination=ack_queue)
            reclaimed = invoke("--schedule-once", observed_at=expiry, destination=ack_queue)
            require(reclaimed["decision"] == "released_expired" and reclaimed["reason"] == "verified_unstarted"
                    and reclaimed["request"]["grant_id"] == unused_id and reclaimed["request"]["state"] == "released"
                    and reclaimed["request"]["started_at"] is None and len(notices) == before_expiry,
                    "The verified unstarted reservation was not reclaimed or a stale notice was sent")
            require(invoke("--schedule-once", observed_at=expiry, destination=ack_queue)["reason"] == "monitor_stale"
                    and len(notices) == before_expiry, "Expiry reconciliation weakened the new-grant pressure gate")
            pressure(expiry, destination=ack_queue)
            followup_log = work / "dispatcher-after-expiry.log"
            dispatch_receipt = {**dispatch_receipt, "message_id": f"msg_{uuid4().hex}"}
            with watch(followup_log, observed_at=expiry):
                followup = report(followup_log, lambda row: row["scheduling"]["decision"] == "granted")
                require(followup["scheduling"]["request_id"] == next_accepted["request_id"]
                        and followup["scheduling"]["grant_id"] != unused_id and len(notices) == before_expiry + 1,
                        "The verified release did not advance to the next eligible request")

            departure_queue = work / "dispatch-departure"
            departure_queue.mkdir(mode=0o700)
            ack_queue = departure_queue.relative_to(ROOT).as_posix()
            pressure(schedule_now, destination=ack_queue)
            incoming[:] = [message(allowed, terms)]
            notice_outage.set()
            departure_log = work / "dispatcher-departure.log"
            with watch(departure_log):
                report(departure_log, unconfirmed_notice)
            notice_outage.clear()
            before_departure = len(notices)

            sleep = [sys.executable, "-B", "-c", "import time; time.sleep(20)"]
            with (subprocess.Popen(sleep, cwd=ROOT, env=env, start_new_session=True) as launcher,
                  subprocess.Popen(sleep, cwd=ROOT, env=env, start_new_session=True) as workload):
                try:
                    claim = str(uuid4())
                    with (pin_queue_identity() as (verify, store_scope),
                          queue_database(ack_queue, change=True, check_identity=verify) as db):
                        running = status(db, None, schedule_now)["holder"]
                        departure_id = running["grant_id"]
                        db.execute("INSERT INTO managed_launch (grant_id, claim_id, claimed_at, observed_pid) "
                                   "VALUES (?, ?, ?, ?)", (departure_id, claim, schedule_now, workload.pid))
                        db.execute("INSERT INTO launch_recovery (grant_id, claim_id, boot_session, store_scope, launcher_pid) "
                                   "VALUES (?, ?, ?, ?, ?)",
                                   (departure_id, claim, "scheduler fixture boot", store_scope(), launcher.pid))
                        change_grant(db, "start", departure_id, schedule_now, claim_id=claim)
                    departure_at = running["expected_end"]
                    pressure(departure_at, destination=ack_queue)

                    def check_departure():
                        return invoke("--schedule-once", destination=ack_queue, observed_at=departure_at)

                    held = check_departure()
                    require(held["reason"] == "notice_expired_unconfirmed"
                            and held["recovery_reason"] == "launcher_pid_present"
                            and held["request"]["grant_id"] == departure_id,
                            "An expired notice displaced the living launcher")
                    launcher.terminate()
                    launcher.wait(timeout=5)
                    held = check_departure()
                    require(held["recovery_reason"] == "workload_group_present" and len(notices) == before_departure,
                            "The dispatcher reclaimed an expired grant with an active detached workload")
                    workload.terminate()
                    workload.wait(timeout=5)
                    pressure(departure_at - PRESSURE_MAX_GAP_SECONDS - 1, destination=ack_queue)
                    recovered = check_departure()
                    evidence = {"launcher_pid": launcher.pid, "workload_pgid": workload.pid,
                                "recovered_at": departure_at, "exit_code": None}
                    require(recovered["decision"] == "released_expired" and recovered["reason"] == "verified_departure"
                            and recovered["request"]["state"] == "released"
                            and recovered["request"]["grant_id"] == departure_id and recovered["recovery"] == evidence
                            and len(notices) == before_departure,
                            "Verified departure did not settle the exact expired grant without a stale notice")
                    with queue_database(ack_queue, change=False) as db:
                        settled = status(db, running["request_id"], departure_at)
                        require(settled["launch_recovery"] == evidence and "managed_launch" not in settled,
                                "The dispatcher did not retain the verified departure and release")
                finally:
                    for child in (workload, launcher):
                        if child.poll() is None:
                            child.terminate()
                            child.wait(timeout=5)

            with closing(sqlite3.connect(departure_queue / DATABASE)) as db, db:
                db.execute("DROP TABLE grant_check_ins")
                db.execute("ALTER TABLE launch_recovery DROP COLUMN exit_code")
                db.execute(f"PRAGMA user_version = {LAUNCH_RECOVERY_SCHEMA_VERSION}")
            with queue_database(ack_queue, change=False) as db:
                prior = status(db, running["request_id"], departure_at)
                require(db.execute("PRAGMA user_version").fetchone()[0] == LAUNCH_RECOVERY_SCHEMA_VERSION
                        and prior["launch_recovery"] == evidence, "Reading old departure evidence changed its format")
            invoke("--schedule-once", destination=ack_queue, observed_at=departure_at)
            with queue_database(ack_queue, change=False) as db:
                require(db.execute("PRAGMA user_version").fetchone()[0] == SCHEMA_VERSION
                        and status(db, running["request_id"], departure_at) == prior,
                        "The queue upgrade lost a detached departure or its unknown exit code")

            completed_queue = work / "dispatch-completion"
            completed_queue.mkdir(mode=0o700)
            ack_queue = completed_queue.relative_to(ROOT).as_posix()
            pressure(schedule_now, destination=ack_queue)
            incoming[:] = [message(allowed, terms)]
            notice_outage.set()
            completion_log = work / "dispatcher-completion.log"
            with watch(completion_log):
                report(completion_log, unconfirmed_notice)
            notice_outage.clear()
            with queue_database(ack_queue, change=False) as db:
                completed_grant = status(db, None, schedule_now)["holder"]
            notice_count = len(notices)
            completed_id = completed_grant["grant_id"]
            completed = subprocess.run([sys.executable, "-B", "-c", WORKLOAD_RUNNER, str(schedule_now),
                                        "--state-dir", ack_queue, completed_id, "--", "/bin/sh", "-c", "exit 7"],
                                       cwd=ROOT, env=env, capture_output=True, text=True, timeout=15)
            require(completed.returncode == 7, completed.stderr or completed.stdout)
            outcome = json.loads(completed.stdout)
            completion = outcome.get("departure")
            require(outcome["decision"] == "completed" and outcome["exit_code"] == 7
                    and completion is not None and completion["exit_code"] == 7
                    and completion["launcher_pid"] > 0 and completion["workload_pgid"] > 0,
                    "The launcher did not retain the verified group departure and exact exit code")
            with queue_database(ack_queue, change=False) as db:
                booked = status(db, completed_grant["request_id"], schedule_now)
                require(booked["request"]["state"] == "started" and booked["launch_recovery"] == completion
                        and "managed_launch" not in booked, "Normal completion changed the exact release authority")
            next_after_completion = message(allowed, terms)
            incoming.append(next_after_completion)
            queued_after_completion = intake(next_after_completion, observed_at=schedule_now,
                                             destination=ack_queue)["request"]
            settled = invoke("--schedule-once", destination=ack_queue, observed_at=schedule_now)
            require(settled["decision"] == "released_completed" and settled["reason"] == "verified_completion"
                    and settled["request"]["grant_id"] == completed_id and settled["recovery"] == completion
                    and len(notices) == notice_count,
                    f"Verified completion retained the reservation or sent another notice ({settled['decision']})")
            next_grant = invoke("--schedule-once", destination=ack_queue, observed_at=schedule_now)
            require(next_grant["decision"] == "granted"
                    and next_grant["request"]["request_id"] == queued_after_completion["request_id"]
                    and next_grant["request"]["grant_id"] != completed_id and len(notices) == notice_count + 1,
                    "The next eligible request did not use the reclaimed capacity before expiry")

            handoff_queue = work / "exclusive-handoff"
            handoff_queue.mkdir(mode=0o700)
            ack_queue = handoff_queue.relative_to(ROOT).as_posix()
            handoff_receipts = {}
            first_role, second_role = (f"rol_{uuid4()}" for _ in range(2))
            roles = (first_role, second_role)
            initial_request = message(allowed, terms)
            incoming[:] = [initial_request]
            pressure(schedule_now, destination=ack_queue)

            def handoff(*operation, observed_at=schedule_now, expected=0):
                return invoke(*operation, destination=ack_queue, additional_roles=roles,
                              observed_at=observed_at, expected=expected)

            def holder_report(holder, sender, action):
                payload = {"type": REPORT_TYPE, "grant_id": holder["request"]["grant_id"], "action": action}
                reply = message(sender, payload, kind="reply", reply_to=holder["notice"]["notice_message"])
                incoming.append(reply)
                return reply["message_id"]

            handoff(initial_request["message_id"])
            initial = handoff("--schedule-once")
            require(initial["decision"] == "granted" and not initial["request"]["shared"],
                    "The exclusive handoff did not establish its first holder")
            handoff("--apply-report", holder_report(initial, allowed, "start"))
            first_waiting, second_waiting = (message(role, terms) for role in roles)
            informal_offer = message(second_role, {"text": "I can hand the host over to you now."})
            incoming.extend((first_waiting, second_waiting, informal_offer))
            release_time = schedule_now + 1
            refused_offer = handoff(informal_offer["message_id"], observed_at=release_time, expected=2)
            require("Invalid host request type" in refused_offer,
                    "An informal offer from an allowed peer became a coordinator request")
            first = handoff(first_waiting["message_id"], observed_at=release_time)["request"]
            second = handoff(second_waiting["message_id"], observed_at=release_time)["request"]
            original_release = holder_report(initial, allowed, "release")
            require(handoff("--apply-report", original_release, observed_at=release_time)["request"]["state"] == "released",
                    "The original holder did not record its exact release")
            pressure(release_time, destination=ack_queue)
            notices_before_race = len(notices)

            ready = Barrier(4, timeout=8)
            def contend():
                ready.wait()
                return handoff("--schedule-once", observed_at=release_time)

            with ThreadPoolExecutor(max_workers=3) as observers:
                passes = [observers.submit(contend) for _ in range(3)]
                ready.wait()
                results = [attempt.result(timeout=25) for attempt in passes]
            winners = [row for row in results if row["decision"] == "granted"]
            require(len(winners) == 1 and len(notices) == notices_before_race + 1,
                    "Concurrent observers created duplicate allocations or notices")
            successor = winners[0]
            exact = successor["request"]["grant_id"]
            require(successor["request"]["request_id"] == first["request_id"]
                    and all(row["request"]["grant_id"] == exact for row in results)
                    and all(row["decision"] in {"granted", "retry_notice", "held"} for row in results)
                    and notices[-1]["recipient_role"] == first_role,
                    "Observers disagreed about the exact successor or displaced the first eligible request")

            stale_grant = initial["request"]["grant_id"]
            stale_started = (handoff_queue / "stale-work-started").relative_to(ROOT)
            stale_launch = subprocess.run(
                [sys.executable, "-B", "deploy/run_host_grant.py", "--state-dir", ack_queue,
                 stale_grant, "--", "/usr/bin/touch", str(stale_started)],
                cwd=ROOT, env=env, capture_output=True, text=True, timeout=15,
            )
            require(stale_launch.returncode == 0, stale_launch.stderr or stale_launch.stdout)
            stale_result = json.loads(stale_launch.stdout)
            require(stale_result["decision"] == "held"
                    and stale_result["reason"] == "released" and not (ROOT / stale_started).exists(),
                    "The old grant let its workload start while the successor held the queue")

            late = handoff("--apply-report", original_release, observed_at=release_time)
            with queue_database(ack_queue, change=False) as db:
                snapshot = status(db, None, release_time)
            require(late["replayed"] and late["request"]["grant_id"] == initial["request"]["grant_id"]
                    and [row["grant_id"] for row in snapshot["holders"]] == [exact]
                    and [row["request_id"] for row in snapshot["queue"]] == [second["request_id"]],
                    "Replaying the previous release displaced its successor or dropped the waiting peer")
            handoff("--apply-report", holder_report(successor, first_role, "start"), observed_at=release_time)
            handoff("--apply-report", holder_report(successor, first_role, "release"), observed_at=release_time)
            following = handoff("--schedule-once", observed_at=release_time)
            require(following["request"]["request_id"] == second["request_id"] and notices[-1]["recipient_role"] == second_role,
                    "The other peer did not advance after the exact successor released")
            handoff_receipts = None

            overlap_queue = work / "dispatch-overlap"
            overlap_queue.mkdir(mode=0o700)
            ack_queue = overlap_queue.relative_to(ROOT).as_posix()
            handoff_receipts = {}
            second_holder, protected_role, short_role = (f"rol_{uuid4()}" for _ in range(3))
            overlap_roles = (second_holder, protected_role, short_role)
            gib = 1024**3
            shared = {**terms, "shared": True}
            occupying = [message(allowed, {**shared, "peak_bytes": 3 * gib, "duration_seconds": 55}),
                         message(second_holder, {**shared, "peak_bytes": 3 * gib // 2, "duration_seconds": 120})]
            incoming[:] = occupying
            pressure(schedule_now, destination=ack_queue)

            def overlap_pass(*operation):
                return invoke(*operation, destination=ack_queue, additional_roles=overlap_roles, observed_at=schedule_now)

            for entry in occupying:
                overlap_pass(entry["message_id"])
            holders = [overlap_pass("--schedule-once")["request"] for _ in occupying]
            require(all(row["state"] == "granted" and row["shared"] for row in holders),
                    "The overlap fixture did not establish its two original shared holders")

            protected = message(protected_role, {**shared, "peak_bytes": 2 * gib})
            short = message(short_role, {**shared, "peak_bytes": gib // 4, "duration_seconds": 15})
            incoming.extend((protected, short))
            protected_id = overlap_pass(protected["message_id"])["request"]["request_id"]
            short_id = overlap_pass(short["message_id"])["request"]["request_id"]
            waiting = overlap_pass("--schedule-once")
            require(waiting["decision"] == "insufficient_headroom" and waiting["protection"]["request_id"] == protected_id,
                    "The dispatcher fixture did not protect the feasible larger request")
            overlap_log = work / "dispatcher-overlap.log"
            with watch(overlap_log, additional_roles=overlap_roles):
                compatible = report(overlap_log, lambda row: row["scheduling"].get("managed_overlap") is not None)
                bounded = compatible["scheduling"]
                grant_id = bounded["grant_id"]
                require(bounded["decision"] == "granted" and bounded["request_id"] == short_id
                        and bounded["managed_overlap"] == {
                            "protected_request_id": protected_id, "finish_before": holders[0]["expected_end"],
                            "release_grant_ids": [holders[0]["grant_id"]],
                        }
                        and notices[-1]["recipient_role"] == short_role
                        and json.loads(notices[-1]["body"])["trusted_launcher_required"] is True,
                        "The recurring dispatcher lost the protected turn, exact cutoff or launcher requirement")
                with queue_database(ack_queue, change=False) as db:
                    scoped = status(db, short_id, schedule_now)["request"]
                    require(scoped["expected_end"] < bounded["managed_overlap"]["finish_before"]
                            and 100 * scoped["admission"]["projected_used_bytes"] <= 82 * 16 * gib,
                            "The dispatcher backfilled work beyond the protected cutoff or RAM cap")
                ran = subprocess.run([sys.executable, "-B", "-c", WORKLOAD_RUNNER, str(schedule_now),
                                      "--state-dir", ack_queue, grant_id, "--", "/usr/bin/true"],
                                     cwd=ROOT, env=env, capture_output=True, text=True, timeout=15, check=True)
                require(json.loads(ran.stdout)["departure"]["exit_code"] == 0,
                        "The bounded grant could not run through the trusted launcher")
                report(overlap_log, lambda row: row["scheduling"]["decision"] == "released_completed"
                       and row["scheduling"].get("grant_id") == grant_id)
                with queue_database(ack_queue, change=True) as db:
                    observed = status(db, None, schedule_now)
                    require(observed["protection"]["request_id"] == protected_id
                            and {row["grant_id"] for row in observed["holders"]} == {row["grant_id"] for row in holders},
                            "Completing the short workload displaced a held or protected request")
                    change_grant(db, "release", holders[0]["grant_id"], schedule_now)
                report(overlap_log, lambda row: row["scheduling"]["decision"] == "granted"
                       and row["scheduling"].get("request_id") == protected_id)
            handoff_receipts = None

            overdue_queue = work / "dispatch-overdue"
            overdue_queue.mkdir(mode=0o700)
            ack_queue = overdue_queue.relative_to(ROOT).as_posix()
            handoff_receipts = {}
            incoming[:] = [message(allowed, terms)]
            pressure(schedule_now, destination=ack_queue)
            overdue_initial = work / "dispatcher-before-deadline.log"
            with watch(overdue_initial):
                scheduled = report(overdue_initial, lambda row: row["scheduling"]["decision"] == "granted")["scheduling"]
            active_grant = scheduled["grant_id"]
            expected_end = scheduled["expected_end"]
            require(scheduled["grant_state"] == "granted" and expected_end == schedule_now + terms["duration_seconds"],
                    "Dispatch did not publish the exact grant's initial state and deadline")

            finish = overdue_queue / "finish-work"
            wait_for_finish = """
from pathlib import Path
from sys import argv
from time import sleep

finish = Path(argv[1])
for _ in range(900):
    if finish.exists():
        break
    sleep(0.05)
else:
    raise SystemExit(1)
"""
            launch = [sys.executable, "-B", "-c", WORKLOAD_RUNNER, str(schedule_now),
                      "--state-dir", ack_queue, active_grant, "--", sys.executable, "-B", "-c",
                      wait_for_finish, finish.relative_to(ROOT).as_posix()]

            def observed_workload():
                with queue_database(ack_queue, change=False) as db:
                    exact = status(db, scheduled["request_id"], schedule_now)
                return exact.get("managed_launch", {}).get("observed_pid")

            with ThreadPoolExecutor(max_workers=1) as jobs:
                workload = jobs.submit(subprocess.run, launch, cwd=ROOT, env=env, capture_output=True,
                                       text=True, timeout=55, check=True)
                try:
                    workload_pid = wait_for(observed_workload, "the exact trusted fixture workload")
                    waiting = message(allowed, terms)
                    incoming[:] = [waiting]
                    waiting_id = intake(waiting, observed_at=schedule_now, destination=ack_queue)["request"]["request_id"]
                    notice_count = len(notices)
                    # The dispatcher crosses the estimate while the real fixture workload is still running.
                    pressure(expected_end, destination=ack_queue)
                    inbox_outage.set()
                    overdue_restarted = work / "dispatcher-after-deadline.log"
                    with watch(overdue_restarted, observed_at=expected_end):
                        report(overdue_restarted, lambda row: row["scheduling"].get("reason") == "inbox_unavailable")
                        inbox_outage.clear()
                        after = report(overdue_restarted, lambda row: row["scheduling"].get("grant_state") == "overdue")
                        health = invoke("--status", destination=ack_queue, observed_at=expected_end)
                        held = health["observation"]["scheduling"]
                        with queue_database(ack_queue, change=False) as db:
                            saved = status(db, None, expected_end)
                        require(health["fresh"] and health["writer_active"] and held == after["scheduling"]
                                and held["decision"] == "held" and held["grant_id"] == active_grant
                                and held["expected_end"] == expected_end and held["wait"]["forecast"] is None
                                and [row["grant_id"] for row in saved["holders"]] == [active_grant]
                                and [row["request_id"] for row in saved["queue"]] == [waiting_id]
                                and len(notices) == notice_count and os.getpgid(workload_pid) == workload_pid,
                                "The reconnected dispatcher lost the overdue hold or advanced another request")
                        finish.touch()
                        done = json.loads(workload.result(timeout=12).stdout)
                        require(done["grant_id"] == active_grant and done["departure"]["exit_code"] == 0,
                                "The trusted workload did not publish its exact completion")
                        released = report(overdue_restarted,
                                          lambda row: row["scheduling"]["decision"] == "released_expired")["scheduling"]
                        require(released["grant_id"] == active_grant and released["grant_state"] == "released"
                                and released["reason"] == "verified_departure",
                                "The dispatcher released without reporting the exact verified departure")
                        advanced = report(overdue_restarted, lambda row: row["scheduling"]["decision"] == "granted")
                        require(advanced["scheduling"]["request_id"] == waiting_id and len(notices) == notice_count + 1,
                                "Verified departure did not advance the exact queued request")
                finally:
                    inbox_outage.clear()
                    finish.touch()
            handoff_receipts = None

            shared_queue = work / "dispatch-shared-notice"
            shared_queue.mkdir(mode=0o700)
            ack_queue = shared_queue.relative_to(ROOT).as_posix()
            handoff_receipts = {}
            shared_terms = {**terms, "shared": True, "peak_bytes": 2 * gib}
            shared_roles = (first_role, second_role, allowed)
            shared_requests = [message(role, shared_terms) for role in shared_roles]
            incoming[:] = shared_requests
            blocked_id, healthy_id, waiting_id = (
                request_terms(entry, entry["message_id"], shared_roles).request_id for entry in shared_requests
            )
            pressure(schedule_now, destination=ack_queue)
            unavailable_notice_role = first_role
            notices_before_shared = len(notices)
            shared_first_log = work / "dispatcher-shared-notice-outage.log"
            with watch(shared_first_log, additional_roles=roles):
                admitted = report(shared_first_log, lambda row: row["scheduling"]["decision"] == "granted"
                                  and row["scheduling"].get("request_id") == healthy_id)["scheduling"]
                blocked_grant = admitted["unconfirmed_notice_grant"]
                healthy_grant = admitted["grant_id"]
                held = report(shared_first_log, lambda row: row["scheduling"]["decision"] == "insufficient_headroom"
                              and row["scheduling"].get("request_id") == waiting_id)["scheduling"]
                require(held["unconfirmed_notice_grant"] == blocked_grant
                        and held["wait"]["reason"] == "reserved_capacity"
                        and held["capacity"]["admission"]["reserved_peak_bytes"] == 4 * gib,
                        "Unconfirmed delivery did not keep its share of reserved memory")
                with queue_database(ack_queue, change=False) as db:
                    snapshot = status(db, None, schedule_now)
                require([(row["request_id"], row["grant_id"]) for row in snapshot["holders"]]
                        == [(blocked_id, blocked_grant), (healthy_id, healthy_grant)]
                        and [row["request_id"] for row in snapshot["queue"]] == [waiting_id],
                        "The linked dispatcher lost or duplicated a reservation during the delivery outage")

            first_attempts = notices[notices_before_shared:]
            blocked_notice = next(entry for entry in first_attempts if entry["recipient_role"] == first_role)
            require(json.loads(blocked_notice["body"])["grant_id"] == blocked_grant,
                    "The failed send did not carry the original grant")
            shared_messages = {entry["message_id"] for entry in shared_requests}
            require({message_id for message_id, durable in acknowledgements if durable and message_id in shared_messages}
                    == shared_messages, "The linked mailbox did not acknowledge each durably recorded request")
            unavailable_notice_role = None
            shared_restart_log = work / "dispatcher-shared-notice-restart.log"
            with watch(shared_restart_log, additional_roles=roles):
                retried = report(shared_restart_log, lambda row: row["scheduling"]["decision"] == "retry_notice"
                                 and row["scheduling"].get("request_id") == blocked_id)["scheduling"]
                require(retried["grant_id"] == blocked_grant
                        and retried["notice_message"] == handoff_receipts[blocked_notice["idempotency_key"]]["message_id"],
                        "Restart did not confirm delivery against the original grant and notice key")
                ran = subprocess.run([sys.executable, "-B", "-c", WORKLOAD_RUNNER, str(schedule_now),
                                      "--state-dir", ack_queue, healthy_grant, "--", "/usr/bin/true"],
                                     cwd=ROOT, env=env, capture_output=True, text=True, timeout=15, check=True)
                departure = json.loads(ran.stdout)["departure"]
                require(departure["exit_code"] == 0, "The independent peer's workload did not complete")
                released = report(shared_restart_log, lambda row: row["scheduling"]["decision"] == "released_completed"
                                  and row["scheduling"].get("grant_id") == healthy_grant)["scheduling"]
                successor = report(shared_restart_log, lambda row: row["scheduling"]["decision"] == "granted"
                                   and row["scheduling"].get("request_id") == waiting_id)["scheduling"]
                require(released["recovery"] == departure and successor["grant_id"] not in (blocked_grant, healthy_grant),
                        "Verified completion did not advance an independent exact successor")

            shared_attempts = notices[notices_before_shared:]
            require(all(entry == blocked_notice for entry in shared_attempts if entry["recipient_role"] == first_role)
                    and [entry["recipient_role"] for entry in shared_attempts if entry["recipient_role"] != first_role]
                    == [second_role, allowed], "Recovery changed a retry payload or repeated a confirmed notice")
            receipt_ids = (retried["notice_message"], admitted["notice_message"], successor["notice_message"])
            with queue_database(ack_queue, change=False) as db:
                receipts = tuple(db.execute("SELECT notice_message_id FROM mailbox_requests WHERE request_id = ?",
                                            (request_id,)).fetchone()[0]
                                 for request_id in (blocked_id, healthy_id, waiting_id))
                snapshot = status(db, None, schedule_now)
            require(receipts == receipt_ids and len(set(receipts)) == 3 and not snapshot["queue"]
                    and [row["grant_id"] for row in snapshot["holders"]] == [blocked_grant, successor["grant_id"]],
                    "Restart and release did not retain the three exact receipts and two remaining grants")
            handoff_receipts = None

            if native_dispatcher:
                native_queue = work / "native-dispatch"
                native_queue.mkdir(mode=0o700)
                recipient_state = work / "native-recipient-mailbox"
                recipient_state.mkdir(mode=0o700)
                recipient_snapshot = recipient_state / "state.json"
                recipient_snapshot.write_text(saved_state(origin, allowed), encoding="utf-8")
                recipient_snapshot.chmod(0o600)
                recipient_binding = observed_binding(alias, recipient_state)
                ack_queue = native_queue.relative_to(ROOT).as_posix()
                native_registry = wake_registry
                owner_context = nullcontext()
                if live_owner:
                    native_registry = work / "native-owned-registry"
                    native_registry.mkdir(mode=0o700)
                    owner_context = owning_supervisor(rb, work / "native-owned-worktree", native_registry,
                                                       origin, tenant, allowed, owner_alias, foreground=foreground)
                registry_option = ("--ownership-state-dir", native_registry.relative_to(ROOT).as_posix())
                incoming[:] = [message(allowed, terms)]
                native_source = incoming[0]["message_id"]
                before_native = len(notices)
                dispatch_receipt = {**dispatch_receipt, "message_id": f"msg_{uuid4().hex}"}
                render = [sys.executable, "-B", "deploy/render_host_coordinator_launch_agent.py",
                          "--state-dir", ack_queue]
                dispatch_options = ["--dispatcher", "--mailbox", alias, "--mailbox-state-dir",
                                    state.relative_to(ROOT).as_posix(), "--binding", binding, "--allow-role", allowed]
                recipient_options = ["--recipient-mailbox", alias, "--recipient-state-dir",
                                     recipient_state.relative_to(ROOT).as_posix(), "--recipient-binding", recipient_binding]
                render_env = dict(env, PATH="/usr/bin:/bin:/usr/sbin:/sbin")

                def render_job(*options):
                    rendered = subprocess.run([*render, *options], cwd=ROOT, env=render_env, check=True,
                                              capture_output=True, timeout=15)
                    return plistlib.loads(rendered.stdout)

                invalid = subprocess.run([*render, *dispatch_options, "--rb-path", "../rb"], cwd=ROOT,
                                         env=render_env, capture_output=True, text=True, timeout=10)
                require(invalid.returncode == 2 and "relative to the repository" in invalid.stderr,
                        "The native job accepted an executable outside the checkout")
                wrong = ("1" if recipient_binding[0] == "0" else "0") + recipient_binding[1:]
                mismatch = subprocess.run([*render, *dispatch_options, *recipient_options[:-1], wrong], cwd=ROOT,
                                          env=render_env, capture_output=True, text=True, timeout=10)
                require(mismatch.returncode == 2 and not mismatch.stdout
                        and "saved recipient mailbox does not match" in mismatch.stderr,
                        "The native job renderer did not refuse a mismatched recipient scope")
                escaped_registry = subprocess.run([*render, *dispatch_options, "--ownership-state-dir", "../registry"],
                                                  cwd=ROOT, env=render_env, capture_output=True, text=True, timeout=10)
                require(escaped_registry.returncode == 2 and not escaped_registry.stdout
                        and "relative to the repository" in escaped_registry.stderr,
                        "The native job renderer accepted a registry outside the checkout")
                pressure_job = render_job()
                dispatcher_job = render_job(*dispatch_options, *recipient_options, *registry_option)
                require(pressure_job["Label"] != dispatcher_job["Label"]
                        and "--watch" in dispatcher_job["ProgramArguments"]
                        and "target/debug/rb" in dispatcher_job["ProgramArguments"]
                        and f"--recipient-binding={recipient_binding}" in dispatcher_job["ProgramArguments"]
                        and f"--ownership-state-dir={registry_option[1]}" in dispatcher_job["ProgramArguments"]
                        and dispatcher_job["WorkingDirectory"] == str(ROOT)
                        and dispatcher_job["RunAtLoad"] and dispatcher_job["KeepAlive"],
                        "The native dispatcher lost its own label, pinned executable or startup configuration")
                pressure_work, dispatcher_work = work / "native-pressure-job", work / "native-dispatcher-job"
                for directory in (pressure_work, dispatcher_work):
                    directory.mkdir(mode=0o700)

                if registered_dispatcher:
                    for job in (pressure_job, dispatcher_job):
                        job["Label"] += f".probe.{uuid4().hex}"
                domain = f"gui/{os.geteuid()}"
                launch_agents = Path.home() / "Library" / "LaunchAgents"
                fixture_options = [*dispatch_options, *recipient_options, *registry_option, "--pressure-label", pressure_job["Label"]]

                def registered_command(job, *options, expected=0):
                    command = [sys.executable, "-B", "deploy/reconcile_host_coordinator_launch_agent.py",
                               "--state-dir", ack_queue, "--label", job["Label"], *options]
                    result = subprocess.run(command, cwd=ROOT, env=render_env, capture_output=True,
                                            text=True, timeout=30)
                    require(result.returncode == expected, result.stderr or result.stdout)
                    if expected != 0:
                        return result.stderr
                    body = json.loads(result.stdout)
                    require(body["label"] == job["Label"], "The registration targeted another native job")
                    return body["state"]

                @contextmanager
                def registered_job(job, options, directory):
                    label = job["Label"]
                    target = f"{domain}/{label}"
                    definition = launch_agents / f"{label}.plist"
                    (directory / "launchd-label").write_text(label + "\n", encoding="utf-8")

                    def pid():
                        result = subprocess.run(["/bin/launchctl", "print", target],
                                                capture_output=True, text=True, timeout=5)
                        owner = re.search(r"^\s*pid = (\d+)$", result.stdout, re.MULTILINE)
                        return owner[1] if owner is not None else None

                    def restart():
                        original = wait_for(pid, "the running registered native job")
                        subprocess.run(["/bin/launchctl", "kill", "SIGTERM", target],
                                       capture_output=True, check=True, timeout=10)
                        wait_for(lambda: (current := pid()) is not None and current != original,
                                 "the replacement registered native job", timeout=30)

                    require(not definition.exists(), "A native fixture label already had an installed definition")
                    try:
                        require(registered_command(job, *options) == "loaded", "The host did not load the native job")
                        yield restart
                    finally:
                        if definition.exists():
                            require(registered_command(job, *options, "--remove") == "removed",
                                    "The exact native registration was not removed")

                def latest(predicate):
                    status = invoke("--status", destination=ack_queue)
                    observation = status["observation"]
                    return observation if status["writer_active"] and status["fresh"] and predicate(observation) else None

                def foreground_job(job, directory, fingerprint):
                    return local_supervisor([*job["ProgramArguments"], "--if-queue", fingerprint], ROOT, render_env,
                                            directory / "process.log", extra_arguments=(), shutdown_timeout=15)

                boot = native_boot_session()
                native_wake = {"state": "observed", "managed": False, "owned": False, "stream": None}
                if not live_owner:
                    publish_registry_wake(boot_session=boot, observed_tick=monotonic_ns(), wake=native_wake)
                if foreground:
                    with open_ownership_store(ack_queue, identify_volume=False) as store:
                        fingerprint = coordinator_directory_fingerprint(store.root, store.directory)
                    pressure_context = foreground_job(pressure_job, pressure_work, fingerprint)
                    dispatcher_context = foreground_job(dispatcher_job, dispatcher_work, fingerprint)
                elif registered_dispatcher:
                    dispatcher_path = launch_agents / f'{dispatcher_job["Label"]}.plist'
                    require("requires its matching registered pressure monitor"
                            in registered_command(dispatcher_job, *fixture_options, expected=2)
                            and not dispatcher_path.exists(), "The dispatcher registered without its pressure monitor")
                    pressure_context = registered_job(pressure_job, (), pressure_work)
                    dispatcher_context = registered_job(dispatcher_job, fixture_options, dispatcher_work)
                else:
                    pressure_context = native_supervisor(pressure_job, pressure_work, None, True, extra_arguments=())
                    dispatcher_context = native_supervisor(dispatcher_job, dispatcher_work, None, True, extra_arguments=())
                with owner_context as owner, pressure_context:
                    if owner is not None:
                        owner_sample, restart_owner, stop_owner = owner
                        initial_sample = wait_for(owner_sample, "the native owning supervisor's ready sample", timeout=40)
                        require(initial_sample["boot_session"] == boot,
                                "The native owning supervisor reported a different boot")
                    if registered_dispatcher:
                        require("requires its matching registered pressure monitor"
                                in registered_command(dispatcher_job, *fixture_options, "--max-used-percent", "85", expected=2)
                                and not dispatcher_path.exists(), "The dispatcher registered with a different pressure cap")
                    with dispatcher_context as restart:
                        settled = wait_for(lambda: latest(
                            lambda state: state["scheduling"].get("notice_message") == dispatch_receipt["message_id"]
                        ), "a native dispatcher to deliver one exact grant", timeout=35)
                        native_grant = settled["scheduling"]["grant_id"]
                        observed = settled["grant_wake"]
                        require(observed["state"] == "observed" and observed["grant_id"] == native_grant
                                and observed["delivery"] == {"state": "confirmed", "notice_message": dispatch_receipt["message_id"]}
                                and observed["wake"]["state"] == "observed" and not observed["wake"]["owned"],
                                "The login job did not observe the exact recipient separately from its confirmed notice")
                        registry_wake = settled["grant_wake_observations"]
                        exact_wake = {field: value for field, value in observed.items() if field != "state"}
                        require(exact_wake["wake"] == native_wake, "The same-checkout fixture unexpectedly owned the listener")
                        if owner is not None:
                            require(ready_owner_wake(reported_wake(settled)),
                                    "The dispatcher did not see the separate owning supervisor's ready listener")
                            exact_wake["wake"] = reported_wake(settled)
                        require(registry_wake == {"state": "observed", "grants": [exact_wake]},
                                "The login job lost the fresh registry sample or its exact grant and notice receipt")
                        require(acknowledgements[-1] == (native_source, True) and len(notices) == before_native + 1,
                                "Native dispatch lost its queue receipt or delivered a duplicate")
                        if registered_dispatcher:
                            require(registered_command(dispatcher_job, *fixture_options) == "present",
                                    "Reconciliation replaced a dispatcher with an existing grant")
                            old_command = plistlib.loads(dispatcher_path.read_bytes())["ProgramArguments"]
                            other = dispatcher_work / "different-queue"
                            other.mkdir(mode=0o700)
                            old_command[old_command.index("--state-dir") + 1] = other.relative_to(ROOT).as_posix()
                            rejected = subprocess.run(old_command, cwd=ROOT, env=render_env,
                                                      capture_output=True, text=True, timeout=10)
                            require(rejected.returncode == 2 and "does not match the authorized queue fingerprint"
                                    in rejected.stderr and not any(other.iterdir()),
                                    "The registered dispatcher touched a different queue")
                        if owner is not None:
                            restart_owner()
                            restarted_at = monotonic_ns()
                            resumed_sample = wait_for(lambda: owner_sample(after=restarted_at),
                                                      "fresh publication after the owning supervisor restart", timeout=35)
                            require((resumed_sample["boot_session"], resumed_sample["owner_scope"])
                                    == (boot, initial_sample["owner_scope"]),
                                    "The owner restart changed the scope or boot of the ready sample")
                        else:
                            publish_registry_wake(boot_session=boot, observed_tick=monotonic_ns(), wake=native_wake)
                        restart()
                        reopened = wait_for(lambda: latest(
                            lambda state: state["pid"] != settled["pid"]
                            and state["scheduling"].get("grant_id") == native_grant
                            and state.get("grant_wake_observations") == registry_wake
                        ), "the restarted native dispatcher to recover the exact grant", timeout=35)
                        require(reopened["scheduling"]["decision"] == "held" and len(notices) == before_native + 1
                                and reopened["grant_wake"] == observed and reopened["grant_wake_observations"] == registry_wake,
                                "Native restart changed the current grant or recipient wake observation")
                        if owner is not None:
                            stop_owner()
                            stale = {"state": "unavailable", "reason": "stale"}
                            expired = wait_for(lambda: latest(lambda frame: reported_wake(frame) == stale),
                                               "the absent publisher's registry sample to expire",
                                               timeout=WAKE_OBSERVATION_MAX_AGE_SECONDS + 15)
                            require(expired["scheduling"]["decision"] == "held"
                                    and expired["grant_wake"] == observed and len(notices) == before_native + 1
                                    and expired["grant_wake_observations"]
                                    == {"state": "observed", "grants": [{**exact_wake, "wake": stale}]},
                                    "Expired wake evidence changed the exact held grant or its confirmed receipt")
                        managed = subprocess.run([sys.executable, "-B", "deploy/run_host_grant.py", "--state-dir",
                                                  ack_queue, native_grant, "--", "/usr/bin/true"],
                                                 cwd=ROOT, env=env, capture_output=True, text=True, check=True,
                                                 timeout=15)
                        outcome = json.loads(managed.stdout)
                        require(outcome["decision"] == "completed" and outcome["exit_code"] == 0
                                and outcome["request"]["grant_id"] == native_grant
                                and outcome["request"]["started_at"] is not None
                                and outcome["departure"]["exit_code"] == 0,
                                "The exact native launcher could not start the approved grant")
                        finished = wait_for(lambda: latest(
                            lambda state: state["scheduling"]["decision"] == "released_completed"
                            and state["scheduling"].get("grant_id") == native_grant
                        ), "the native dispatcher to release a confirmed completed grant", timeout=25)
                        require(finished["scheduling"]["recovery"] == outcome["departure"]
                                and finished["grant_wake"] == {"state": "no_held_grant"}
                                and finished["grant_wake_observations"] == {"state": "observed", "grants": []}
                                and len(notices) == before_native + 1,
                                "Native completion did not settle the confirmed grant exactly")
                        notice = dispatch_receipt["message_id"]
                        dispatch_receipt = {**dispatch_receipt, "message_id": f"msg_{uuid4().hex}"}
                        incoming.append(message(allowed, terms))
                        successor = wait_for(lambda: latest(
                            lambda state: state["scheduling"].get("notice_message") == dispatch_receipt["message_id"]
                        ), "a later exclusive grant using the released capacity", timeout=30)
                        successor_id = successor["scheduling"]["grant_id"]
                        reports = [
                            message(allowed, {"type": REPORT_TYPE, "grant_id": native_grant, "action": action},
                                    kind="reply", reply_to=notice)
                            for action in ("start", "release")
                        ]
                        forged_report = message(outsider, {"type": REPORT_TYPE, "grant_id": native_grant,
                                                           "action": "release"}, kind="reply", reply_to=notice)
                        incoming.extend([*reports, forged_report])
                        wait_for(lambda: all((entry["message_id"], True) in acknowledgements for entry in reports),
                                 "authenticated historical reports to settle", timeout=30)
                        with queue_database(ack_queue, change=False) as db:
                            native_status = status(db, None, int(time()))
                            previous = status(db, outcome["request"]["request_id"], int(time()))
                            recorded = db.execute("SELECT message_id, action FROM mailbox_grant_reports WHERE grant_id = ?",
                                                  (native_grant,)).fetchall()
                        require({tuple(row) for row in recorded}
                                == {(entry["message_id"], action) for entry, action in zip(reports, ("start", "release"))}
                                and previous["request"]["state"] == "released"
                                and previous["launch_recovery"] == outcome["departure"]
                                and [row["grant_id"] for row in native_status["holders"]] == [successor_id]
                                and forged_report in incoming and len(notices) == before_native + 2,
                                "An historical report changed the grant, bypassed authority or affected the successor")
                        if registered_dispatcher:
                            retired = state_file.with_suffix(".retired")
                            state_file.rename(retired)
                            try:
                                require("saved coordinator mailbox does not match"
                                        in registered_command(dispatcher_job, *fixture_options, expected=2),
                                        "Registration accepted a withdrawn mailbox route")
                                changed = list(fixture_options)
                                changed[changed.index("--binding") + 1] = wrong_binding
                                before_remove = dispatcher_path.read_bytes()
                                require("A different login definition"
                                        in registered_command(dispatcher_job, *changed, "--remove", expected=2)
                                        and dispatcher_path.read_bytes() == before_remove,
                                        "Removal accepted a different dispatcher definition after route retirement")
                                require(registered_command(dispatcher_job, *fixture_options, "--remove") == "removed"
                                        and not dispatcher_path.exists()
                                        and (launch_agents / f'{pressure_job["Label"]}.plist').exists(),
                                        "Retiring the route blocked exact dispatcher removal or affected the monitor")
                            finally:
                                retired.replace(state_file)
                if foreground:
                    snapshot = invoke("--status", destination=ack_queue)
                    require(not snapshot["writer_active"], "The foreground dispatcher writer survived teardown")
                    print("Foreground processes verified the owner and dispatcher handoff without login registration.")
                else:
                    for job in (pressure_job, dispatcher_job):
                        registration = Path.home() / "Library" / "LaunchAgents" / f'{job["Label"]}.plist'
                        require(not registration.exists()
                                and launchctl("print", f'{domain}/{job["Label"]}').returncode == NATIVE_NO_SERVICE,
                                "A native coordinator fixture job remained registered")
                    print("launchd restarted the dispatcher with its exact current grant and fresh status.")
                if registered_dispatcher:
                    print("The installer required the matching pressure monitor and preserved the native grant and receipt.")
                if live_owner:
                    print("The separate mailbox supervisor published real wake evidence across restarts.")
                    print("When publication ceased, evidence expired while the exact grant and receipt remained held.")
        finally:
            stopping_owner_stream.set()
            server.shutdown()
            thread.join(timeout=5)
    print("The rebuilt CLI preserved durable intake and grant delivery through recurring dispatcher restart.")
    print("The coordinator refused an informal offer and the launcher refused the old grant during exclusive handoff.")
    print("The restarted dispatcher reported the live overdue grant and advanced only after verified departure.")
    print("A fitting peer received its grant during another recipient's notice outage. "
          "Restart retried the same notice and exact release advanced the third peer.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--native-dispatcher", action="store_true", help="use two isolated native login fixture jobs")
    mode.add_argument("--reconcile-native-dispatcher", action="store_true", help="qualify the normal registration of both fixture jobs")
    mode.add_argument("--native-owner-registry", action="store_true",
                      help="qualify a separate registered mailbox publisher with the registered dispatcher")
    mode.add_argument("--foreground-owner-registry", action="store_true",
                      help="qualify the same runtime handoff without login registration")
    mode.add_argument("--grant-check-in", action="store_true", help="qualify the exact stored grant check-in")
    args = parser.parse_args()
    registered = args.reconcile_native_dispatcher or args.native_owner_registry
    if (args.native_dispatcher or registered or args.foreground_owner_registry) and sys.platform != "darwin":
        parser.error("The native dispatcher probe requires macOS.")
    os.umask(0o077)
    work = Path(mkdtemp(prefix="host-coordinator-mailbox.", dir=local_directory(ROOT, "target")))
    if args.grant_check_in:
        probe_grant_check_in(work)
    else:
        probe(work, args.native_dispatcher or registered or args.foreground_owner_registry,
              registered_dispatcher=registered, live_owner=args.native_owner_registry or args.foreground_owner_registry,
              foreground=args.foreground_owner_registry)
