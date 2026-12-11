#!/usr/bin/env python3
"""Admit an authorized mailbox request into the durable host queue."""

import argparse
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

from coordinate_host import (STATE_DIRECTORY, bind_mailbox_request, enrolled_role, offset_timestamp,
                             positive_integer, queue_database, submit)
from harness_private_store import Directory, ROOT
from mailbox_worktree import local_path, require_ignored_paths, require_named_worktree
from supervise_mailboxes import resolve_reminder_target, unique_fields


REQUEST_TYPE = "reasonbraid.host.request.v1"
REQUIRED_FIELDS = {"type", "duration_seconds", "peak_bytes"}
OPTIONAL_FIELDS = {"earliest", "pausable"}


def message_id(value):
    if not re.fullmatch(r"msg_[0-9a-f]{32}", value):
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


def admit(args, state_directory):
    path = local_path(args.mailbox_state_dir)
    scope = {"role": args.mailbox, "binding": args.binding,
             "state_directory": args.mailbox_state_dir, "working_directory": "."}
    executable = shutil.which("rb")
    if executable is None:
        raise ValueError("Put the rebuilt rb on PATH before admitting a mailbox request.")
    env = dict(os.environ, REASONBRAID_CLI_STATE=str(path))
    env.pop("REASONBRAID_SERVER", None)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path / "state.json", path / "state.lock")
        with root.walk(path.relative_to(ROOT).as_posix(), private=True) as directory:
            try:
                authority = resolve_reminder_target(scope, (ROOT, root))
            except ValueError as error:
                raise ValueError("The saved coordinator mailbox does not match the pinned binding.") from error
            message = read_message(Path(executable).absolute(), authority, args.message_id, env)
            require_named_worktree(ROOT, root)
            try:
                current = resolve_reminder_target(scope, (ROOT, root))
            except ValueError as error:
                raise ValueError("The pinned coordinator mailbox changed during inbox inspection.") from error
            if not directory.still_named_by(root) or current != authority:
                raise ValueError("The pinned coordinator mailbox changed during inbox inspection.")
    terms = request_terms(message, args.message_id, set(args.allow_role))
    with queue_database(state_directory, change=True, create=True) as db:
        result = submit(db, terms, int(time.time()))
        bind_mailbox_request(db, terms.request_id, args.message_id, authority)
    return {"source_message": args.message_id, **result}


def main(argv=None, *, state_directory=STATE_DIRECTORY):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("message_id", type=message_id)
    parser.add_argument("--mailbox", required=True, help="saved coordinator mailbox name")
    parser.add_argument("--mailbox-state-dir", required=True, help="private saved state relative to the checkout")
    parser.add_argument("--binding", required=True, type=binding_digest, help="exact verified coordinator mailbox binding")
    parser.add_argument("--allow-role", required=True, action="append", type=enrolled_role,
                        help="canonical role allowed to submit, repeat for additional approved roles")
    args = parser.parse_args(argv)
    os.umask(0o077)
    try:
        print(json.dumps(admit(args, state_directory), sort_keys=True))
    except (OSError, ValueError, argparse.ArgumentTypeError, sqlite3.Error, subprocess.SubprocessError) as error:
        parser.error(str(error))
    return 0


if __name__ == "__main__":
    sys.exit(main())
