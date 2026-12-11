#!/usr/bin/env python3
"""Admit an authorized mailbox request or deliver its exact host grant."""

import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import time
from uuid import UUID

from coordinate_host import (STATE_DIRECTORY, bind_mailbox_request, enrolled_role, holder, identifier,
                             offset_timestamp, positive_integer, queue_database, submit)
from harness_private_store import Directory, ROOT
from mailbox_worktree import local_path, require_ignored_paths, require_named_worktree
from supervise_mailboxes import resolve_reminder_target, unique_fields


REQUEST_TYPE = "reasonbraid.host.request.v1"
GRANT_TYPE = "reasonbraid.host.grant.v1"
REQUIRED_FIELDS = {"type", "duration_seconds", "peak_bytes"}
OPTIONAL_FIELDS = {"earliest", "pausable"}


def message_id(value):
    if not isinstance(value, str) or not re.fullmatch(r"msg_[0-9a-f]{32}", value):
        raise argparse.ArgumentTypeError("expected a canonical mailbox message ID")
    return value


def binding_digest(value):
    if not re.fullmatch(r"[0-9a-f]{64}", value):
        raise argparse.ArgumentTypeError("expected the verified mailbox binding digest")
    return value


def read_message(executable, authority, wanted, env):
    command = [str(executable), "mailbox", "inbox", f"--as={authority['role_id']}",
               f"--server={authority['server']}", "--limit=50", "--json"]
    cursors = set()
    next_cursor = None
    deadline = time.monotonic() + 15
    while True:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise ValueError("Coordinator inbox inspection timed out.")
        cursor_arg = [] if next_cursor is None else [f"--after={next_cursor}"]
        result = subprocess.run([*command, *cursor_arg], cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=remaining)
        if result.returncode != 0:
            raise ValueError("Could not read the pinned coordinator mailbox.")
        try:
            page = json.loads(result.stdout, object_pairs_hook=unique_fields)
        except ValueError as error:
            raise ValueError("Invalid coordinator inbox page.") from error
        if (not isinstance(page, dict) or not isinstance(page.get("messages"), list)
                or "next" not in page or any(not isinstance(row, dict) for row in page["messages"])):
            raise ValueError("Invalid coordinator inbox page.")
        matching = [row for row in page["messages"] if row.get("message_id") == wanted]
        if len(matching) > 1:
            raise ValueError("The coordinator inbox returned duplicate message IDs.")
        if matching:
            return matching[0]
        next_cursor = page["next"]
        if next_cursor is None:
            raise ValueError("The request is absent from the pinned coordinator mailbox.")
        if (not isinstance(next_cursor, str) or not 1 <= len(next_cursor) <= 4096
                or "\0" in next_cursor or next_cursor in cursors):
            raise ValueError("Invalid coordinator inbox cursor.")
        cursors.add(next_cursor)


def request_terms(message, wanted, allowed):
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
    if (not isinstance(data, dict) or not REQUIRED_FIELDS <= data.keys() <= REQUIRED_FIELDS | OPTIONAL_FIELDS
            or data["type"] != REQUEST_TYPE or type(data["duration_seconds"]) is not int
            or type(data["peak_bytes"]) is not int or type(data.get("pausable", False)) is not bool
            or ("earliest" in data and not isinstance(data["earliest"], str))):
        raise ValueError("Invalid host request type or scheduling fields.")
    return argparse.Namespace(request_id=str(UUID(wanted[4:])), role=sender,
                              duration_seconds=positive_integer(data["duration_seconds"]),
                              peak_bytes=positive_integer(data["peak_bytes"]),
                              earliest=offset_timestamp(data["earliest"]) if "earliest" in data else 0,
                              pausable=data.get("pausable", False))


@contextmanager
def pinned_mailbox(args, operation):
    path = local_path(args.mailbox_state_dir)
    scope = {"role": args.mailbox, "binding": args.binding,
             "state_directory": args.mailbox_state_dir, "working_directory": "."}
    executable = shutil.which("rb")
    if executable is None:
        raise ValueError("Put the rebuilt rb on PATH before using the coordinator mailbox.")
    env = dict(os.environ, REASONBRAID_CLI_STATE=str(path))
    env.pop("REASONBRAID_SERVER", None)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path / "state.json", path / "state.lock")
        with root.walk(path.relative_to(ROOT).as_posix(), private=True) as directory:
            try:
                authority = resolve_reminder_target(scope, (ROOT, root))
            except ValueError as error:
                raise ValueError("The saved coordinator mailbox does not match the pinned binding.") from error
            def recheck():
                require_named_worktree(ROOT, root)
                try:
                    current = resolve_reminder_target(scope, (ROOT, root))
                except ValueError as error:
                    raise ValueError(f"The pinned coordinator mailbox changed during {operation}.") from error
                if not directory.still_named_by(root) or current != authority:
                    raise ValueError(f"The pinned coordinator mailbox changed during {operation}.")

            yield Path(executable).absolute(), authority, env, recheck


def admit(args, state_directory):
    with pinned_mailbox(args, "inbox inspection") as (executable, authority, env, recheck):
        message = read_message(executable, authority, args.message_id, env)
        recheck()
    terms = request_terms(message, args.message_id, set(args.allow_role))
    with queue_database(state_directory, change=True, create=True) as db:
        result = submit(db, terms, int(time.time()))
        bind_mailbox_request(db, terms.request_id, args.message_id, authority)
    return {"source_message": args.message_id, **result}


def send_grant(executable, authority, active, source_message, env):
    remaining = active["expected_end"] - time.time()
    if remaining <= 0:
        raise ValueError("The host grant is overdue and cannot be sent.")
    grant_id = active["grant_id"]
    body = {"type": GRANT_TYPE, "source_message": source_message,
            **{field: active[field] for field in ("request_id", "grant_id", "granted_at", "expected_end")}}
    command = [str(executable), "mailbox", "send", active["role"], f"--as={authority['role_id']}",
               f"--server={authority['server']}", "--kind=other", f"--idempotency-key=host-grant-v1-{grant_id}", "--json"]
    try:
        result = subprocess.run(command, cwd=ROOT, env=env, input=json.dumps(body, sort_keys=True),
                                capture_output=True, text=True, timeout=min(remaining, 10))
        receipt = json.loads(result.stdout, object_pairs_hook=unique_fields) if result.returncode == 0 else None
        if (not isinstance(receipt, dict) or receipt.get("sender_id") != authority["role_id"]
                or receipt.get("recipient_role") != active["role"] or receipt.get("kind") != "other"
                or "reply_to" not in receipt or receipt["reply_to"] is not None):
            raise ValueError("The receipt did not match the grant notice.")
        return message_id(receipt.get("message_id")), receipt.get("replayed") is True
    except (OSError, ValueError, argparse.ArgumentTypeError, subprocess.SubprocessError) as error:
        raise ValueError("Grant notice delivery is unconfirmed. Retry the same grant.") from error


def deliver(args, state_directory):
    with (pinned_mailbox(args, "grant delivery") as (executable, authority, env, recheck),
          queue_database(state_directory, change=True) as db):
        active = None if db is None else holder(db)
        if active is None or active["grant_id"] != args.deliver_grant:
            raise ValueError("The exact host grant is no longer current.")
        if active["role"] not in args.allow_role:
            raise ValueError("The holder is outside the configured host queue allowlist.")
        source = db.execute("SELECT * FROM mailbox_requests WHERE request_id = ?",
                            (active["request_id"],)).fetchone()
        if (source is None or source["mailbox_binding"] != authority["binding"]
                or source["coordinator_role"] != authority["role_id"] or source["tenant_id"] != authority["tenant_id"]):
            raise ValueError("The host grant has no verified source in the pinned coordinator mailbox.")
        recheck()
        notice_id = source["notice_message_id"]
        replayed = True
        if notice_id is None:
            notice_id, replayed = send_grant(executable, authority, active, source["message_id"], env)
            recheck()
            db.execute("UPDATE mailbox_requests SET notice_message_id = ? WHERE request_id = ?",
                       (notice_id, active["request_id"]))
        return {"grant_id": active["grant_id"], "source_message": source["message_id"],
                "notice_message": notice_id, "replayed": replayed}


def main(argv=None, *, state_directory=STATE_DIRECTORY):
    parser = argparse.ArgumentParser(description=__doc__)
    operation = parser.add_mutually_exclusive_group(required=True)
    operation.add_argument("message_id", nargs="?", type=message_id, help="admit the exact inbox message")
    operation.add_argument("--deliver-grant", type=identifier, help="deliver the exact current grant")
    parser.add_argument("--mailbox", required=True, help="saved coordinator mailbox name")
    parser.add_argument("--mailbox-state-dir", required=True, help="private saved state relative to the checkout")
    parser.add_argument("--binding", required=True, type=binding_digest, help="exact verified coordinator mailbox binding")
    parser.add_argument("--allow-role", required=True, action="append", type=enrolled_role,
                        help="canonical role approved for host windows, repeat for more roles")
    args = parser.parse_args(argv)
    os.umask(0o077)
    try:
        run = deliver if args.deliver_grant else admit
        print(json.dumps(run(args, state_directory), sort_keys=True))
    except (OSError, ValueError, argparse.ArgumentTypeError, sqlite3.Error, subprocess.SubprocessError) as error:
        parser.error(str(error))
    return 0


if __name__ == "__main__":
    sys.exit(main())
