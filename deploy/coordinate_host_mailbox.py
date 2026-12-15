#!/usr/bin/env python3
"""Move exact host requests, grants and holder reports through the coordinator mailbox."""

import argparse
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import re
import shutil
import signal
import sqlite3
import stat
import subprocess
import sys
import time
from uuid import UUID, uuid4

from coordinate_host import (DEFAULT_HOST_USED_PERCENT, GRANT_CHECK_IN_DELIVERY_SCHEMA_VERSION,
                             GRANT_CHECK_IN_SCHEMA_VERSION, GRANT_REPORTS_SCHEMA_VERSION,
                             MAILBOX_REQUESTS_SCHEMA_VERSION, MAX_SQL_INTEGER, QUEUED, STATE_DIRECTORY, UNSAFE_PRESSURE,
                             bind_mailbox_request, cancel, change_grant,
                             coordinator_directory_fingerprint, coordinator_scope, coordinator_writer, describe,
                             enrolled_role, grant, grant_row, grant_selected, held_grants, identifier,
                             last_pressure, launch_recovery, managed_launch, native_boot_session, native_memory,
                             offset_timestamp, pin_queue_identity, positive_integer, queue_database, recover_launch, request_row,
                             require_memory_cap, requires_managed_custody, requires_trusted_start, saved_turn, submit)
from harness_private_store import Directory, Refused, ROOT, validate
from mailbox_host_ownership import open_ownership_store, read_published_wake, require_named_ownership
from mailbox_worktree import local_path, require_ignored_paths, require_named_worktree, worktree_directory
from peer_host_grant_offer import PeerLaunchOffers
from run_peer_host_grant import GRANT_TYPE
from supervise_mailboxes import resolve_reminder_target, summarize_wake_status, unique_fields


REQUEST_TYPE = "reasonbraid.host.request.v1"
WITHDRAW_TYPE = "reasonbraid.host.request.withdraw.v1"
REPLAN_TYPE = "reasonbraid.host.request.replan.v1"
STATUS_QUERY_TYPE = "reasonbraid.host.request.status.v1"
STATUS_RESULT_TYPE = "reasonbraid.host.request.status-result.v1"
REPORT_TYPE = "reasonbraid.host.report.v1"
CHECK_IN_TYPE = "reasonbraid.host.check-in.v1"
REQUIRED_FIELDS = {"type", "duration_seconds", "peak_bytes"}
OPTIONAL_FIELDS = {"earliest", "pausable", "shared"}
INBOX_PASS_SECONDS = 15
INBOX_PAGE_LIMIT = 50
ACK_TIMEOUT_SECONDS = 3
DISPATCH_POLL_SECONDS = 5
DISPATCH_WRITER_LOCK = "mailbox-dispatcher.lock"
DISPATCH_STATUS = "mailbox-dispatcher-status.json"
DISPATCH_STATUS_MAX_AGE_SECONDS = 45
OPERATION_ERRORS = (OSError, ValueError, argparse.ArgumentTypeError, sqlite3.Error, subprocess.SubprocessError)
REQUEST_REVISIONS = """
CREATE TABLE IF NOT EXISTS mailbox_request_revisions (
    position INTEGER PRIMARY KEY,
    message_id TEXT NOT NULL UNIQUE,
    request_id TEXT NOT NULL REFERENCES requests(request_id),
    previous_message TEXT,
    terms TEXT NOT NULL
)
"""
REQUEST_SESSIONS = """
CREATE TABLE IF NOT EXISTS mailbox_request_sessions (
    request_id TEXT PRIMARY KEY NOT NULL REFERENCES mailbox_requests(request_id),
    boot_session TEXT NOT NULL,
    owner_revision TEXT NOT NULL,
    session_digest TEXT NOT NULL,
    worker TEXT NOT NULL,
    supervisor TEXT NOT NULL
)
"""
REQUEST_SESSION_EXITS = """
CREATE TABLE IF NOT EXISTS mailbox_request_session_exits (
    request_id TEXT PRIMARY KEY NOT NULL REFERENCES mailbox_request_sessions(request_id),
    registration TEXT NOT NULL
)
"""
REQUEST_STATUS_QUERIES = """
CREATE TABLE IF NOT EXISTS mailbox_request_status_queries (
    query_message TEXT PRIMARY KEY NOT NULL,
    request_id TEXT NOT NULL REFERENCES mailbox_requests(request_id),
    snapshot TEXT NOT NULL
)
"""


class RejectedInboxMessage(ValueError):
    """The pinned inbox supplied a message that cannot be applied."""


def message_id(value):
    if not isinstance(value, str) or not re.fullmatch(r"msg_[0-9a-f]{32}", value):
        raise argparse.ArgumentTypeError("expected a canonical mailbox message ID")
    return value


def binding_digest(value):
    if not re.fullmatch(r"[0-9a-f]{64}", value):
        raise argparse.ArgumentTypeError("expected the verified mailbox binding digest")
    return value


def inbox_cursor(value):
    if not isinstance(value, str) or not 1 <= len(value) <= 4096 or "\0" in value:
        raise ValueError("Invalid coordinator inbox cursor.")
    return value


def read_inbox_page(executable, authority, env, after, remaining):
    command = [str(executable), "mailbox", "inbox", f"--as={authority['role_id']}",
               f"--server={authority['server']}", f"--limit={INBOX_PAGE_LIMIT}", "--json"]
    cursor_arg = [] if after is None else [f"--after={inbox_cursor(after)}"]
    try:
        result = subprocess.run([*command, *cursor_arg], cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                capture_output=True, text=True, timeout=remaining)
    except subprocess.TimeoutExpired as error:
        raise ValueError("Coordinator inbox inspection timed out.") from error
    if result.returncode != 0:
        raise ValueError("Could not read the pinned coordinator mailbox.")
    try:
        page = json.loads(result.stdout, object_pairs_hook=unique_fields)
    except ValueError as error:
        raise ValueError("Invalid coordinator inbox page.") from error
    if (not isinstance(page, dict) or not isinstance(page.get("messages"), list)
            or len(page["messages"]) > INBOX_PAGE_LIMIT
            or "next" not in page or any(not isinstance(row, dict) for row in page["messages"])):
        raise ValueError("Invalid coordinator inbox page.")
    return page


def read_message(executable, authority, wanted, env):
    cursors = set()
    next_cursor = None
    deadline = time.monotonic() + INBOX_PASS_SECONDS
    while True:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise ValueError("Coordinator inbox inspection timed out.")
        page = read_inbox_page(executable, authority, env, next_cursor, remaining)
        matching = [row for row in page["messages"] if row.get("message_id") == wanted]
        if len(matching) > 1:
            raise ValueError("The coordinator inbox returned duplicate message IDs.")
        if matching:
            return matching[0]
        next_cursor = page["next"]
        if next_cursor is None:
            raise ValueError("The request is absent from the pinned coordinator mailbox.")
        if inbox_cursor(next_cursor) in cursors:
            raise ValueError("Invalid coordinator inbox cursor.")
        cursors.add(next_cursor)


def request_terms(message, wanted, allowed, *, request_type=REQUEST_TYPE):
    sender = message.get("sender_id")
    if not isinstance(sender, str) or sender not in allowed:
        raise ValueError("The mailbox sender is outside the configured host queue allowlist.")
    body = message.get("body")
    if message.get("kind") != "other" or not isinstance(body, str) or len(body.encode()) > 4096:
        raise ValueError("Expected a versioned host request in a mailbox message of kind other.")
    try:
        data = json.loads(body, object_pairs_hook=unique_fields)
    except ValueError as error:
        raise ValueError("Invalid host request JSON.") from error
    required = REQUIRED_FIELDS | {"source_message"} if request_type == REPLAN_TYPE else REQUIRED_FIELDS
    optional = OPTIONAL_FIELDS | ({"previous_revision"} if request_type == REPLAN_TYPE else {"listener_registration"})
    if (not isinstance(data, dict) or not required <= data.keys() <= required | optional
            or data["type"] != request_type or type(data["duration_seconds"]) is not int
            or type(data["peak_bytes"]) is not int or type(data.get("pausable", False)) is not bool
            or type(data.get("shared", False)) is not bool
            or ("earliest" in data and not isinstance(data["earliest"], str))):
        raise ValueError("Invalid host request type or scheduling fields.")
    source = message_id(data["source_message"]) if request_type == REPLAN_TYPE else wanted
    previous = message_id(data["previous_revision"]) if "previous_revision" in data else None
    registration = data.get("listener_registration")
    if ("listener_registration" in data
            and (not isinstance(registration, str) or not re.fullmatch(r"[0-9a-f]{64}", registration))):
        raise ValueError("Invalid listener registration digest.")
    return argparse.Namespace(request_id=str(UUID(source[4:])), role=sender,
                              source_message=source, previous_revision=previous,
                              listener_registration=registration,
                              duration_seconds=positive_integer(data["duration_seconds"]),
                              peak_bytes=positive_integer(data["peak_bytes"]),
                              earliest=offset_timestamp(data["earliest"]) if "earliest" in data else 0,
                              pausable=data.get("pausable", False), shared=data.get("shared", False))


def mailbox_executable(rb_path):
    if rb_path is None:
        executable = shutil.which("rb")
        if executable is None:
            raise ValueError("Put the rebuilt rb on PATH before using the coordinator mailbox.")
        return Path(executable).absolute()
    path = local_path(rb_path)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path)
        with worktree_directory(path.parent, (ROOT, root)) as parent:
            descriptor = os.open(path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                                 dir_fd=parent.fd)
            try:
                opened = os.fstat(descriptor)
                if (not stat.S_ISREG(opened.st_mode) or opened.st_uid != os.geteuid()
                        or opened.st_dev != parent.device or opened.st_mode & 0o022 or not opened.st_mode & 0o100
                        or not parent.still_named_by(root)):
                    raise ValueError("The configured rb must be an executable on the checkout volume.")
            finally:
                os.close(descriptor)
    return path


@contextmanager
def pinned_mailbox(args, operation, *, mailbox_kind="coordinator"):
    path = local_path(args.mailbox_state_dir)
    scope = {"role": args.mailbox, "binding": args.binding,
             "state_directory": args.mailbox_state_dir, "working_directory": "."}
    executable = mailbox_executable(args.rb_path)
    env = dict(os.environ, REASONBRAID_CLI_STATE=str(path))
    env.pop("REASONBRAID_SERVER", None)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path / "state.json", path / "state.lock")
        with root.walk(path.relative_to(ROOT).as_posix(), private=True) as directory:
            try:
                authority = resolve_reminder_target(scope, (ROOT, root), executable=executable)
            except ValueError as error:
                raise ValueError(f"The saved {mailbox_kind} mailbox does not match the pinned binding.") from error
            def recheck():
                require_named_worktree(ROOT, root)
                try:
                    current = resolve_reminder_target(scope, (ROOT, root), executable=executable)
                except ValueError as error:
                    raise ValueError(f"The pinned {mailbox_kind} mailbox changed during {operation}.") from error
                if not directory.still_named_by(root) or current != authority:
                    raise ValueError(f"The pinned {mailbox_kind} mailbox changed during {operation}.")

            yield executable, authority, env, recheck


def source_matches(source, authority):
    return (source is not None and source["mailbox_binding"] == authority["binding"]
            and source["coordinator_role"] == authority["role_id"] and source["tenant_id"] == authority["tenant_id"])


def saved_intake(db, wanted, authority, allowed):
    if db is None or db.execute("PRAGMA user_version").fetchone()[0] < MAILBOX_REQUESTS_SCHEMA_VERSION:
        return None
    source = db.execute("SELECT * FROM mailbox_requests WHERE message_id = ?", (wanted,)).fetchone()
    if source is None:
        return None
    if not source_matches(source, authority):
        raise ValueError("The request already belongs to a different verified mailbox source.")
    request = request_row(db, source["request_id"])
    if request is None:
        raise ValueError("The saved mailbox source has no matching host request.")
    if request["role"] not in allowed:
        raise ValueError("The mailbox sender is outside the configured host queue allowlist.")
    return {"source_message": wanted, "request": describe(request, int(time.time())), "replayed": True}


def admit_bound(db, wanted, terms, authority, allowed, *, read_session=None):
    prior = saved_intake(db, wanted, authority, allowed)
    if prior is not None:
        return prior
    evidence = None
    if terms.listener_registration is not None:
        evidence = read_session(authority, terms.role) if read_session is not None else None
        attached = (evidence or {}).get("session_lifecycle", {})
        if (not evidence or evidence["state"] != "observed" or attached.get("state") != "attached"
                or attached.get("worker") != terms.listener_registration):
            raise ValueError("The request needs fresh evidence of its exact attached listener registration.")
    result = submit(db, terms, int(time.time()))
    if evidence is not None and result["replayed"]:
        raise ValueError("A session-bound request requires a new request ID.")
    bind_mailbox_request(db, terms.request_id, wanted, authority)
    if evidence is not None:
        db.execute(REQUEST_SESSIONS)
        db.execute("""
            INSERT INTO mailbox_request_sessions (request_id, boot_session, owner_revision, session_digest, worker, supervisor)
            VALUES (?, ?, ?, ?, ?, ?)
        """, (terms.request_id, evidence["boot_session"], evidence["owner_revision"], attached["session_digest"],
              attached["worker"], attached["supervisor"]))
    return {"source_message": wanted, **result}


def admit(args, state_directory):
    wanted = args.message_id
    allowed = set(args.allow_role)
    with (pinned_mailbox(args, "inbox inspection") as (executable, authority, env, recheck),
          coordinator_scope(state_directory) as (_, directory),
          pin_queue_identity() as (verify, _)):
        scope = directory.check()
        database_seen = False

        def verify_queue(root_fd, directory_fd, database_fd):
            nonlocal database_seen
            verify(root_fd, directory_fd, database_fd)
            database_seen = True

        def replay():
            with queue_database(state_directory, change=False, expected_scope=scope, check_identity=verify_queue) as db:
                result = saved_intake(db, wanted, authority, allowed)
                if result is not None:
                    recheck()
                return result

        prior = replay()
        if prior is not None:
            return prior
        try:
            message = read_message(executable, authority, wanted, env)
        except ValueError:
            # Another intake may have committed the request before its message was acknowledged.
            prior = replay()
            if prior is None:
                raise
            return prior
        terms = request_terms(message, wanted, allowed)
        recheck()
        with queue_database(state_directory, change=True, create=not database_seen, initialize=True,
                            expected_scope=scope, check_identity=verify_queue) as db:
            if db is None:
                raise ValueError("The pinned host coordinator store is unavailable.")
            recheck()
            result = admit_bound(db, wanted, terms, authority, allowed)
            recheck()
    return result


def send_coordinator_message(executable, authority, role, key, body, env, timeout):
    command = [str(executable), "mailbox", "send", role, f"--as={authority['role_id']}",
               f"--server={authority['server']}", "--kind=other", f"--idempotency-key={key}", "--json"]
    result = subprocess.run(command, cwd=ROOT, env=env, input=json.dumps(body, sort_keys=True),
                            capture_output=True, text=True, timeout=timeout)
    receipt = json.loads(result.stdout, object_pairs_hook=unique_fields) if result.returncode == 0 else None
    if (not isinstance(receipt, dict) or receipt.get("sender_id") != authority["role_id"]
            or receipt.get("recipient_role") != role or receipt.get("kind") != "other"
            or "reply_to" not in receipt or receipt["reply_to"] is not None):
        raise ValueError("The receipt did not match the coordinator message.")
    return message_id(receipt.get("message_id")), receipt.get("replayed") is True


class GrantNoticeUnconfirmed(ValueError):
    pass


def send_grant(executable, authority, active, source_message, env, *, peer_offer=None):
    remaining = active["expected_end"] - time.time()
    if remaining <= 0:
        raise ValueError("The host grant is overdue and cannot be sent.")
    grant_id = active["grant_id"]
    body = {"type": GRANT_TYPE, "source_message": source_message,
            **{field: active[field] for field in ("request_id", "grant_id", "granted_at", "expected_end")}}
    if active["shared"]:
        body["shared"] = True
    admission = json.loads(active["admission"])
    if requires_trusted_start(admission):
        body["trusted_launcher_required"] = True
    if peer_offer is not None:
        body["launch"] = peer_offer
    try:
        return send_coordinator_message(executable, authority, active["role"], f"host-grant-v1-{grant_id}",
                                        body, env, min(remaining, 10))
    except (OSError, ValueError, argparse.ArgumentTypeError, subprocess.SubprocessError) as error:
        raise GrantNoticeUnconfirmed("Grant notice delivery is unconfirmed. Retry the same grant.") from error


def request_source(db, request):
    return db.execute("SELECT * FROM mailbox_requests WHERE request_id = ?", (request["request_id"],)).fetchone()


def grant_source(db, request, authority, allowed):
    if request["role"] not in allowed:
        raise ValueError("The holder is outside the configured host queue allowlist.")
    source = request_source(db, request)
    if not source_matches(source, authority):
        raise ValueError("The host grant has no verified source in the pinned coordinator mailbox.")
    return source


def deliver_bound(db, grant_id, allowed, executable, authority, env, recheck, *, peer_offer=None):
    active = grant_row(db, grant_id)
    if active is None or active["released_at"] is not None:
        raise ValueError("The exact host grant is no longer current.")
    source = grant_source(db, active, authority, allowed)
    recheck()
    notice_id = source["notice_message_id"]
    replayed = True
    if notice_id is None:
        notice_id, replayed = send_grant(executable, authority, active, source["message_id"], env,
                                         peer_offer=peer_offer)
        recheck()
        db.execute("UPDATE mailbox_requests SET notice_message_id = ? WHERE request_id = ?",
                   (notice_id, active["request_id"]))
    return {"grant_id": active["grant_id"], "source_message": source["message_id"],
            "notice_message": notice_id, "replayed": replayed}


def deliver(args, state_directory):
    with (pinned_mailbox(args, "grant delivery") as (executable, authority, env, recheck),
          queue_database(state_directory, change=True) as db):
        return deliver_bound(db, args.deliver_grant, args.allow_role, executable, authority, env, recheck)


def recipient_wake_status(executable, alias, recipient, env):
    command = [str(executable), "mailbox", "listener", "status", "--stream", "--owner", "--harness",
               f"--as={alias}"]
    unavailable = {"state": "unavailable"}
    try:
        result = subprocess.run(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                capture_output=True, text=True, timeout=5)
        if result.returncode != 0:
            return unavailable
        report = json.loads(result.stdout, object_pairs_hook=unique_fields)
    except (OSError, ValueError, subprocess.SubprocessError):
        return unavailable
    return summarize_wake_status(report, recipient["binding"])


@contextmanager
def pinned_recipient(args, coordinator, operation):
    recipient_args = argparse.Namespace(mailbox=args.recipient_mailbox, mailbox_state_dir=args.recipient_state_dir,
                                        binding=args.recipient_binding, rb_path=args.rb_path)
    with pinned_mailbox(recipient_args, operation, mailbox_kind="recipient") as (executable, recipient, env, recheck):
        if (recipient["role_id"] not in args.allow_role or coordinator["server"] != recipient["server"]
                or coordinator["tenant_id"] != recipient["tenant_id"]):
            raise ValueError("The recipient mailbox does not match the exact grant holder and origin.")
        yield executable, recipient, env, recheck


def inspect_grant_wake(args, state_directory, verify):
    with (pinned_mailbox(args, "grant wake inspection") as (_, coordinator, _, check_coordinator),
          pinned_recipient(args, coordinator, "wake inspection") as (executable, recipient, env, check_recipient)):
        def snapshot(grant_id):
            with queue_database(state_directory, change=False, check_identity=verify) as db:
                if grant_id is None:
                    holders = () if db is None else held_grants(db)
                    matches = [holder for holder in holders if holder["role"] == recipient["role_id"]
                               and source_matches(request_source(db, holder), coordinator)]
                    if len(matches) > 1:
                        raise ValueError("The recipient has more than one held coordinator grant.")
                    row = matches[0] if matches else None
                else:
                    row = grant_row(db, grant_id)
                if row is None:
                    return None
                if row["role"] != recipient["role_id"]:
                    raise ValueError("The recipient mailbox does not match the exact grant holder and origin.")
                source = grant_source(db, row, coordinator, args.allow_role)
                return describe(row, int(time.time())), source["notice_message_id"]

        selected = snapshot(args.inspect_grant_wake)
        if selected is None:
            check_recipient()
            check_coordinator()
            if args.inspect_grant_wake is not None:
                raise ValueError("The exact host grant was not found.")
            return None
        request, _ = selected
        wake = recipient_wake_status(executable, args.recipient_mailbox, recipient, env)
        check_recipient()
        check_coordinator()
        current_snapshot = snapshot(request["grant_id"])
        if current_snapshot is None:
            raise ValueError("The exact host grant disappeared during wake inspection.")
        current, notice_id = current_snapshot
    return {**grant_wake_report(current, notice_id, wake), "observed_at": int(time.time())}


def grant_wake_report(current, notice_id, wake):
    return {"grant_id": current["grant_id"], "request_id": current["request_id"], "grant_state": current["state"],
            "expected_end": current["expected_end"],
            "delivery": {"state": "confirmed" if notice_id is not None else "unconfirmed", "notice_message": notice_id},
            "wake": wake}


def paired_check_in_session(executable, alias, recipient, env):
    command = [str(executable), "mailbox", "listener", "health", "--expect-enrolled-session", f"--as={alias}"]
    try:
        result = subprocess.run(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                capture_output=True, text=True, timeout=5, check=True)
        report = json.loads(result.stdout, object_pairs_hook=unique_fields)
        expectation = report["enrollment_expectation"]
        session = expectation["session_digest"]
        if (report["binding"] == recipient["binding"] and expectation["state"] == "verified"
                and report["lifecycle"]["state"] == "clear" and report["native_pairing"]["state"] == "matching"
                and re.fullmatch(r"[a-f0-9]{64}", session)):
            return session
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        pass
    raise ValueError("The exact recipient does not have a verified eligible native pairing.")


def saved_check_in(db, grant_id):
    if db.execute("PRAGMA user_version").fetchone()[0] < GRANT_CHECK_IN_SCHEMA_VERSION:
        return None
    return db.execute("SELECT * FROM grant_check_ins WHERE grant_id = ?", (grant_id,)).fetchone()


def check_in_status(grant, check_in, now):
    if check_in is None:
        return {"grant_id": grant["grant_id"], "state": "unarmed"}
    delivery = dict(check_in).get("delivery_message_id")
    if check_in["cancelled"]:
        state = "cancelled"
    elif grant["released_at"] is not None:
        state = "released"
    elif now >= grant["expected_end"]:
        state = "expired"
    elif delivery is not None:
        state = "delivered"
    elif now >= check_in["due_at"]:
        state = "due"
    else:
        state = "armed"
    report = {"grant_id": grant["grant_id"], "state": state,
              "due_at": check_in["due_at"], "expires_at": grant["expected_end"]}
    if delivery is not None:
        report["delivery_message_id"] = delivery
    return report


def grant_check_in(args, state_directory, verify):
    grant_id = args.arm_grant_check_in or args.cancel_grant_check_in or args.inspect_grant_check_in
    change = args.inspect_grant_check_in is None
    with (pinned_mailbox(args, "grant check-in") as (_, coordinator, _, check_coordinator),
          pinned_recipient(args, coordinator, "grant check-in") as (executable, recipient, env, check_recipient)):
        session = None
        if args.arm_grant_check_in:
            session = paired_check_in_session(executable, args.recipient_mailbox, recipient, env)
        with queue_database(state_directory, change=change, check_identity=verify) as db:
            active = grant_row(db, grant_id)
            if active is None or active["role"] != recipient["role_id"]:
                raise ValueError("The recipient does not match the exact host grant.")
            if db.execute("PRAGMA user_version").fetchone()[0] < MAILBOX_REQUESTS_SCHEMA_VERSION:
                raise ValueError("The exact host grant has no verified coordinator mailbox source.")
            source = grant_source(db, active, coordinator, args.allow_role)
            existing = saved_check_in(db, grant_id)
            if existing is not None and existing["recipient_binding"] != recipient["binding"]:
                raise ValueError("The check-in belongs to a different verified mailbox binding.")
            check_coordinator()
            check_recipient()
            now = int(time.time())
            if args.arm_grant_check_in:
                due_at = args.check_in_at
                if (active["released_at"] is not None or now >= active["expected_end"]
                        or not active["granted_at"] <= due_at < active["expected_end"]
                        or source["notice_message_id"] is None):
                    raise ValueError("The check-in requires a current grant, a delivered notice, and a time inside the grant.")
                if existing is None:
                    if due_at < now:
                        raise ValueError("An unarmed check-in cannot be scheduled in the past.")
                    db.execute("INSERT INTO grant_check_ins (grant_id, recipient_binding, session_digest, due_at) "
                               "VALUES (?, ?, ?, ?)", (grant_id, recipient["binding"], session, due_at))
                elif (existing["session_digest"], existing["due_at"]) != (session, due_at):
                    raise ValueError("The grant already has a check-in for different terms.")
            elif args.cancel_grant_check_in:
                if existing is None:
                    raise ValueError("The exact grant has no check-in to cancel.")
                if not existing["cancelled"]:
                    db.execute("UPDATE grant_check_ins SET cancelled = 1 WHERE grant_id = ?", (grant_id,))
            return check_in_status(active, saved_check_in(db, grant_id), now)


def due_check_in(db, coordinator, recipient, now, *, session=None):
    if db is None:
        return None
    version = db.execute("PRAGMA user_version").fetchone()[0]
    if version < GRANT_CHECK_IN_SCHEMA_VERSION:
        return None
    where = [
        "r.role = ?", "c.recipient_binding = ?", "s.mailbox_binding = ?", "s.coordinator_role = ?",
        "s.tenant_id = ?", "s.notice_message_id IS NOT NULL", "r.released_at IS NULL",
        "r.expected_end > ?", "c.due_at <= ?", "c.due_at >= r.granted_at", "c.cancelled = 0",
    ]
    parameters = [recipient["role_id"], recipient["binding"], coordinator["binding"], coordinator["role_id"],
                  coordinator["tenant_id"], now, now]
    if version >= GRANT_CHECK_IN_DELIVERY_SCHEMA_VERSION:
        where.append("c.delivery_message_id IS NULL")
    if session is not None:
        where.append("c.session_digest = ?")
        parameters.append(session)
    return db.execute(
        "SELECT c.* FROM grant_check_ins AS c JOIN requests AS r ON r.grant_id = c.grant_id "
        "JOIN mailbox_requests AS s ON s.request_id = r.request_id "
        "WHERE " + " AND ".join(where) + " ORDER BY c.due_at, r.position LIMIT 1", parameters,
    ).fetchone()


def dispatch_grant_check_in(args, state_directory, verify):
    try:
        with (pinned_mailbox(args, "grant check-in dispatch") as (sender, coordinator, sender_env, check_coordinator),
              pinned_recipient(args, coordinator, "grant check-in dispatch") as (receiver, recipient, receiver_env,
                                                                                 check_recipient)):
            with queue_database(state_directory, change=False, check_identity=verify) as db:
                pending = due_check_in(db, coordinator, recipient, int(time.time()))
            if pending is None:
                return {"state": "no_due_check_in"}
            try:
                session = paired_check_in_session(receiver, args.recipient_mailbox, recipient, receiver_env)
            except ValueError:
                return {"state": "held", "reason": "pairing_unavailable", "grant_id": pending["grant_id"]}
            with queue_database(state_directory, change=True, check_identity=verify) as db:
                current = due_check_in(db, coordinator, recipient, int(time.time()), session=session)
                if current is None:
                    changed = due_check_in(db, coordinator, recipient, int(time.time()))
                    if changed is not None:
                        return {"state": "held", "reason": "pairing_changed", "grant_id": changed["grant_id"]}
                    return {"state": "no_due_check_in"}
                grant_id = current["grant_id"]
                grant = grant_row(db, grant_id)
                source = grant_source(db, grant, coordinator, args.allow_role)
                check_recipient()
                check_coordinator()
                remaining = grant["expected_end"] - time.time()
                if remaining <= 0:
                    return {"state": "no_due_check_in"}
                body = {"type": CHECK_IN_TYPE, "grant_id": grant_id, "grant_notice": source["notice_message_id"],
                        "due_at": current["due_at"], "expires_at": grant["expected_end"]}
                try:
                    delivery, _ = send_coordinator_message(sender, coordinator, recipient["role_id"],
                                                           f"host-check-in-v1-{grant_id}", body, sender_env,
                                                           min(remaining, 5))
                    check_coordinator()
                    check_recipient()
                except OPERATION_ERRORS:
                    return {"state": "unconfirmed", "grant_id": grant_id}
                db.execute("UPDATE grant_check_ins SET delivery_message_id = ? WHERE grant_id = ?",
                           (delivery, grant_id))
                return check_in_status(grant, saved_check_in(db, grant_id), int(time.time()))
    except OPERATION_ERRORS:
        return {"state": "unavailable"}


def saved_completion(db, grant_id):
    recovery = launch_recovery(db, grant_id)
    if recovery is None or recovery["recovered_at"] is None or recovery["exit_code"] is None:
        return None
    return recovery


def reconcile_managed_grant(db, holder, source, now, store_scope, read_boot, *, peer_offer=False):
    if not requires_managed_custody(json.loads(holder["admission"])):
        return None
    expired = now >= holder["expected_end"]
    grant_id = holder["grant_id"]
    if holder["started_at"] is None:
        if not expired:
            return None
        if managed_launch(db, grant_id) is not None:
            return {"decision": "held", "recovery_reason": "launch_claimed"}
        released = change_grant(db, "release", grant_id, now)
        return {"decision": "released_expired", "reason": "verified_unstarted", "request": released["request"]}
    completion = saved_completion(db, grant_id)
    if completion is None and (not expired or (source["notice_message_id"] is not None and not peer_offer)):
        return None
    recovery = recover_launch(db, grant_id, store_scope, read_boot, time.time)
    if recovery["decision"] != "recovered":
        hold = {"decision": "held", "recovery_reason": recovery["reason"]}
        if completion is not None:
            hold.update(reason="completion_unverified", request=describe(holder, now))
        return hold
    release_at = max(now, recovery["recovery"]["recovered_at"])
    released = change_grant(db, "release", grant_id, release_at)
    decision = "released_expired" if expired else "released_completed"
    reason = "verified_departure" if expired else "verified_completion"
    return {"decision": decision, "reason": reason, "request": released["request"],
            "recovery": recovery["recovery"]}


def reconcile_queued_departures(db, authority, allowed, now, read_session):
    if db is None or read_session is None or not db.execute(
        "SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'mailbox_request_sessions'"
    ).fetchone():
        return []
    rows = db.execute(f"""
        SELECT session.*, request.role, source.mailbox_binding, source.coordinator_role, source.tenant_id
        FROM mailbox_request_sessions AS session
        JOIN requests AS request USING (request_id)
        JOIN mailbox_requests AS source USING (request_id)
        WHERE {QUEUED} ORDER BY request.position
    """).fetchall()
    observations = {}
    cancelled = []
    for row in rows:
        role = row["role"]
        if role not in allowed or not source_matches(row, authority):
            continue
        if role not in observations:
            observations[role] = read_session(authority, role) or {}
        evidence = observations[role]
        departure = evidence.get("session_lifecycle", {})
        registration = departure.get("registration")
        if (evidence.get("state") != "observed" or departure.get("state") != "departed"
                or evidence["boot_session"] != row["boot_session"] or evidence["owner_revision"] != row["owner_revision"]
                or departure["session_digest"] != row["session_digest"]
                or registration not in (row["worker"], row["supervisor"])):
            continue
        if not cancelled:
            db.execute(REQUEST_SESSION_EXITS)
        cancel(db, row["request_id"], now)
        db.execute("INSERT INTO mailbox_request_session_exits (request_id, registration) VALUES (?, ?)",
                   (row["request_id"], registration))
        cancelled.append(row["request_id"])
    return cancelled


def dispatch_pressure(recorded, requested_cap):
    observation = recorded["observation"]
    monitor = {"fresh": recorded["fresh"], "requested_max_used_percent": requested_cap}
    if observation is None:
        return monitor
    monitor.update(max_used_percent=min(requested_cap, observation["max_used_percent"]),
                   observed_at=observation["observed_at"], state=observation["state"])
    for field in ("reserved_peak_bytes", "remaining_budget_bytes"):
        if field in observation:
            monitor[field] = observation[field]
    if (swap := observation.get("swap")) is not None:
        monitor["swap"] = {field: swap[field] for field in ("usage", "since_previous") if field in swap}
    return monitor


def schedule_once(args, state_directory, read_memory, read_boot, ticks, verify, store_scope, *,
                  managed_execution=False, peer_offers=None, selected_request=None, expected_scope=None,
                  read_session=None, notice_after=None, retry_notices=True):
    if selected_request is not None and expected_scope is None:
        raise ValueError("An operator-selected request requires the authorized queue scope.")
    requested_cap = DEFAULT_HOST_USED_PERCENT if args.max_used_percent is None else args.max_used_percent
    require_memory_cap(requested_cap)
    allowed = set(args.allow_role)
    announced = []
    with pinned_mailbox(args, "coordinator scheduling") as (executable, authority, env, recheck):
        with queue_database(state_directory, change=True, check_identity=verify, expected_scope=expected_scope) as db:
            recheck()
            now = int(time.time())
            cancelled = reconcile_queued_departures(db, authority, allowed, now, read_session)
            if cancelled:
                recheck()
                return {"decision": "cancelled_session_exit", "cancelled_requests": cancelled}
            unconfirmed = []
            holders = held_grants(db) if db is not None else ()
            for holder in holders:
                if selected_request is not None and holder["request_id"] != selected_request:
                    continue
                if holder["role"] not in allowed:
                    continue
                source = request_source(db, holder)
                if not source_matches(source, authority):
                    continue
                reconciliation = reconcile_managed_grant(
                    db, holder, source, now, store_scope, read_boot,
                    peer_offer=peer_offers is not None and peer_offers.contains(holder["grant_id"]))
                if reconciliation is not None and (reconciliation["decision"] in {"released_expired", "released_completed"}
                                                   or reconciliation.get("reason") == "completion_unverified"):
                    recheck()
                    return reconciliation
                if source["notice_message_id"] is None:
                    unconfirmed.append((holder, reconciliation))
                if (peer_offers is not None and source["notice_message_id"] is not None
                        and holder["started_at"] is None and now < holder["expected_end"]):
                    announced.append(holder)
            recorded = last_pressure(db, read_boot, ticks, time.time)
            observation = recorded["observation"]
            monitor = dispatch_pressure(recorded, requested_cap)
            capacity = {"monitor": monitor}
            if observation is None:
                return {"decision": "held", "reason": "monitor_missing", "capacity": capacity}
            if not recorded["fresh"]:
                return {"decision": "held", "reason": "monitor_stale", "capacity": capacity}
            if observation["state"] in UNSAFE_PRESSURE or observation["state"] == "memory_unavailable":
                return {"decision": "held", "reason": "monitor_unsafe", "capacity": capacity}

            def can_assign(request):
                return request["role"] in allowed and source_matches(request_source(db, request), authority)

            pending, pending_recovery = (None, None)
            if retry_notices and unconfirmed:
                pending, pending_recovery = unconfirmed[0]
                if notice_after is not None:
                    retryable = [(holder, recovery) for holder, recovery in unconfirmed if now < holder["expected_end"]]
                    if retryable:
                        pending, pending_recovery = next(
                            ((holder, recovery) for holder, recovery in retryable if holder["position"] > notice_after),
                            retryable[0],
                        )
            if pending is None:
                cap = monitor["max_used_percent"]
                excluded_roles = {holder["role"] for holder, _ in unconfirmed} if not retry_notices else ()
                if selected_request is not None:
                    report = grant_selected(db, selected_request, cap, now, read_memory, time.time, can_assign)
                else:
                    report = grant(db, cap, now, read_memory, time.time, can_assign=can_assign,
                                   managed_overlap=managed_execution,
                                   managed_execution=managed_execution, excluded_roles=excluded_roles)
            elif pending["expected_end"] <= now:
                report = {"decision": "held", "reason": "notice_expired_unconfirmed",
                          "request": describe(pending, now)}
                if pending_recovery is not None:
                    report["recovery_reason"] = pending_recovery["recovery_reason"]
            else:
                report = {"decision": "retry_notice", "request": describe(pending, now)}
            recheck()
        for holder in announced:
            recheck()
            try:
                peer_offers.prepare(holder, store_scope(), create=False)
            except OPERATION_ERRORS:
                # Retry this announced endpoint on the next pass without
                # withholding a different grant's notice.
                report["peer_launch_retry"] = holder["grant_id"]
        if report["decision"] in {"granted", "retry_notice"}:
            request = report["request"]
            grant_id = request["grant_id"]
            offer = None
            if (peer_offers is not None and requires_managed_custody(request["admission"] or {})
                    and (request["started_at"] is None or peer_offers.contains(grant_id))):
                recheck()
                offer = peer_offers.prepare(request, store_scope(), create=request["started_at"] is None)
                if offer is None:
                    raise ValueError("The exact peer broker offer is unavailable.")
            try:
                with queue_database(state_directory, change=True, check_identity=verify, expected_scope=expected_scope) as db:
                    report["notice"] = deliver_bound(db, grant_id, allowed, executable, authority, env, recheck,
                                                     peer_offer=offer)
            except GrantNoticeUnconfirmed:
                if notice_after is None:
                    raise
                report.update(decision="notice_unconfirmed", reason="notice_delivery_unconfirmed")
        return {**report, "capacity": capacity}


def report_terms(message):
    body = message.get("body")
    if message.get("kind") != "reply" or not isinstance(body, str) or len(body.encode()) > 4096:
        raise ValueError("Expected a versioned host report in a linked mailbox reply.")
    try:
        data = json.loads(body, object_pairs_hook=unique_fields)
    except ValueError as error:
        raise ValueError("Invalid host report JSON.") from error
    if (not isinstance(data, dict) or data.keys() != {"type", "grant_id", "action"}
            or data["type"] != REPORT_TYPE or not isinstance(data["grant_id"], str)
            or data["action"] not in ("start", "release")):
        raise ValueError("Invalid host report type or fields.")
    return identifier(data["grant_id"]), data["action"], message_id(message.get("reply_to"))


def request_reference(message, expected_type, operation):
    body = message.get("body")
    if message.get("kind") != "other" or not isinstance(body, str) or len(body.encode()) > 4096:
        raise ValueError(f"Expected a versioned host request {operation} of kind other.")
    data = json.loads(body, object_pairs_hook=unique_fields)
    if not isinstance(data, dict) or data.keys() != {"type", "source_message"} or data["type"] != expected_type:
        raise ValueError(f"Invalid host request {operation}.")
    return message_id(data["source_message"])


def owned_request(db, sender, original, authority, allowed, *, operation):
    row = None if db is None else request_row(db, str(UUID(original[4:])))
    source = None if row is None else request_source(db, row)
    if (row is None or row["role"] != sender or sender not in allowed
            or not source_matches(source, authority) or source["message_id"] != original):
        raise ValueError(f"The {operation} must be from the original requester in the pinned coordinator mailbox.")
    return row


def withdraw_bound(db, sender, original, authority, allowed):
    row = owned_request(db, sender, original, authority, allowed, operation="withdrawal")
    now = int(time.time())
    if row["released_at"] is not None:
        return {"request": describe(row, now), "replayed": True}
    result = cancel(db, row["request_id"], now)
    return {**result, "replayed": row["cancelled_at"] is not None}


def status_bound(db, query, sender, original, authority, allowed):
    row = owned_request(db, sender, original, authority, allowed, operation="status query")
    request_id = row["request_id"]
    db.execute(REQUEST_STATUS_QUERIES)
    saved = db.execute("SELECT request_id, snapshot FROM mailbox_request_status_queries WHERE query_message = ?",
                       (query,)).fetchone()
    if saved is not None:
        if saved["request_id"] != request_id:
            raise ValueError("The status query already belongs to a different request.")
        return {"status_response": json.loads(saved["snapshot"]), "replayed": True}

    now = int(time.time())
    request = describe(row, now)
    source = request_source(db, row)
    turn = saved_turn(db)
    body = {"type": STATUS_RESULT_TYPE, "query_message": query, "source_message": original,
            "request_id": request_id, "observed_at": now, "state": request["state"],
            "earliest_at": request["earliest_at"],
            "protected_since": turn["protected_since"] if turn and turn["request_id"] == request_id else None,
            "grant_id": request["grant_id"], "grant_notice": source["notice_message_id"],
            "expected_end": request["expected_end"], "released_at": request["released_at"],
            "cancelled_at": request["cancelled_at"]}
    db.execute("INSERT INTO mailbox_request_status_queries VALUES (?, ?, ?)",
               (query, request_id, json.dumps(body, sort_keys=True)))
    return {"status_response": body, "replayed": False}


def replan_bound(db, wanted, terms, authority, allowed):
    request = owned_request(db, terms.role, terms.source_message, authority, allowed, operation="revision")
    request_id = request["request_id"]
    revised = (terms.duration_seconds, terms.peak_bytes, terms.earliest, terms.pausable, terms.shared)
    stored_terms = json.dumps(revised, separators=(",", ":"))
    db.execute(REQUEST_REVISIONS)
    db.execute("CREATE INDEX IF NOT EXISTS mailbox_request_revision_order "
               "ON mailbox_request_revisions(request_id, position DESC)")
    prior = db.execute("SELECT request_id, previous_message, terms FROM mailbox_request_revisions WHERE message_id = ?",
                       (wanted,)).fetchone()
    now = int(time.time())
    if prior is not None:
        if tuple(prior) != (request_id, terms.previous_revision, stored_terms):
            raise ValueError("The revision message is already bound to different terms.")
        return {"revision_message": wanted, "request": describe(request, now), "replayed": True}
    if request["grant_id"] is not None or request["cancelled_at"] is not None:
        raise ValueError("Only a queued ungranted request can be revised.")
    latest = db.execute("SELECT message_id FROM mailbox_request_revisions WHERE request_id = ? "
                        "ORDER BY position DESC LIMIT 1", (request_id,)).fetchone()
    if terms.previous_revision != (None if latest is None else latest["message_id"]):
        raise ValueError("The revision does not name the current revision of the request.")
    if max(now, terms.earliest) + terms.duration_seconds > MAX_SQL_INTEGER:
        raise ValueError("The requested duration exceeds the timestamp storage range.")
    protection = saved_turn(db)
    if (protection is not None and protection["request_id"] == request_id
            and terms.earliest > max(now, request["earliest_at"])):
        raise ValueError("A protected request cannot defer its turn to a later start.")
    db.execute("UPDATE requests SET duration_seconds = ?, peak_bytes = ?, earliest_at = ?, "
               "pausable = ?, shared = ? WHERE request_id = ?", (*revised, request_id))
    db.execute("INSERT INTO mailbox_request_revisions (message_id, request_id, previous_message, terms) "
               "VALUES (?, ?, ?, ?)", (wanted, request_id, terms.previous_revision, stored_terms))
    return {"revision_message": wanted, "request": describe(request_row(db, request_id), now), "replayed": False}


def saved_report(db, wanted):
    if db is None or db.execute("PRAGMA user_version").fetchone()[0] < GRANT_REPORTS_SCHEMA_VERSION:
        return None
    return db.execute("SELECT grant_id, action FROM mailbox_grant_reports WHERE message_id = ?", (wanted,)).fetchone()


def report_replay(db, prior, wanted, authority, allowed):
    request = grant_row(db, prior["grant_id"])
    if request is None:
        raise ValueError("The saved report has no matching host grant.")
    grant_source(db, request, authority, allowed)
    return {"report_message": wanted, "action": prior["action"],
            "request": describe(request, int(time.time())), "replayed": True}


def apply_report_bound(db, wanted, sender, terms, authority, allowed):
    prior = saved_report(db, wanted)
    if prior is not None:
        return report_replay(db, prior, wanted, authority, allowed)
    grant_id, action, notice_id = terms
    request = grant_row(db, grant_id)
    if request is None:
        raise ValueError("The report does not name a current host grant.")
    released_at = request["released_at"]
    if released_at is not None:
        completion = saved_completion(db, grant_id)
        if (completion is None or released_at < completion["recovered_at"]
                or not requires_managed_custody(json.loads(request["admission"]))):
            raise ValueError("The report does not name a current host grant.")
    source = grant_source(db, request, authority, allowed)
    if sender != request["role"] or notice_id != source["notice_message_id"]:
        raise ValueError("The report must be a reply from the holder to the settled grant notice.")
    if action == "release" and request["started_at"] is None:
        raise ValueError("Record an actual start before accepting a release report.")
    if db.execute("SELECT 1 FROM mailbox_grant_reports WHERE grant_id = ? AND action = ?",
                  (grant_id, action)).fetchone() is not None:
        raise ValueError("A different mailbox report already recorded this grant action.")
    now = int(time.time())
    if released_at is None:
        recorded = change_grant(db, action, grant_id, now)["request"]
    else:
        recorded = describe(request, now)
    db.execute("INSERT INTO mailbox_grant_reports (message_id, grant_id, action) VALUES (?, ?, ?)",
               (wanted, grant_id, action))
    return {"report_message": wanted, "action": action, "request": recorded, "replayed": False}


def apply_report(args, state_directory):
    wanted = args.apply_report
    with (pinned_mailbox(args, "holder report inspection") as (executable, authority, env, recheck),
          pin_queue_identity() as (verify, _)):
        with queue_database(state_directory, change=False, check_identity=verify) as db:
            if db is None:
                raise ValueError("The report does not name a current host grant.")
            prior = saved_report(db, wanted)
            if prior is not None:
                recheck()
                return report_replay(db, prior, wanted, authority, args.allow_role)
        message = read_message(executable, authority, wanted, env)
        terms = report_terms(message)
        with queue_database(state_directory, change=True, check_identity=verify) as db:
            recheck()
            result = apply_report_bound(db, wanted, message.get("sender_id"), terms, authority, args.allow_role)
            recheck()
    return result


def coordinator_type(message):
    body = message.get("body")
    if message.get("kind") not in ("other", "reply") or not isinstance(body, str) or len(body.encode()) > 4096:
        return None
    try:
        data = json.loads(body)
    except (ValueError, RecursionError):
        return None
    offered = data.get("type") if isinstance(data, dict) else None
    return offered if offered in (REQUEST_TYPE, REPORT_TYPE, WITHDRAW_TYPE, REPLAN_TYPE, STATUS_QUERY_TYPE) else None


def record_inbox_message(state_directory, message, wanted, offered, authority, allowed, recheck, verify,
                         *, read_session=None):
    request = offered == REQUEST_TYPE
    withdrawal = offered == WITHDRAW_TYPE
    revision = offered == REPLAN_TYPE
    status_query = offered == STATUS_QUERY_TYPE
    try:
        if request or revision:
            terms = request_terms(message, wanted, allowed, request_type=offered)
        elif withdrawal:
            terms = request_reference(message, WITHDRAW_TYPE, "withdrawal")
        elif status_query:
            terms = request_reference(message, STATUS_QUERY_TYPE, "status query")
        else:
            terms = report_terms(message)
    except (ValueError, argparse.ArgumentTypeError) as error:
        raise RejectedInboxMessage(str(error)) from error
    with queue_database(state_directory, change=True, create=request, check_identity=verify) as db:
        recheck()
        try:
            if request:
                result = admit_bound(db, wanted, terms, authority, allowed, read_session=read_session)
            elif revision:
                result = replan_bound(db, wanted, terms, authority, allowed)
            elif withdrawal:
                result = withdraw_bound(db, message.get("sender_id"), terms, authority, allowed)
            elif status_query:
                result = status_bound(db, wanted, message.get("sender_id"), terms, authority, allowed)
            else:
                result = apply_report_bound(db, wanted, message.get("sender_id"), terms, authority, allowed)
        except ValueError as error:
            raise RejectedInboxMessage(str(error)) from error
        recheck()
    return result


def acknowledge_message(executable, authority, wanted, env, remaining):
    if remaining <= 0:
        return False
    command = [str(executable), "mailbox", "ack", wanted, f"--as={authority['role_id']}",
               f"--server={authority['server']}"]
    try:
        result = subprocess.run(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                timeout=min(remaining, ACK_TIMEOUT_SECONDS))
    except (OSError, subprocess.TimeoutExpired):
        return False
    return result.returncode == 0


def deliver_request_status(executable, authority, sender, query, body, env, remaining):
    if remaining <= 0:
        return None
    try:
        delivery, _ = send_coordinator_message(executable, authority, sender, f"host-request-status-v1-{query}",
                                               body, env, min(remaining, ACK_TIMEOUT_SECONDS))
        return delivery
    except OPERATION_ERRORS:
        return None


def intake_once(args, state_directory, after, verify, *, read_session=None):
    allowed = set(args.allow_role)
    deadline = time.monotonic() + INBOX_PASS_SECONDS
    with pinned_mailbox(args, "coordinator inbox pass") as (executable, authority, env, recheck):
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise ValueError("Coordinator inbox inspection timed out.")
        page = read_inbox_page(executable, authority, env, after, remaining)
        messages = page["messages"]
        ids = [message_id(message.get("message_id")) for message in messages]
        if len(set(ids)) != len(ids):
            raise ValueError("The coordinator inbox returned duplicate message IDs.")
        next_cursor = page["next"]
        if next_cursor is not None and (inbox_cursor(next_cursor) == after or not messages):
            raise ValueError("The coordinator inbox pagination did not advance.")
        recheck()
        result = {"accepted": [], "rejected": [], "ignored": 0, "next": after, "page_complete": False}
        for wanted, message in zip(ids, messages):
            if time.monotonic() >= deadline:
                return result
            result["next"] = wanted
            offered = coordinator_type(message)
            if offered is None:
                result["ignored"] += 1
                continue
            try:
                recorded = record_inbox_message(state_directory, message, wanted, offered, authority,
                                                allowed, recheck, verify, read_session=read_session)
            except RejectedInboxMessage as error:
                result["rejected"].append({"message_id": wanted, "reason": str(error)})
                continue
            recheck()
            entry = {"message_id": wanted, "replayed": recorded["replayed"], "acknowledged": False}
            status_response = recorded.get("status_response")
            if status_response is not None:
                delivery = deliver_request_status(executable, authority, message["sender_id"], wanted,
                                                  status_response, env, deadline - time.monotonic())
                entry["status_message"] = delivery
                recheck()
                if delivery is None:
                    result["accepted"].append(entry)
                    continue
            entry["acknowledged"] = acknowledge_message(executable, authority, wanted, env,
                                                        deadline - time.monotonic())
            recheck()
            result["accepted"].append(entry)
        return {**result, "next": next_cursor, "page_complete": True}


def describe_dispatch(decision):
    fields = ("decision", "reason", "recovery_reason", "recovery", "cancelled_requests")
    status = {field: decision[field] for field in fields if field in decision}
    request = decision.get("request")
    if request is not None:
        status.update(request_id=request["request_id"], grant_id=request["grant_id"])
        if request["grant_id"] is not None:
            status.update(grant_state=request["state"], expected_end=request["expected_end"])
        overlap = (request["admission"] or {}).get("managed_overlap")
        if overlap is not None:
            status["managed_overlap"] = overlap
    notice = decision.get("notice")
    if notice is not None:
        status["notice_message"] = notice["notice_message"]
    waiting = decision.get("wait")
    if waiting is not None:
        status["wait"] = {field: waiting[field] for field in ("reason", "minimum_release_bytes", "forecast")}
    if "capacity" in decision:
        status["capacity"] = dict(decision["capacity"])
        if "memory" in decision:
            fields = ("sampled_at", "total_bytes", "used_bytes", "pressure_level",
                      "reserved_peak_bytes", "projected_used_bytes", "max_used_percent")
            status["capacity"]["admission"] = {field: decision["memory"][field]
                                               for field in fields if field in decision["memory"]}
    return status


def publish_dispatch_status(directory, require_writer, observation):
    pending = f"mailbox-dispatcher-{uuid4().hex}.pending"
    data = (json.dumps(observation, sort_keys=True) + "\n").encode()
    directory.create_file(pending, data)
    try:
        require_writer()
        os.replace(pending, DISPATCH_STATUS, src_dir_fd=directory.fd, dst_dir_fd=directory.fd)
        os.fsync(directory.fd)
    finally:
        try:
            os.unlink(pending, dir_fd=directory.fd)
        except FileNotFoundError:
            pass


def active_dispatch_writer(directory):
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC
    try:
        descriptor = os.open(DISPATCH_WRITER_LOCK, flags, dir_fd=directory.fd)
    except FileNotFoundError:
        return False
    try:
        validate(descriptor, directory.device, directory=False, private=True)
        try:
            fcntl.flock(descriptor, fcntl.LOCK_SH | fcntl.LOCK_NB)
        except BlockingIOError:
            return True
        return False
    finally:
        os.close(descriptor)


def dispatch_status(state_directory, read_boot, ticks, *, fingerprint=None):
    path = local_path(state_directory)
    scope = path.relative_to(ROOT).as_posix()
    writer_active = False
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path, path / DISPATCH_STATUS)
        try:
            with root.walk(scope, private=True) as directory:
                if fingerprint is not None and coordinator_directory_fingerprint(root, directory) != fingerprint:
                    raise ValueError("The mailbox dispatcher's directory does not match the authorized queue fingerprint.")
                writer_active = active_dispatch_writer(directory)
                try:
                    original = os.stat(DISPATCH_STATUS, dir_fd=directory.fd, follow_symlinks=False)
                    try:
                        data = directory.read_file(DISPATCH_STATUS)
                    except Refused:
                        current = os.stat(DISPATCH_STATUS, dir_fd=directory.fd, follow_symlinks=False)
                        if os.path.samestat(original, current):
                            raise
                        data = directory.read_file(DISPATCH_STATUS)
                except FileNotFoundError:
                    observation = None
                else:
                    observation = json.loads(data, object_pairs_hook=unique_fields)
                    if not isinstance(observation, dict):
                        raise ValueError("Invalid mailbox dispatcher status.")
                require_named_worktree(ROOT, root)
                if not directory.still_named_by(root):
                    raise ValueError("The mailbox dispatcher status directory changed.")
        except FileNotFoundError:
            if fingerprint is not None:
                raise
            observation = None
    if observation is None:
        return {"writer_active": writer_active, "fresh": False, "observation": None}
    if (type(observation.get("pid")) is not int
            or observation["pid"] <= 0 or type(observation.get("observed_tick")) is not int
            or observation["observed_tick"] < 0 or observation.get("state_dir") != scope):
        raise ValueError("Invalid mailbox dispatcher status.")
    try:
        boot = observation.get("boot_session")
        fresh = (boot is not None and boot == read_boot()
                 and 0 <= ticks() - observation["observed_tick"] <= DISPATCH_STATUS_MAX_AGE_SECONDS * 10**9)
    except (OSError, ValueError):
        fresh = False
    return {"writer_active": writer_active, "fresh": fresh, "observation": observation}


def dispatch_grant_wake(args, state_directory, verify):
    try:
        report = inspect_grant_wake(args, state_directory, verify)
    except OPERATION_ERRORS:
        return {"state": "unavailable"}
    if report is None:
        return {"state": "no_held_grant"}
    report.pop("observed_at")  # The dispatcher publishes the time of this cycle separately.
    return {"state": "observed", **report}


@contextmanager
def pinned_dispatch_registry(args):
    with open_ownership_store(args.ownership_state_dir, identify_volume=False) as store:
        if (args.if_ownership_state is not None
                and coordinator_directory_fingerprint(store.root, store.directory) != args.if_ownership_state):
            raise ValueError("The mailbox ownership registry does not match the authorized fingerprint.")
        yield store
        require_named_ownership(store)


def verify_dispatch_scope(args):
    with (coordinator_scope(args.state_dir, DISPATCH_WRITER_LOCK, DISPATCH_STATUS, fingerprint=args.if_queue),
          pinned_mailbox(args, "dispatcher scope verification") as (_, coordinator, _, recheck)):
        if args.recipient_mailbox is not None:
            with pinned_recipient(args, coordinator, "dispatcher scope verification") as (_, _, _, verify):
                verify()
        if args.ownership_state_dir is not None:
            with pinned_dispatch_registry(args):
                pass
        recheck()
    return {"verified": True}


def dispatch_registry_wake(args, state_directory, verify, boot, ticks):
    try:
        with pinned_mailbox(args, "registry wake inspection") as (_, coordinator, _, recheck):
            def snapshot():
                result = []
                with queue_database(state_directory, change=False, check_identity=verify) as db:
                    now = int(time.time())
                    for holder in (() if db is None else held_grants(db)):
                        if holder["role"] in args.allow_role:
                            source = request_source(db, holder)
                            if source_matches(source, coordinator):
                                result.append((describe(holder, now), source["notice_message_id"]))
                return result

            grants = snapshot()
            reports = []
            if grants:
                with pinned_dispatch_registry(args) as store:
                    for grant, notice_id in grants:
                        try:
                            observation = read_published_wake(store, coordinator["server"], coordinator["tenant_id"],
                                                              grant["role"], boot, ticks())
                        except (OSError, ValueError):
                            observation = {"state": "unavailable", "reason": "record_unverified"}
                        wake = (summarize_wake_status(observation["wake"], published=True)
                                if observation["state"] == "observed" else observation)
                        reports.append(grant_wake_report(grant, notice_id, wake))
            recheck()
            if snapshot() != grants:
                return {"state": "unavailable"}
    except OPERATION_ERRORS:
        return {"state": "unavailable"}
    return {"state": "observed", "grants": reports}


def dispatch(args, state_directory, read_memory, read_boot, ticks, stopping):
    cap = DEFAULT_HOST_USED_PERCENT if args.max_used_percent is None else args.max_used_percent
    require_memory_cap(cap)
    scope = local_path(state_directory).relative_to(ROOT).as_posix()
    cursor = None
    notice_after = 0
    previous = None
    writer = coordinator_writer(scope, DISPATCH_WRITER_LOCK, "mailbox dispatcher", fingerprint=args.if_queue)
    with (writer as (require_writer, directory),
          pin_queue_identity() as (pin, store_scope)):
        with Directory.root() as root:
            require_ignored_paths((ROOT, root), local_path(scope) / DISPATCH_STATUS)
        directory_identity = directory.check()
        peer_offers = PeerLaunchOffers(directory, require_writer) if args.automatic_peer_launch else None
        try:
            boot = read_boot()
        except (OSError, ValueError):
            boot = None

        def verify(root_fd, directory_fd, database_fd):
            require_writer()
            if not os.path.samestat(directory_identity, os.fstat(directory_fd)):
                raise ValueError("The mailbox dispatcher's coordinator directory changed.")
            pin(root_fd, directory_fd, database_fd)

        def read_session(authority, role):
            if args.ownership_state_dir is None:
                return None
            try:
                with pinned_dispatch_registry(args) as store:
                    return read_published_wake(store, authority["server"], authority["tenant_id"], role,
                                               boot, ticks(), include_session=True)
            except OPERATION_ERRORS:
                return None

        if peer_offers is not None:
            with queue_database(scope, change=False, check_identity=verify) as db:
                def released(grant_id):
                    grant = grant_row(db, grant_id)
                    return grant is not None and grant["released_at"] is not None

                peer_offers.restore_retirement(released)
        while not stopping():
            require_writer()
            if peer_offers is not None:
                peer_offers.reap()
            try:
                intake = intake_once(args, scope, cursor, verify, read_session=read_session)
            except OPERATION_ERRORS as error:
                cursor = None
                intake = {"error": str(error)}
                scheduling = {"decision": "held", "reason": "inbox_unavailable"}
            else:
                # Restart the sweep if the scan budget expired before examining another row.
                cursor = intake["next"] if intake["next"] != cursor else None
                if stopping():
                    break
                unconfirmed_notice_grant = None
                try:
                    report = schedule_once(args, scope, read_memory, read_boot, ticks, verify, store_scope,
                                           managed_execution=True, peer_offers=peer_offers, read_session=read_session,
                                           notice_after=notice_after)
                    if (report["decision"] == "notice_unconfirmed"
                            or report.get("reason") == "notice_expired_unconfirmed"):
                        failed = report["request"]
                        unconfirmed_notice_grant = failed["grant_id"]
                        notice_after = failed["position"]
                        if failed["shared"] and not stopping():
                            report = schedule_once(args, scope, read_memory, read_boot, ticks, verify, store_scope,
                                                   managed_execution=True, peer_offers=peer_offers,
                                                   read_session=read_session, notice_after=notice_after,
                                                   retry_notices=False)
                    scheduling = describe_dispatch(report)
                    if peer_offers is not None:
                        if "peer_launch_retry" in report:
                            scheduling["peer_launch_retry"] = report["peer_launch_retry"]
                        try:
                            if report["decision"] in {"released_expired", "released_completed"}:
                                peer_offers.retire(report["request"]["grant_id"])
                            peer_offers.retire_ready()
                        except OPERATION_ERRORS:
                            scheduling["peer_launch_cleanup"] = "unconfirmed"
                except OPERATION_ERRORS as error:
                    scheduling = {"decision": "held", "reason": "scheduling_error", "error": str(error)}
                if unconfirmed_notice_grant is not None:
                    scheduling["unconfirmed_notice_grant"] = unconfirmed_notice_grant
            result = {"state_dir": scope, "mailbox": args.mailbox, "intake": intake, "scheduling": scheduling}
            if args.recipient_mailbox is not None:
                result["grant_wake"] = dispatch_grant_wake(args, scope, verify)
                if not stopping():
                    result["grant_check_in"] = (
                        {"state": "held", "reason": "inbox_unavailable"} if "error" in intake
                        else dispatch_grant_check_in(args, scope, verify)
                    )
            if args.ownership_state_dir is not None:
                result["grant_wake_observations"] = dispatch_registry_wake(args, scope, verify, boot, ticks)
            require_writer()
            evaluated = int(time.time())
            evidence = {"pid": os.getpid(), "boot_session": boot, "observed_tick": ticks(),
                        "evaluated_at": evaluated, **result}
            publish_dispatch_status(directory, require_writer, evidence)
            # Keep current samples in status without logging each new reading.
            comparable = {**result, "scheduling": {field: value for field, value in scheduling.items()
                                                   if field != "capacity"}}
            if comparable != previous:
                print(json.dumps({"evaluated_at": evaluated, **result}, sort_keys=True), flush=True)
                previous = comparable
            if not stopping():
                time.sleep(DISPATCH_POLL_SECONDS)


def watch_dispatcher(args, state_directory, read_memory, read_boot, ticks):
    stopping = False

    def request_stop(*_):
        nonlocal stopping
        stopping = True

    handlers = {kind: signal.signal(kind, request_stop) for kind in (signal.SIGINT, signal.SIGTERM)}
    try:
        dispatch(args, state_directory, read_memory, read_boot, ticks, lambda: stopping)
    finally:
        for kind, handler in handlers.items():
            signal.signal(kind, handler)


def add_recipient_scope_options(parser):
    parser.add_argument("--recipient-mailbox", help="saved role name for the verified recipient route")
    parser.add_argument("--recipient-state-dir", help="private recipient state relative to the checkout")
    parser.add_argument("--recipient-binding", type=binding_digest, help="verified recipient mailbox binding")


def main(argv=None, *, state_directory=STATE_DIRECTORY, read_memory=native_memory,
         read_boot=native_boot_session, ticks=time.monotonic_ns):
    parser = argparse.ArgumentParser(description=__doc__)
    operation = parser.add_mutually_exclusive_group(required=True)
    operation.add_argument("message_id", nargs="?", type=message_id, help="admit the exact inbox message")
    operation.add_argument("--deliver-grant", type=identifier, help="deliver the exact current grant")
    operation.add_argument("--apply-report", type=message_id, help="apply an exact holder reply")
    operation.add_argument("--inspect-grant-wake", type=identifier, help="inspect delivery and wake state for an exact grant")
    operation.add_argument("--arm-grant-check-in", type=identifier, help="arm a check-in for an exact current grant")
    operation.add_argument("--cancel-grant-check-in", type=identifier, help="cancel the check-in for an exact grant")
    operation.add_argument("--inspect-grant-check-in", type=identifier, help="inspect a check-in for an exact grant")
    operation.add_argument("--schedule-once", action="store_true", help="schedule and deliver at most one exact grant")
    operation.add_argument("--grant-request", type=identifier, help="select one exact queued request before normal ordering")
    operation.add_argument("--intake-once", action="store_true", help="apply and acknowledge one coordinator inbox page")
    operation.add_argument("--watch", action="store_true", help="run recurring intake and scheduling as one dispatcher")
    operation.add_argument("--status", action="store_true", help="read the latest dispatcher observation")
    operation.add_argument("--verify-scope", action="store_true", help="verify the prepared dispatcher scope without starting it")
    parser.add_argument("--state-dir", default=state_directory, help="private coordinator directory relative to the checkout")
    parser.add_argument("--if-queue", type=binding_digest, help="authorized physical queue fingerprint")
    parser.add_argument("--mailbox", help="saved coordinator mailbox name")
    parser.add_argument("--mailbox-state-dir", help="private saved state relative to the checkout")
    parser.add_argument("--binding", type=binding_digest, help="exact verified coordinator mailbox binding")
    parser.add_argument("--allow-role", action="append", type=enrolled_role,
                        help="canonical role approved for host windows, repeat for more roles")
    add_recipient_scope_options(parser)
    parser.add_argument("--ownership-state-dir", help="private host ownership registry relative to the checkout")
    parser.add_argument("--if-ownership-state", type=binding_digest, help="authorized physical ownership registry fingerprint")
    parser.add_argument("--rb-path", help="executable relative to the checkout, default rb on PATH")
    parser.add_argument("--max-used-percent", type=positive_integer,
                        help="memory cap for the scheduling pass")
    parser.add_argument("--automatic-peer-launch", action="store_true",
                        help="prepare and deliver managed peer launch offers with grants")
    parser.add_argument("--after", help="resume the coordinator inbox pass after this cursor")
    parser.add_argument("--check-in-at", type=offset_timestamp, help="time of the check-in with an explicit UTC offset")
    args = parser.parse_args(argv)
    if not args.status and not all((args.mailbox, args.mailbox_state_dir, args.binding, args.allow_role)):
        parser.error("mailbox operations require --mailbox, --mailbox-state-dir, --binding and --allow-role")
    recipient_options = (args.recipient_mailbox, args.recipient_state_dir, args.recipient_binding)
    has_recipient_options = any(option is not None for option in recipient_options)
    check_in = args.arm_grant_check_in or args.cancel_grant_check_in or args.inspect_grant_check_in
    if (args.inspect_grant_wake or check_in or has_recipient_options) and not all(recipient_options):
        operation_name = "grant check-in" if check_in else "wake inspection"
        parser.error(f"{operation_name} requires --recipient-mailbox, --recipient-state-dir and --recipient-binding")
    if not (args.inspect_grant_wake or check_in or args.watch or args.verify_scope) and has_recipient_options:
        parser.error("recipient mailbox options require wake inspection, grant check-in, --watch or --verify-scope")
    if bool(args.arm_grant_check_in) != (args.check_in_at is not None):
        parser.error("--arm-grant-check-in requires --check-in-at, which is only valid when arming")
    if args.ownership_state_dir is not None and not (args.watch or args.verify_scope):
        parser.error("--ownership-state-dir requires --watch or --verify-scope")
    if args.if_ownership_state is not None and args.ownership_state_dir is None:
        parser.error("--if-ownership-state requires --ownership-state-dir")
    if args.verify_scope and args.if_queue is None:
        parser.error("--verify-scope requires --if-queue")
    if args.grant_request is not None and args.if_queue is None:
        parser.error("--grant-request requires --if-queue")
    if args.if_queue is not None and not (args.watch or args.status or args.verify_scope or args.grant_request):
        parser.error("--if-queue requires --watch, --status, --verify-scope or --grant-request")
    if not (args.schedule_once or args.watch or args.grant_request) and args.max_used_percent is not None:
        parser.error("--max-used-percent requires --schedule-once, --grant-request or --watch")
    if args.automatic_peer_launch and (not (args.watch or args.verify_scope) or sys.platform != "darwin"):
        parser.error("--automatic-peer-launch requires --watch or --verify-scope on macOS")
    if not args.intake_once and args.after is not None:
        parser.error("--after requires --intake-once")
    os.umask(0o077)
    try:
        if args.watch:
            watch_dispatcher(args, args.state_dir, read_memory, read_boot, ticks)
            return 0
        if args.status:
            result = dispatch_status(args.state_dir, read_boot, ticks, fingerprint=args.if_queue)
        elif args.verify_scope:
            result = verify_dispatch_scope(args)
        elif args.grant_request is not None:
            with (coordinator_scope(args.state_dir, fingerprint=args.if_queue) as (_, directory),
                  pin_queue_identity() as (verify, store_scope)):
                report = schedule_once(args, args.state_dir, read_memory, read_boot, ticks, verify, store_scope,
                                       selected_request=args.grant_request, expected_scope=directory.check())
                result = {"evaluated_at": int(time.time()), **report}
        elif args.schedule_once or args.intake_once:
            with pin_queue_identity() as (verify, store_scope):
                if args.schedule_once:
                    report = schedule_once(args, args.state_dir, read_memory, read_boot, ticks, verify, store_scope)
                    result = {"evaluated_at": int(time.time()), **report}
                else:
                    result = intake_once(args, args.state_dir, args.after, verify)
        elif args.apply_report:
            result = apply_report(args, args.state_dir)
        elif args.inspect_grant_wake:
            with pin_queue_identity() as (verify, _):
                result = inspect_grant_wake(args, args.state_dir, verify)
        elif check_in:
            with pin_queue_identity() as (verify, _):
                result = grant_check_in(args, args.state_dir, verify)
        elif args.deliver_grant:
            result = deliver(args, args.state_dir)
        else:
            result = admit(args, args.state_dir)
        print(json.dumps(result, sort_keys=True))
    except OPERATION_ERRORS as error:
        parser.error(str(error))
    return 0


if __name__ == "__main__":
    sys.exit(main())
