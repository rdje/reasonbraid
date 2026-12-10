"""Persist verified host mailbox assessments on the repository volume."""

from contextlib import contextmanager
import fcntl
from hashlib import sha256
import json
import os
from pathlib import Path
import re
from uuid import uuid4

from harness_private_store import MAX_BYTES, validate
from mailbox_worktree import require_ignored_paths, require_named_worktree, worktree_directory, worktree_root


LEDGER = "mailbox-compliance.json"
LOCK = "mailbox-compliance.lock"
SCOPE_FIELDS = ("role", "working_directory", "state_directory")
STATES = {"healthy", "intentional_exit", "host_attention", "reminder_candidate"}
RECORD_FIELDS = {*SCOPE_FIELDS, "compliance", "observed_at_ns", "session_key", "episode_started_at_ns"}
OPTIONAL_RECORD_FIELDS = {"pending_reminder", "last_delivery"}
REMINDER_FIELDS = {"idempotency_key", "reserved_at_ns", "retry_at_ns"}
BOUND_REMINDER_FIELDS = REMINDER_FIELDS | {"sender_key"}
DELIVERY_FIELDS = {"count", "message_id", "confirmed_at_ns", "next_notice_at_ns"}
KEY = re.compile(r"[0-9a-f]{64}")


def verify_storage_paths(state_path, *other_paths, worktree=None):
    with worktree_directory(state_path, worktree) as state_directory:
        identity = os.fstat(state_directory.fd)
        for path in other_paths:
            if path is not None and path.name.casefold() in {LEDGER, LOCK}:
                with worktree_directory(path.parent, worktree) as parent:
                    if os.path.samestat(identity, os.fstat(parent.fd)):
                        raise ValueError("Keep the mailbox catalog and report separate from compliance state.")


def unique_state_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("Duplicate field in mailbox compliance state.")
    return fields


def valid_time(value, latest):
    return type(value) is int and 0 < value <= latest


def valid_message_id(value):
    return isinstance(value, str) and 0 < len(value.encode("utf-8")) <= 1024 and "\0" not in value


def reminder_key(binding, record):
    episode = f'{binding}:{record["session_key"]}:{record["episode_started_at_ns"]}'
    previous = record.get("last_delivery")
    if previous is not None:
        episode += f':{previous["count"] + 1}'
    return sha256(episode.encode()).hexdigest()


def validate_record(binding, record, latest):
    if (not KEY.fullmatch(binding) or not isinstance(record, dict)
            or not RECORD_FIELDS <= record.keys() <= RECORD_FIELDS | OPTIONAL_RECORD_FIELDS):
        raise ValueError("Invalid mailbox compliance record.")
    if any(not isinstance(record[field], str) or not record[field] or "\0" in record[field] for field in SCOPE_FIELDS):
        raise ValueError("Invalid scope in mailbox compliance state.")
    for field in ("working_directory", "state_directory"):
        path = Path(record[field])
        if path.is_absolute() or ".." in path.parts:
            raise ValueError("Mailbox compliance scopes must be repository-relative.")
    assessment = record["compliance"]
    if (not isinstance(assessment, dict) or set(assessment) != {"state", "reason"}
            or not isinstance(assessment["state"], str) or assessment["state"] not in STATES
            or not isinstance(assessment["reason"], str) or not assessment["reason"]):
        raise ValueError("Invalid mailbox compliance assessment.")
    observed = record["observed_at_ns"]
    episode = record["episode_started_at_ns"]
    session_key = record["session_key"]
    if not valid_time(observed, latest) or (episode is not None and not valid_time(episode, observed)):
        raise ValueError("Invalid observation time in mailbox compliance state.")
    if session_key is not None and (not isinstance(session_key, str) or not KEY.fullmatch(session_key)):
        raise ValueError("Invalid session key in mailbox compliance state.")
    if episode is not None and session_key is None:
        raise ValueError("A mailbox compliance episode requires a verified session key.")
    delivery = record.get("last_delivery")
    if delivery is not None and (
        episode is None or not isinstance(delivery, dict) or set(delivery) != DELIVERY_FIELDS
        or type(delivery["count"]) is not int or delivery["count"] <= 0
        or not valid_message_id(delivery["message_id"])
        or type(delivery["confirmed_at_ns"]) is not int or delivery["confirmed_at_ns"] < episode
        or type(delivery["next_notice_at_ns"]) is not int
        or delivery["next_notice_at_ns"] <= delivery["confirmed_at_ns"]
    ):
        raise ValueError("Invalid confirmed mailbox reminder.")
    reminder = record.get("pending_reminder")
    if reminder is not None and (
        episode is None or not isinstance(reminder, dict)
        or not REMINDER_FIELDS <= reminder.keys() <= BOUND_REMINDER_FIELDS
        or reminder["idempotency_key"] != reminder_key(binding, record)
        or not valid_time(reminder["reserved_at_ns"], observed) or reminder["reserved_at_ns"] < episode
        or type(reminder["retry_at_ns"]) is not int or reminder["retry_at_ns"] <= reminder["reserved_at_ns"]
        or ("sender_key" in reminder and (not isinstance(reminder["sender_key"], str)
                                         or not KEY.fullmatch(reminder["sender_key"])))
    ):
        raise ValueError("Invalid pending mailbox reminder.")


def read_state(directory):
    try:
        encoded = directory.read_file(LEDGER, maximum=MAX_BYTES)
    except FileNotFoundError:
        return {"version": 1, "observed_at_ns": 0, "mailboxes": {}}
    state = json.loads(encoded, object_pairs_hook=unique_state_fields)
    if (not isinstance(state, dict) or set(state) != {"version", "observed_at_ns", "mailboxes"}
            or type(state["version"]) is not int or state["version"] != 1
            or type(state["observed_at_ns"]) is not int or state["observed_at_ns"] <= 0
            or not isinstance(state["mailboxes"], dict)):
        raise ValueError("Invalid mailbox compliance state.")
    for binding, record in state["mailboxes"].items():
        validate_record(binding, record, state["observed_at_ns"])
    return state


def update_record(previous, mailbox, expected_key, observed_at_ns):
    assessment = mailbox["compliance"]
    state = assessment["state"]
    session_key = previous.get("session_key")
    episode = previous.get("episode_started_at_ns")
    if state != "host_attention":
        if not isinstance(expected_key, str) or KEY.fullmatch(expected_key) is None:
            raise ValueError("Verified mailbox compliance requires an expected session digest.")
        if state != "reminder_candidate":
            episode = None
        elif episode is None or session_key != expected_key:
            episode = observed_at_ns
        session_key = expected_key
    same_episode = (episode is not None and episode == previous.get("episode_started_at_ns")
                    and session_key == previous.get("session_key"))
    record = {
        **{field: mailbox[field] for field in SCOPE_FIELDS},
        "compliance": assessment,
        "observed_at_ns": observed_at_ns,
        "session_key": session_key,
        "episode_started_at_ns": episode,
        "pending_reminder": previous.get("pending_reminder") if same_episode else None,
    }
    if same_episode and "last_delivery" in previous:
        record["last_delivery"] = previous["last_delivery"]
    return record


def reserve_reminder(binding, record, observed_at_ns, timing):
    if record["compliance"]["state"] != "reminder_candidate":
        return None
    first_delay_ns, retry_interval_ns = timing
    if observed_at_ns < record["episode_started_at_ns"] + first_delay_ns:
        return None
    delivery = record.get("last_delivery")
    if delivery is not None and observed_at_ns < delivery["next_notice_at_ns"]:
        return None
    pending = record["pending_reminder"]
    if pending is None:
        pending = {"idempotency_key": reminder_key(binding, record), "reserved_at_ns": observed_at_ns}
    elif observed_at_ns < pending["retry_at_ns"]:
        return None
    pending = {**pending, "retry_at_ns": observed_at_ns + retry_interval_ns}
    record["pending_reminder"] = pending
    return {"binding": binding, **{field: record[field] for field in SCOPE_FIELDS},
            **{field: pending[field] for field in REMINDER_FIELDS}}


@contextmanager
def locked_state(path, worktree=None):
    with (worktree_root(worktree) as (root_path, root),
          root.walk(path.relative_to(root_path).as_posix(), private=True) as directory):
        require_ignored_paths(worktree, path, path / LEDGER, path / LOCK)
        lock = os.open(LOCK, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                       0o600, dir_fd=directory.fd)
        try:
            validate(lock, directory.device, directory=False, private=True)
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            yield root, directory, read_state(directory)
        finally:
            os.close(lock)


def publish_state(root, directory, state, worktree=None):
    encoded = (json.dumps(state, sort_keys=True) + "\n").encode()
    temporary = f"mailbox-compliance-{uuid4().hex}.pending"
    if worktree is not None:
        require_named_worktree(worktree[0], root)
    directory.create_file(temporary, encoded, maximum=MAX_BYTES)
    try:
        if worktree is not None:
            require_named_worktree(worktree[0], root)
        if not directory.still_named_by(root):
            raise ValueError("The mailbox compliance directory changed during publication.")
        os.replace(temporary, LEDGER, src_dir_fd=directory.fd, dst_dir_fd=directory.fd)
        os.fsync(directory.fd)
    finally:
        try:
            os.unlink(temporary, dir_fd=directory.fd)
        except FileNotFoundError:
            pass


def record_observations(path, observations, observed_at_ns, *, reminder_timing=None, worktree=None):
    reservations = []
    with locked_state(path, worktree) as (root, directory, state):
        if observed_at_ns <= state["observed_at_ns"]:
            return reservations
        for mailbox, expected_key in observations:
            binding = mailbox["binding"]
            previous = state["mailboxes"].get(binding, {})
            record = update_record(previous, mailbox, expected_key, observed_at_ns)
            if reminder_timing is not None:
                reservation = reserve_reminder(binding, record, observed_at_ns, reminder_timing)
                if reservation is not None:
                    reservations.append(reservation)
            validate_record(binding, record, observed_at_ns)
            state["mailboxes"][binding] = record
        state["observed_at_ns"] = observed_at_ns
        publish_state(root, directory, state, worktree)
    return reservations


@contextmanager
def reminder_dispatch(path, reservation, observed_at_ns, sender_key, session_key, *, worktree=None):
    """Keep the exact current reservation locked through one outbound attempt."""
    with locked_state(path, worktree) as (root, directory, state):
        binding = reservation["binding"]
        record = state["mailboxes"].get(binding, {})
        pending = record.get("pending_reminder")
        if (state["observed_at_ns"] != observed_at_ns or record.get("observed_at_ns") != observed_at_ns
                or record["compliance"]["state"] != "reminder_candidate" or pending is None
                or record["session_key"] != session_key
                or any(record[field] != reservation[field] for field in SCOPE_FIELDS)
                or any(pending[field] != reservation[field] for field in REMINDER_FIELDS)):
            yield "stale_reservation", None
            return
        prior_sender = pending.get("sender_key")
        if prior_sender is not None and prior_sender != sender_key:
            yield "sender_changed", None
            return
        if prior_sender is None:
            pending["sender_key"] = sender_key
            validate_record(binding, record, observed_at_ns)
            publish_state(root, directory, state, worktree)
        if worktree is not None:
            require_named_worktree(worktree[0], root)
        if not directory.still_named_by(root):
            raise ValueError("The mailbox compliance directory changed before delivery.")
        def settle(message_id, confirmed_at_ns):
            previous = record.get("last_delivery")
            confirmed_at_ns = max(confirmed_at_ns, observed_at_ns)
            retry_interval_ns = pending["retry_at_ns"] - observed_at_ns
            record["last_delivery"] = {
                "count": previous["count"] + 1 if previous is not None else 1,
                "message_id": message_id,
                "confirmed_at_ns": confirmed_at_ns,
                "next_notice_at_ns": confirmed_at_ns + retry_interval_ns,
            }
            record["pending_reminder"] = None
            validate_record(binding, record, observed_at_ns)
            publish_state(root, directory, state, worktree)

        yield "ready", settle
