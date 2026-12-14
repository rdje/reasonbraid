#!/usr/bin/env python3
"""Maintain a durable work queue and memory reservations for one host."""

import argparse
from contextlib import ExitStack, closing, contextmanager
from ctypes import byref
from datetime import datetime
import fcntl
import json
import os
from pathlib import Path
import re
import sqlite3
import struct
import subprocess
import sys
import time
from uuid import UUID, uuid4

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from guard_startup_diagnostic import native_memory
from harness_private_store import Directory, ROOT, validate
from harness_process_metrics import Usage, public_api
from mailbox_host_ownership import ownership_fingerprints, volume_identity
from mailbox_worktree import local_path, require_ignored_paths, require_named_worktree


STATE_DIRECTORY = ".project-data/host-coordinator"
DATABASE = "windows.sqlite3"
SIDECARS = tuple(DATABASE + suffix for suffix in ("-journal", "-wal", "-shm"))
MAILBOX_REQUESTS_SCHEMA_VERSION = 2
GRANT_REPORTS_SCHEMA_VERSION = 4
SHARED_GRANTS_SCHEMA_VERSION = 5
PRESSURE_SCHEMA_VERSION = 6
PROTECTED_TURN_SCHEMA_VERSION = 7
MANAGED_LAUNCH_SCHEMA_VERSION = 8
LAUNCH_RECOVERY_SCHEMA_VERSION = 9
LAUNCH_COMPLETION_SCHEMA_VERSION = 10
GRANT_CHECK_IN_SCHEMA_VERSION = 11
GRANT_CHECK_IN_DELIVERY_SCHEMA_VERSION = 12
SCHEMA_VERSION = GRANT_CHECK_IN_DELIVERY_SCHEMA_VERSION
# Existing dispatchers stay on schema 12 until cleanup recovery is ready to roll out.
LAUNCH_CLEANUP_SCHEMA_VERSION = 13
LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION = 14
MAX_SQL_INTEGER = (1 << 63) - 1
DEFAULT_HOST_USED_PERCENT = 86
MAX_HOST_USED_PERCENT = 88
PRESSURE_POLL_SECONDS = 5
PRESSURE_MAX_GAP_SECONDS = 15
UNSAFE_PRESSURE = {"ceiling_exceeded", "native_pressure"}
PRESSURE_WRITER_LOCK = "pressure-writer.lock"
TABLE = """
CREATE TABLE requests (
    position INTEGER PRIMARY KEY,
    request_id TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL,
    duration_seconds INTEGER NOT NULL CHECK(duration_seconds > 0),
    peak_bytes INTEGER NOT NULL CHECK(peak_bytes > 0),
    earliest_at INTEGER NOT NULL CHECK(earliest_at >= 0),
    pausable INTEGER NOT NULL CHECK(pausable IN (0, 1)),
    submitted_at INTEGER NOT NULL,
    cancelled_at INTEGER,
    grant_id TEXT UNIQUE,
    granted_at INTEGER,
    expected_end INTEGER,
    admission TEXT,
    started_at INTEGER,
    released_at INTEGER,
    CHECK((grant_id IS NULL AND granted_at IS NULL AND expected_end IS NULL AND admission IS NULL
             AND started_at IS NULL AND released_at IS NULL)
       OR (grant_id IS NOT NULL AND granted_at IS NOT NULL AND expected_end IS NOT NULL
             AND expected_end > granted_at AND admission IS NOT NULL AND cancelled_at IS NULL)),
    CHECK(cancelled_at IS NULL OR cancelled_at >= submitted_at),
    CHECK(started_at IS NULL OR started_at >= granted_at),
    CHECK(released_at IS NULL OR released_at >= coalesce(started_at, granted_at))
)
"""
MAILBOX_REQUESTS = """
CREATE TABLE mailbox_requests (
    request_id TEXT NOT NULL PRIMARY KEY REFERENCES requests(request_id),
    message_id TEXT NOT NULL UNIQUE,
    mailbox_binding TEXT NOT NULL,
    coordinator_role TEXT NOT NULL,
    tenant_id TEXT NOT NULL
)
"""
MAILBOX_GRANT_REPORTS = """
CREATE TABLE mailbox_grant_reports (
    message_id TEXT NOT NULL PRIMARY KEY,
    grant_id TEXT NOT NULL REFERENCES requests(grant_id),
    action TEXT NOT NULL CHECK(action IN ('start', 'release')),
    UNIQUE(grant_id, action)
)
"""
PRESSURE_OBSERVATION = """
CREATE TABLE pressure_observation (
    slot INTEGER PRIMARY KEY CHECK(slot = 1),
    boot_session TEXT NOT NULL,
    last_tick INTEGER NOT NULL,
    unsafe_since_tick INTEGER,
    report TEXT NOT NULL,
    CHECK(unsafe_since_tick IS NULL OR unsafe_since_tick <= last_tick)
)
"""
PROTECTED_TURN = """
CREATE TABLE protected_turn (
    slot INTEGER PRIMARY KEY CHECK(slot = 1),
    request_id TEXT NOT NULL REFERENCES requests(request_id),
    protected_since INTEGER NOT NULL
)
"""
MANAGED_LAUNCH = """
CREATE TABLE managed_launch (
    grant_id TEXT PRIMARY KEY NOT NULL REFERENCES requests(grant_id),
    claim_id TEXT NOT NULL UNIQUE,
    claimed_at INTEGER NOT NULL,
    observed_pid INTEGER CHECK(observed_pid > 0)
)
"""
LAUNCH_RECOVERY = """
CREATE TABLE launch_recovery (
    grant_id TEXT PRIMARY KEY NOT NULL REFERENCES requests(grant_id),
    claim_id TEXT NOT NULL UNIQUE,
    boot_session TEXT,
    store_scope TEXT NOT NULL,
    launcher_pid INTEGER NOT NULL CHECK(launcher_pid > 0),
    workload_pgid INTEGER CHECK(workload_pgid > 0),
    recovered_at INTEGER,
    CHECK((recovered_at IS NULL) = (workload_pgid IS NULL))
)
"""
LAUNCH_CLEANUP = """
CREATE TABLE launch_cleanup (
    claim_id TEXT NOT NULL REFERENCES managed_launch(claim_id),
    cleanup_id TEXT NOT NULL,
    PRIMARY KEY (claim_id, cleanup_id)
)
"""
GRANT_CHECK_INS = """
CREATE TABLE grant_check_ins (
    grant_id TEXT PRIMARY KEY NOT NULL REFERENCES requests(grant_id),
    recipient_binding TEXT NOT NULL CHECK(length(recipient_binding) = 64),
    session_digest TEXT NOT NULL CHECK(length(session_digest) = 64),
    due_at INTEGER NOT NULL CHECK(due_at >= 0),
    cancelled INTEGER NOT NULL DEFAULT 0 CHECK(cancelled IN (0, 1))
)
"""
HELD = "grant_id IS NOT NULL AND released_at IS NULL"
QUEUED = "grant_id IS NULL AND cancelled_at IS NULL"


def identifier(value):
    try:
        return str(UUID(value))
    except ValueError as error:
        raise argparse.ArgumentTypeError("expected a UUID") from error


def enrolled_role(value):
    if not value.startswith("rol_"):
        raise argparse.ArgumentTypeError("expected a canonical mailbox role ID")
    return "rol_" + identifier(value[4:])


def positive_integer(value):
    try:
        number = int(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError("expected a positive integer") from error
    if not 0 < number <= MAX_SQL_INTEGER:
        raise argparse.ArgumentTypeError("expected a positive integer within the storage range")
    return number


def require_memory_cap(percent):
    if type(percent) is not int or not 1 <= percent <= MAX_HOST_USED_PERCENT:
        raise ValueError(f"--max-used-percent must be between 1 and {MAX_HOST_USED_PERCENT}")


def offset_timestamp(value):
    try:
        moment = datetime.fromisoformat(value)
        if moment.utcoffset() is not None and moment.timestamp() >= 0:
            return int(moment.timestamp())
    except (OSError, OverflowError, ValueError):
        pass
    raise argparse.ArgumentTypeError("expected an ISO 8601 timestamp with an explicit UTC offset")


def check_sidecars(directory):
    for name in SIDECARS:
        try:
            descriptor = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                                 dir_fd=directory.fd)
        except FileNotFoundError:
            continue
        try:
            validate(descriptor, directory.device, directory=False, private=True)
        finally:
            os.close(descriptor)


def add_shared_grants(db):
    db.execute("ALTER TABLE requests ADD COLUMN shared INTEGER NOT NULL DEFAULT 0 CHECK(shared IN (0, 1))")
    db.execute("DROP INDEX one_held_grant")
    db.execute(f"CREATE INDEX held_grants ON requests(position) WHERE {HELD}")
    for event, operation in (("INSERT", "insert"), ("UPDATE OF grant_id, released_at, shared", "update")):
        db.execute(f"""
            CREATE TRIGGER compatible_grant_{operation} BEFORE {event} ON requests
            WHEN NEW.grant_id IS NOT NULL AND NEW.released_at IS NULL
                 AND EXISTS (SELECT 1 FROM requests WHERE {HELD} AND position IS NOT NEW.position
                             AND (shared = 0 OR NEW.shared = 0))
            BEGIN
                SELECT RAISE(ABORT, 'Exclusive host grant conflicts with an active grant.');
            END
        """)


def add_launch_cleanup(db, version):
    if version < LAUNCH_CLEANUP_SCHEMA_VERSION:
        db.execute(LAUNCH_CLEANUP)
    if version < LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION:
        db.execute("ALTER TABLE launch_cleanup ADD COLUMN runner TEXT")
        db.execute("ALTER TABLE launch_cleanup ADD COLUMN workspace TEXT")


@contextmanager
def pin_queue_identity():
    with ExitStack() as ownership:
        pinned = []

        def verify(root_fd, directory_fd, database_fd):
            current = (root_fd, directory_fd, database_fd)
            if not pinned:
                for descriptor in current:
                    reference = os.dup(descriptor)
                    ownership.callback(os.close, reference)
                    pinned.append(reference)
            elif any(not os.path.samestat(os.fstat(reference), os.fstat(descriptor))
                     for reference, descriptor in zip(pinned, current)):
                raise ValueError("The pinned host coordinator store changed.")

        def scope():
            if not pinned:
                raise ValueError("The host coordinator store was not pinned.")
            return json.dumps([(info.st_dev, info.st_ino) for info in map(os.fstat, pinned)])

        yield verify, scope


@contextmanager
def queue_database(state_dir, *, change, create=False, initialize=False, expected_scope=None,
                   check_identity=None, enable_launch_cleanup=False):
    path = local_path(state_dir)
    target_version = LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION if enable_launch_cleanup else SCHEMA_VERSION
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path, path / DATABASE, *(path / name for name in SIDECARS))
        with root.walk(path.relative_to(ROOT).as_posix(), private=True) as directory:
            if expected_scope is not None and not os.path.samestat(expected_scope, directory.check()):
                raise ValueError("The host coordinator directory changed.")
            flags = os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC
            flags |= os.O_RDWR | os.O_CREAT if create else os.O_RDONLY
            try:
                descriptor = os.open(DATABASE, flags, 0o600, dir_fd=directory.fd)
            except FileNotFoundError:
                yield None
                return
            try:
                original = validate(descriptor, directory.device, directory=False, private=True)

                def require_current_database():
                    require_named_worktree(ROOT, root)
                    current = os.stat(DATABASE, dir_fd=directory.fd, follow_symlinks=False)
                    if not directory.still_named_by(root) or not os.path.samestat(original, current):
                        raise ValueError("The host coordinator store changed during the operation.")

                require_current_database()
                if check_identity is not None:
                    check_identity(root.fd, directory.fd, descriptor)
                check_sidecars(directory)
                uri = (path / DATABASE).as_uri() + ("?mode=rw" if change else "?mode=ro")
                with closing(sqlite3.connect(uri, uri=True, isolation_level=None, timeout=2)) as db:
                    db.row_factory = sqlite3.Row
                    db.execute("PRAGMA temp_store = MEMORY")
                    db.execute("PRAGMA foreign_keys = ON")
                    if change:
                        db.execute("PRAGMA synchronous = FULL")
                    db.execute("BEGIN IMMEDIATE" if change else "BEGIN")
                    with db:
                        if check_identity is not None:
                            require_current_database()
                        version = db.execute("PRAGMA user_version").fetchone()[0]
                        original_version = version
                        if version == 0 and not db.execute("SELECT 1 FROM sqlite_schema").fetchone():
                            if create or initialize:
                                db.execute(TABLE)
                                db.execute(f"CREATE UNIQUE INDEX one_held_grant ON requests((1)) WHERE {HELD}")
                                version = 1
                            else:
                                yield None
                                require_current_database()
                                return
                        if not 1 <= version <= LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION:
                            raise ValueError("Unrecognized host coordinator database schema.")
                        if change and version < target_version:
                            if version < MAILBOX_REQUESTS_SCHEMA_VERSION:
                                db.execute(MAILBOX_REQUESTS)
                            if version < 3:
                                db.execute("ALTER TABLE mailbox_requests ADD COLUMN notice_message_id TEXT")
                                db.execute("CREATE UNIQUE INDEX one_grant_notice ON mailbox_requests(notice_message_id) "
                                           "WHERE notice_message_id IS NOT NULL")
                            if version < GRANT_REPORTS_SCHEMA_VERSION:
                                db.execute(MAILBOX_GRANT_REPORTS)
                            if version < SHARED_GRANTS_SCHEMA_VERSION:
                                add_shared_grants(db)
                            if version < PRESSURE_SCHEMA_VERSION:
                                db.execute(PRESSURE_OBSERVATION)
                            if version < PROTECTED_TURN_SCHEMA_VERSION:
                                db.execute(PROTECTED_TURN)
                            if version < MANAGED_LAUNCH_SCHEMA_VERSION:
                                db.execute(MANAGED_LAUNCH)
                            if version < LAUNCH_RECOVERY_SCHEMA_VERSION:
                                db.execute(LAUNCH_RECOVERY)
                            if version < LAUNCH_COMPLETION_SCHEMA_VERSION:
                                db.execute("ALTER TABLE launch_recovery ADD COLUMN exit_code INTEGER")
                            if version < GRANT_CHECK_IN_SCHEMA_VERSION:
                                db.execute(GRANT_CHECK_INS)
                            if version < GRANT_CHECK_IN_DELIVERY_SCHEMA_VERSION:
                                db.execute("ALTER TABLE grant_check_ins ADD COLUMN delivery_message_id TEXT")
                                db.execute("CREATE UNIQUE INDEX one_grant_check_in_delivery "
                                           "ON grant_check_ins(delivery_message_id) WHERE delivery_message_id IS NOT NULL")
                            if enable_launch_cleanup:
                                add_launch_cleanup(db, version)
                            version = target_version
                        if version != original_version:
                            db.execute(f"PRAGMA user_version = {version}")
                        yield db
                        require_current_database()
                    if create:
                        os.fsync(directory.fd)
            finally:
                os.close(descriptor)


def describe(row, now):
    if row is None:
        return None
    result = dict(row)
    result["pausable"] = bool(row["pausable"])
    result["shared"] = bool(result.get("shared", False))
    result["admission"] = None if row["admission"] is None else json.loads(row["admission"])
    if row["released_at"] is not None:
        state = "released"
    elif row["cancelled_at"] is not None:
        state = "cancelled"
    elif row["grant_id"] is None:
        state = "ready" if now >= row["earliest_at"] else "scheduled"
    elif now >= row["expected_end"]:
        state = "overdue"
    else:
        state = "started" if row["started_at"] is not None else "granted"
    if row["started_at"] is not None and row["started_at"] >= row["expected_end"]:
        result["start_observed_after_window"] = True
    return {**result, "state": state}


def held_grants(db):
    return db.execute(f"SELECT * FROM requests WHERE {HELD} ORDER BY position").fetchall()


def request_row(db, request_id):
    return db.execute("SELECT * FROM requests WHERE request_id = ?", (request_id,)).fetchone()


def grant_row(db, grant_id):
    return None if db is None else db.execute("SELECT * FROM requests WHERE grant_id = ?", (grant_id,)).fetchone()


def submit(db, args, now):
    fields = (args.role, args.duration_seconds, args.peak_bytes, args.earliest, args.pausable, args.shared)
    prior = request_row(db, args.request_id)
    if prior is not None:
        saved = tuple(prior[key] for key in ("role", "duration_seconds", "peak_bytes", "earliest_at", "pausable", "shared"))
        if saved != fields:
            raise ValueError("The request ID is already bound to different terms.")
        return {"request": describe(prior, now), "replayed": True}
    if max(now, args.earliest) + args.duration_seconds > MAX_SQL_INTEGER:
        raise ValueError("The requested duration exceeds the timestamp storage range.")
    db.execute("""
        INSERT INTO requests (request_id, role, duration_seconds, peak_bytes, earliest_at, pausable, shared, submitted_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?)
    """, (args.request_id, *fields, now))
    return {"request": describe(request_row(db, args.request_id), now), "replayed": False}


def bind_mailbox_request(db, request_id, message_id, authority):
    source = (message_id, authority["binding"], authority["role_id"], authority["tenant_id"])
    prior = db.execute("""
        SELECT message_id, mailbox_binding, coordinator_role, tenant_id FROM mailbox_requests WHERE request_id = ?
    """, (request_id,)).fetchone()
    if prior is not None:
        if tuple(prior) != source:
            raise ValueError("The request already belongs to a different verified mailbox source.")
        return
    db.execute("""
        INSERT INTO mailbox_requests (request_id, message_id, mailbox_binding, coordinator_role, tenant_id)
        VALUES (?, ?, ?, ?, ?)
    """, (request_id, *source))


def sample_host_memory(read_memory, now, clock):
    try:
        memory = read_memory()
    except (OSError, RuntimeError, ValueError):
        return None
    return {"metric": memory.metric, "used_bytes": memory.used_bytes, "total_bytes": memory.total_bytes,
            "pressure_level": memory.pressure_level, "sampled_at": max(now, int(clock()))}


def parse_swap_usage(raw):
    # Darwin's xsw_usage ABI: three uint64_t byte counts, uint32_t and boolean_t.
    layout = struct.Struct("=QQQII")
    if len(raw) != layout.size:
        raise ValueError("Unexpected macOS swap usage layout.")
    total, available, used, _, _ = layout.unpack(raw)
    if available + used != total:
        raise ValueError("Inconsistent macOS swap byte counts.")
    return {"total_bytes": total, "available_bytes": available, "used_bytes": used}


PAGING_FIELDS = {"Pageouts": "pageouts_bytes", "Swapins": "swapins_bytes", "Swapouts": "swapouts_bytes"}


def parse_paging(output):
    header, _, counters = output.partition("\n")
    match = re.fullmatch(r"Mach Virtual Memory Statistics: \(page size of ([1-9][0-9]*) bytes\)", header)
    if match is None:
        raise ValueError("The macOS page size is unavailable.")
    page_size = int(match[1])
    paging = {"page_size_bytes": page_size}
    for label, field in PAGING_FIELDS.items():
        values = re.findall(rf"^{label}:([^\n]*)$", counters, flags=re.MULTILINE)
        if len(values) != 1 or (count := re.fullmatch(r"\s*([0-9]+)\.", values[0])) is None:
            raise ValueError(f"The macOS {label} counter is unavailable.")
        paging[field] = int(count[1]) * page_size
    return paging


def native_swap():
    def observe(command, parse):
        try:
            result = subprocess.run(command, check=True, stdin=subprocess.DEVNULL, capture_output=True, timeout=1,
                                    env={**os.environ, "LC_ALL": "C"})
            return parse(result.stdout)
        except (OSError, ValueError, subprocess.SubprocessError):
            return None

    if sys.platform != "darwin":
        return {"usage": None, "paging": None}
    return {"usage": observe(["/usr/sbin/sysctl", "-b", "vm.swapusage"], parse_swap_usage),
            "paging": observe(["/usr/bin/vm_stat"], lambda raw: parse_paging(raw.decode("ascii")))}


def native_boot_session():
    if sys.platform != "darwin":
        raise ValueError("The host pressure journal requires a macOS boot session.")
    try:
        result = subprocess.run(["/usr/sbin/sysctl", "-n", "kern.bootsessionuuid"], check=True,
                                stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=2)
        boot = UUID(result.stdout.strip())
        if not boot.int:
            raise ValueError("An empty boot identity is unusable.")
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        raise ValueError("The macOS boot session could not be verified.") from error
    return str(boot)


def saved_pressure(db):
    if db is None or db.execute("PRAGMA user_version").fetchone()[0] < PRESSURE_SCHEMA_VERSION:
        return None
    return db.execute("SELECT boot_session, last_tick, unsafe_since_tick, report FROM pressure_observation WHERE slot = 1").fetchone()


def recent_pressure(row, report, boot_session, tick, now):
    return (row["boot_session"] == boot_session
            and 0 <= tick - row["last_tick"] <= PRESSURE_MAX_GAP_SECONDS * 10**9
            and 0 <= now - report["observed_at"] <= PRESSURE_MAX_GAP_SECONDS)


def paging_delta(current, prior, elapsed_ns):
    if current is None or prior is None or elapsed_ns <= 0 or current["page_size_bytes"] != prior["page_size_bytes"]:
        return None
    change = {field: current[field] - prior[field] for field in PAGING_FIELDS.values()}
    return None if any(value < 0 for value in change.values()) else {"elapsed_ns": elapsed_ns, **change}


def record_pressure(db, report, now, read_boot, ticks, clock):
    boot_session, tick = read_boot(), ticks()
    now = max(now, int(clock()))
    previous = saved_pressure(db)
    prior = json.loads(previous["report"]) if previous is not None else None
    if previous is not None and not recent_pressure(previous, prior, boot_session, tick, now):
        previous = prior = None
    unsafe_since = None
    if report["state"] in UNSAFE_PRESSURE:
        unsafe_since = (previous["unsafe_since_tick"]
                        if previous is not None and previous["unsafe_since_tick"] is not None else tick)
    observation = {**report, "observed_at": now,
                   "unsafe_seconds": (tick - unsafe_since) // 10**9 if unsafe_since is not None else None}
    if (swap := report.get("swap")) is not None:
        delta = (paging_delta(swap["paging"], prior.get("swap", {}).get("paging"), tick - previous["last_tick"])
                 if previous is not None else None)
        observation["swap"] = {**swap, "since_previous": delta}
    db.execute("""
        INSERT INTO pressure_observation (slot, boot_session, last_tick, unsafe_since_tick, report)
        VALUES (1, ?, ?, ?, ?)
        ON CONFLICT(slot) DO UPDATE SET boot_session = excluded.boot_session, last_tick = excluded.last_tick,
            unsafe_since_tick = excluded.unsafe_since_tick, report = excluded.report
    """, (boot_session, tick, unsafe_since, json.dumps(observation)))
    return observation


def last_pressure(db, read_boot, ticks, clock):
    retained = saved_pressure(db)
    if retained is None:
        return {"fresh": False, "observation": None}
    observation = json.loads(retained["report"])
    try:
        fresh = recent_pressure(retained, observation, read_boot(), ticks(), int(clock()))
    except (OSError, ValueError):
        fresh = False
    return {"fresh": fresh, "observation": observation}


def describe_pressure(db, max_used_percent, now, memory, *, swap=None):
    require_memory_cap(max_used_percent)
    active = [] if db is None else held_grants(db)
    report = {"max_used_percent": max_used_percent, "host_ceiling_percent": MAX_HOST_USED_PERCENT,
              "reserved_peak_bytes": sum(row["peak_bytes"] for row in active)}
    if swap is not None:
        report["swap"] = swap
    if memory is None:
        return {**report, "state": "memory_unavailable", "holders": [describe(row, now) for row in active]}
    measured = memory["used_bytes"]
    total = memory["total_bytes"]
    projected = measured + report["reserved_peak_bytes"]
    remaining = max(0, max_used_percent * total // 100 - projected)
    if 100 * measured > MAX_HOST_USED_PERCENT * total:
        state = "ceiling_exceeded"
    elif memory["pressure_level"] != 1:
        state = "native_pressure"
    elif remaining == 0:
        state = "no_admission_headroom"
    else:
        state = "within_budget"
    return {**report, "state": state, "memory": memory, "projected_used_bytes": projected,
            "remaining_budget_bytes": remaining, "holders": [describe(row, memory["sampled_at"]) for row in active]}


def coordinator_directory_fingerprint(root, directory):
    volume = volume_identity((ROOT, root))
    identities = tuple((info.st_dev, info.st_ino) for info in (root.check(), directory.check()))
    return ownership_fingerprints(volume, *identities)[0]


@contextmanager
def coordinator_scope(state_dir, *files, description="coordinator", fingerprint=None):
    path = local_path(state_dir)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path, *(path / name for name in files))
        with root.walk(path.relative_to(ROOT).as_posix(), private=True) as directory:
            if fingerprint is not None and coordinator_directory_fingerprint(root, directory) != fingerprint:
                raise ValueError(f"The {description}'s directory does not match the authorized queue fingerprint.")
            require_named_worktree(ROOT, root)
            if not directory.still_named_by(root):
                raise ValueError(f"The {description}'s directory changed.")
            yield root, directory


def enable_cleanup_on_idle_queue(state_dir, fingerprint):
    with coordinator_scope(state_dir, DATABASE, fingerprint=fingerprint) as (_, directory):
        with queue_database(state_dir, change=True, expected_scope=directory.check()) as db:
            if db is None:
                raise ValueError("The authorized coordinator queue is not initialized.")
            version = db.execute("PRAGMA user_version").fetchone()[0]
            replayed = version == LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION
            if not replayed:
                if held_grants(db):
                    raise ValueError("Release held grants before enabling coordinator cleanup tracking.")
                add_launch_cleanup(db, version)
                db.execute(f"PRAGMA user_version = {LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION}")
    return {"state": "enabled", "schema_version": LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION,
            "queue_fingerprint": fingerprint, "replayed": replayed}


@contextmanager
def coordinator_writer(state_dir, lock_name, description, *, fingerprint=None):
    with coordinator_scope(state_dir, lock_name, description=description, fingerprint=fingerprint) as (root, directory):
        flags = os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC
        descriptor = os.open(lock_name, flags, 0o600, dir_fd=directory.fd)
        try:
            original = validate(descriptor, directory.device, directory=False, private=True)
            try:
                fcntl.flock(descriptor, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError as error:
                raise ValueError(f"A {description} already owns this coordinator store.") from error

            def require_current_writer():
                require_named_worktree(ROOT, root)
                current = os.stat(lock_name, dir_fd=directory.fd, follow_symlinks=False)
                if not directory.still_named_by(root) or not os.path.samestat(original, current):
                    raise ValueError(f"The {description}'s directory or lock changed.")

            require_current_writer()
            yield require_current_writer, directory
        finally:
            os.close(descriptor)


def pressure_health(state_dir, fingerprint, read_boot, ticks, clock):
    with coordinator_scope(state_dir, DATABASE, PRESSURE_WRITER_LOCK, fingerprint=fingerprint) as (root, directory):
        with queue_database(state_dir, change=False, expected_scope=directory.check()) as db:
            saved = last_pressure(db, read_boot, ticks, clock)
        require_named_worktree(ROOT, root)
        if not directory.still_named_by(root):
            raise ValueError("The coordinator directory changed during pressure health inspection.")
        observation = saved["observation"]
        return {"fresh": saved["fresh"], "observed_at": None if observation is None else observation["observed_at"]}


def maintain_pressure(state_dir, max_used_percent, watch, read_memory, read_swap, read_boot, ticks, clock,
                      *, fingerprint=None):
    previous_state = None
    writer = coordinator_writer(state_dir, PRESSURE_WRITER_LOCK, "pressure writer", fingerprint=fingerprint)
    with writer as (require_current_writer, directory):
        scope = directory.check()
        while True:
            require_current_writer()
            swap = read_swap()
            with queue_database(state_dir, change=True, create=True, expected_scope=scope) as db:
                require_current_writer()
                now = int(clock())
                memory = sample_host_memory(read_memory, now, clock)
                report = describe_pressure(db, max_used_percent, now, memory, swap=swap)
                observation = record_pressure(db, report, now, read_boot, ticks, clock)
                require_current_writer()
            state = observation["state"]
            if state != previous_state:
                print(json.dumps({"evaluated_at": max(now, int(clock())), **observation}, sort_keys=True), flush=True)
            if not watch:
                return 0
            previous_state = state
            time.sleep(PRESSURE_POLL_SECONDS)


def next_candidate(db, now, peak_limit=MAX_SQL_INTEGER, *, spare_peak=None, duration_limit=None,
                   minimum_duration=1, excluded_roles=()):
    return db.execute(f"""
        WITH peer_heads AS (
            SELECT min(position) AS position
            FROM requests WHERE {QUEUED} AND earliest_at <= ? AND peak_bytes <= ? GROUP BY role
        ), peer_service AS (
            SELECT role, max(granted_at) AS latest_grant, count(*) AS grants
            FROM requests WHERE grant_id IS NOT NULL GROUP BY role
        )
        SELECT requests.* FROM peer_heads JOIN requests USING (position)
        LEFT JOIN peer_service ON peer_service.role = requests.role
        WHERE (? IS NULL OR (requests.shared = 1 AND requests.peak_bytes <= ?
                            AND requests.duration_seconds BETWEEN ? AND ?))
          AND NOT EXISTS (SELECT 1 FROM json_each(?) WHERE value = requests.role)
        ORDER BY max(requests.submitted_at, coalesce(peer_service.latest_grant, 0)),
                 coalesce(peer_service.grants, 0), requests.position
        LIMIT 1
    """, (now, peak_limit, spare_peak, spare_peak, minimum_duration, duration_limit,
          json.dumps(tuple(excluded_roles)))).fetchone()


def saved_turn(db):
    if db.execute("PRAGMA user_version").fetchone()[0] < PROTECTED_TURN_SCHEMA_VERSION:
        return None
    row = db.execute("SELECT request_id, protected_since FROM protected_turn WHERE slot = 1").fetchone()
    return dict(row) if row is not None else None


def retain_turn(db, existing, candidate, now):
    if existing is not None:
        return existing
    request_id = candidate["request_id"]
    db.execute("INSERT INTO protected_turn (slot, request_id, protected_since) VALUES (1, ?, ?)", (request_id, now))
    return {"request_id": request_id, "protected_since": now}


def clear_turn(db, request_id):
    db.execute("DELETE FROM protected_turn WHERE request_id = ?", (request_id,))


def describe_wait(active, now, reason, minimum_release_bytes):
    reservations = [
        {"grant_id": row["grant_id"], "role": row["role"], "peak_bytes": row["peak_bytes"],
         "expected_end": row["expected_end"], "overdue": row["expected_end"] <= now}
        for row in active
    ]
    forecast = None
    if minimum_release_bytes is not None:
        remaining = minimum_release_bytes
        release_ids = []
        upcoming = sorted((row for row in reservations if not row["overdue"]), key=lambda row: row["expected_end"])
        for row in upcoming:
            release_ids.append(row["grant_id"])
            remaining -= row["peak_bytes"]
            if remaining <= 0:
                forecast = {"at": row["expected_end"], "release_grant_ids": release_ids}
                break
    return {"reason": reason, "reservations": reservations, "minimum_release_bytes": minimum_release_bytes,
            "forecast": forecast}


def grant_memory(memory, reserved_peak, peak, max_used_percent, managed_execution):
    evidence = {**memory, "projected_used_bytes": memory["used_bytes"] + reserved_peak + peak,
                "reserved_peak_bytes": reserved_peak, "max_used_percent": max_used_percent}
    if managed_execution:
        evidence["trusted_launcher_required"] = True
    return evidence


def record_grant(db, candidate, sampled_at, evidence):
    expected_end = sampled_at + candidate["duration_seconds"]
    if expected_end > MAX_SQL_INTEGER:
        raise ValueError("The requested duration exceeds the timestamp storage range.")
    db.execute("UPDATE requests SET grant_id = ?, granted_at = ?, expected_end = ?, admission = ? WHERE request_id = ?",
               (str(uuid4()), sampled_at, expected_end, json.dumps(evidence), candidate["request_id"]))
    return describe(request_row(db, candidate["request_id"]), sampled_at)


def grant_selected(db, request_id, max_used_percent, now, read_memory, clock, can_assign):
    """Select authenticated work explicitly without altering the ordinary queue order."""
    require_memory_cap(max_used_percent)
    candidate = None if db is None else request_row(db, request_id)
    if candidate is None or not can_assign(candidate):
        return {"decision": "held", "reason": "request_outside_scope"}
    request = describe(candidate, now)
    if request["state"] in {"granted", "started"}:
        return {"decision": "already_granted", "request": request}
    if request["state"] != "ready":
        return {"decision": "held", "reason": "request_not_ready", "request": request}

    active = held_grants(db)
    if active and (not active[0]["shared"] or not candidate["shared"]):
        return {"decision": "held", "reason": "exclusive", "request": request}
    memory = sample_host_memory(read_memory, now, clock)
    if memory is None:
        return {"decision": "memory_unavailable", "request": request}
    if memory["pressure_level"] != 1:
        return {"decision": "memory_pressure", "request": request, "memory": memory}
    reserved_peak = sum(row["peak_bytes"] for row in active)
    evidence = grant_memory(memory, reserved_peak, candidate["peak_bytes"], max_used_percent, True)
    if 100 * evidence["projected_used_bytes"] > max_used_percent * memory["total_bytes"]:
        return {"decision": "insufficient_headroom", "request": request, "memory": evidence}

    evidence["operator_selected"] = True
    granted = record_grant(db, candidate, memory["sampled_at"], evidence)
    clear_turn(db, request_id)
    result = {"decision": "granted", "request": granted, "memory": evidence}
    if (protected := saved_turn(db)) is not None:
        result["protection"] = protected
    return result


HEADROOM_BACKFILL_SECONDS = 300
PROLONGED_BACKFILL_SECONDS = 3600


def measured_backfill_limits(db, protected, sampled_at):
    since = protected["protected_since"]
    used = db.execute("""
        SELECT DISTINCT role, json_extract(admission, '$.managed_overlap.prolonged_wait') AS prolonged
        FROM requests
        WHERE granted_at >= ?
          AND json_extract(admission, '$.managed_overlap.protected_request_id') = ?
          AND json_extract(admission, '$.managed_overlap.protected_since') = ?
          AND json_extract(admission, '$.managed_overlap.basis') = 'measured_memory'
    """, (since, protected["request_id"], since)).fetchall()
    if sampled_at - since < HEADROOM_BACKFILL_SECONDS:
        return None if used else (1, HEADROOM_BACKFILL_SECONDS, ())
    # The initial short window is shared by the queue. A prolonged window
    # uses only the granted role's allowance for this exact protected turn.
    served_roles = sorted(row["role"] for row in used if row["prolonged"] == 1)
    minimum = HEADROOM_BACKFILL_SECONDS + 1 if used else 1
    return minimum, PROLONGED_BACKFILL_SECONDS, served_roles


def bounded_overlap(db, report, memory, max_used_percent, reserved_peak, can_assign, managed_execution):
    if memory is None or memory["pressure_level"] != 1 or "protection" not in report:
        return report
    peak_limit = max_used_percent * memory["total_bytes"] // 100
    spare_peak = peak_limit - memory["used_bytes"] - reserved_peak
    if spare_peak <= 0:
        return report

    sampled_at = memory["sampled_at"]
    protected = report["protection"]
    forecast = report["wait"]["forecast"]
    excluded_roles = ()
    if forecast is None:
        if reserved_peak or report["wait"]["reason"] != "measured_memory":
            return report
        limits = measured_backfill_limits(db, protected, sampled_at)
        if limits is None:
            return report
        minimum_duration, duration_limit, excluded_roles = limits
        releases = []
    else:
        minimum_duration, duration_limit = 1, forecast["at"] - sampled_at - 1
        releases = forecast["release_grant_ids"]
    if duration_limit < minimum_duration:
        return report
    candidate = next_candidate(db, sampled_at, min(peak_limit, MAX_SQL_INTEGER),
                               spare_peak=min(spare_peak, MAX_SQL_INTEGER), duration_limit=duration_limit,
                               minimum_duration=minimum_duration, excluded_roles=excluded_roles)
    if candidate is None or (can_assign is not None and not can_assign(candidate)):
        return report
    overlap = {"protected_request_id": protected["request_id"], "finish_before": sampled_at + duration_limit + 1,
               "release_grant_ids": releases}
    if forecast is None:
        overlap.update(basis="measured_memory", protected_since=protected["protected_since"])
        if candidate["duration_seconds"] > HEADROOM_BACKFILL_SECONDS:
            overlap["prolonged_wait"] = True
        else:
            overlap["finish_before"] = sampled_at + HEADROOM_BACKFILL_SECONDS + 1
    evidence = {**grant_memory(memory, reserved_peak, candidate["peak_bytes"], max_used_percent, managed_execution),
                "managed_overlap": overlap}
    result = {"decision": "granted", "request": record_grant(db, candidate, sampled_at, evidence),
              "memory": evidence, "protection": report["protection"], "protected_wait": report["wait"]}
    if "infeasible" in report:
        result["infeasible"] = report["infeasible"]
    return result


def grant(db, max_used_percent, now, read_memory, clock, *, managed_overlap=False, can_assign=None,
          managed_execution=False):
    require_memory_cap(max_used_percent)
    if db is None:
        return {"decision": "no_waiting_request"}
    active = held_grants(db)
    reserved_peak = sum(row["peak_bytes"] for row in active)
    held_exclusive = bool(active and not active[0]["shared"])
    protected = saved_turn(db)
    if protected is None:
        candidate = next_candidate(db, now)
    else:
        candidate = request_row(db, protected["request_id"])
        if candidate["earliest_at"] > now:
            return {"decision": "waiting_for_earliest", "earliest_at": candidate["earliest_at"],
                    "protection": protected}
    if candidate is not None and can_assign is not None and not can_assign(candidate):
        return {"decision": "queue_scope_hold"}
    memory = sample_host_memory(read_memory, now, clock) if candidate is not None else None
    details = {}
    if memory is not None:
        peak_limit = min(MAX_SQL_INTEGER, max_used_percent * memory["total_bytes"] // 100)
        infeasible = db.execute(f"""
            SELECT request_id, role, peak_bytes FROM requests
            WHERE {QUEUED} AND earliest_at <= ? AND peak_bytes > ? ORDER BY position
        """, (now, peak_limit)).fetchall()
        if infeasible:
            details["infeasible"] = {"max_peak_bytes": peak_limit, "requests": [dict(row) for row in infeasible]}
            previous = candidate
            infeasible_turn = protected is not None and candidate["peak_bytes"] > peak_limit
            if protected is None or infeasible_turn:
                candidate = next_candidate(db, now, peak_limit)
                if candidate is not None and can_assign is not None and not can_assign(candidate):
                    return {"decision": "queue_scope_hold"}
            if infeasible_turn:
                clear_turn(db, protected["request_id"])
                protected = None
            if candidate is None and not held_exclusive:
                return {**details, "decision": "peak_exceeds_budget", "request": describe(previous, now),
                        "holders": [describe(row, now) for row in active]}
    if protected is not None:
        details["protection"] = protected
    if active and (held_exclusive or candidate is None or not candidate["shared"]):
        report = {**details, "decision": "held", "request": describe(active[0], now),
                  "holders": [describe(row, now) for row in active]}
        observed_at = memory["sampled_at"] if memory is not None else now
        if candidate is not None:
            report["waiting_request"] = describe(candidate, now)
            if memory is not None:
                report["protection"] = retain_turn(db, protected, candidate, observed_at)
        if held_exclusive or candidate is not None:
            report["wait"] = describe_wait(active, observed_at, "exclusive", reserved_peak)
        if managed_overlap and not held_exclusive and candidate is not None:
            return bounded_overlap(db, report, memory, max_used_percent, reserved_peak, can_assign, managed_execution)
        return report
    if candidate is None:
        next_time = db.execute(f"SELECT min(earliest_at) FROM requests WHERE {QUEUED}").fetchone()[0]
        return {"decision": "no_waiting_request"} if next_time is None else {
            "decision": "waiting_for_earliest", "earliest_at": next_time,
        }
    if memory is None:
        return {**details, "decision": "memory_unavailable", "request": describe(candidate, now)}
    sampled_at = memory["sampled_at"]
    evidence = grant_memory(memory, reserved_peak, candidate["peak_bytes"], max_used_percent, managed_execution)
    if memory["pressure_level"] != 1:
        return {**details, "decision": "memory_pressure", "request": describe(candidate, now), "memory": evidence}
    if 100 * evidence["projected_used_bytes"] > max_used_percent * memory["total_bytes"]:
        remaining = max_used_percent * memory["total_bytes"] // 100 - memory["used_bytes"] - candidate["peak_bytes"]
        if remaining < 0:
            wait = describe_wait(active, sampled_at, "measured_memory", None)
        else:
            wait = describe_wait(active, sampled_at, "reserved_capacity", reserved_peak - remaining)
        details["protection"] = retain_turn(db, protected, candidate, sampled_at)
        report = {**details, "decision": "insufficient_headroom", "request": describe(candidate, now),
                  "memory": evidence, "wait": wait}
        if managed_overlap:
            return bounded_overlap(db, report, memory, max_used_percent, reserved_peak, can_assign, managed_execution)
        return report
    admitted = record_grant(db, candidate, sampled_at, evidence)
    if protected is not None:
        clear_turn(db, protected["request_id"])
        del details["protection"]
    return {**details, "decision": "granted", "request": admitted, "memory": evidence}


def managed_launch(db, grant_id):
    if db is None or db.execute("PRAGMA user_version").fetchone()[0] < MANAGED_LAUNCH_SCHEMA_VERSION:
        return None
    return db.execute("SELECT * FROM managed_launch WHERE grant_id = ?", (grant_id,)).fetchone()


def launch_recovery(db, grant_id):
    if db is None or db.execute("PRAGMA user_version").fetchone()[0] < LAUNCH_RECOVERY_SCHEMA_VERSION:
        return None
    return db.execute("SELECT * FROM launch_recovery WHERE grant_id = ?", (grant_id,)).fetchone()


def supports_launch_cleanup(db):
    return db is not None and db.execute("PRAGMA user_version").fetchone()[0] >= LAUNCH_CLEANUP_SCHEMA_VERSION


def pending_launch_cleanup(db, claim_id):
    if not supports_launch_cleanup(db):
        return 0
    return db.execute("SELECT count(*) FROM launch_cleanup WHERE claim_id = ?", (claim_id,)).fetchone()[0]


def supports_cleanup_identity(db):
    return db.execute("PRAGMA user_version").fetchone()[0] >= LAUNCH_CLEANUP_IDENTITY_SCHEMA_VERSION


def current_runner_identity(boot_session):
    if not boot_session:
        raise ValueError("The runner's boot session is unconfirmed.")
    pid = os.getpid()
    if sys.platform == "darwin":
        payload = Usage()
        if public_api().query(pid, 0, byref(payload)) != 0:
            raise ValueError("The runner's native start time is unavailable.")
        token, clock = payload.proc_start_abstime, "mach_absolute"
    elif sys.platform == "linux":
        # proc_pid_stat(5): starttime is field 22, counted from the current boot.
        record = Path("/proc/self/stat").read_text(encoding="utf-8", errors="surrogateescape")
        prefix, separator, fields = record.rpartition(")")
        try:
            if not separator or not prefix.startswith(f"{pid} ("):
                raise ValueError
            token = int(fields.split()[19])
        except (IndexError, ValueError) as error:
            raise ValueError("The runner's native start time is unavailable.") from error
        clock = "linux_boot_ticks"
    else:
        raise ValueError("Native runner identity is unavailable on this host.")
    if token <= 0:
        raise ValueError("The runner's native start time is unavailable.")
    return json.dumps({"pid": pid, "start_token": str(token), "clock": clock, "boot_session": boot_session})


def require_cleanup_launch(db, grant_id, claim_id, scope):
    claim = managed_launch(db, grant_id)
    recovery = launch_recovery(db, grant_id)
    if (not supports_launch_cleanup(db) or claim is None or recovery is None
            or claim["claim_id"] != claim_id or recovery["claim_id"] != claim_id
            or recovery["store_scope"] != scope() or claim["observed_pid"] != os.getpgrp()):
        raise ValueError("Cleanup requires the exact managed launch group and store.")
    return recovery


def update_launch_cleanup(db, grant_id, claim_id, cleanup_id, scope, *, finished=False):
    """Record an owned runner's obligation before it can create detached children."""
    recovery = require_cleanup_launch(db, grant_id, claim_id, scope)
    binding = (claim_id, cleanup_id)
    if not supports_cleanup_identity(db):
        if finished:
            if db.execute("DELETE FROM launch_cleanup WHERE claim_id = ? AND cleanup_id = ?", binding).rowcount != 1:
                raise ValueError("The runner's cleanup obligation is missing.")
        else:
            db.execute("INSERT INTO launch_cleanup (claim_id, cleanup_id) VALUES (?, ?)", binding)
        return

    owner = current_runner_identity(recovery["boot_session"])
    if finished:
        if db.execute("DELETE FROM launch_cleanup WHERE claim_id = ? AND cleanup_id = ? "
                      "AND (runner IS NULL OR runner = ?)", (*binding, owner)).rowcount != 1:
            raise ValueError("The runner's exact cleanup obligation is missing.")
    else:
        db.execute("INSERT INTO launch_cleanup (claim_id, cleanup_id, runner) VALUES (?, ?, ?)", (*binding, owner))


@contextmanager
def cleanup_fixture(workspace):
    path = local_path(workspace)
    if path.parent != ROOT / "target" / "pg-tests" or not path.name.startswith("run-"):
        raise ValueError("Cleanup requires the runner's exact PostgreSQL fixture directory.")
    with Directory.root() as root, root.walk(workspace, private=True) as directory:
        require_named_worktree(ROOT, root)
        metadata = directory.check()
        yield directory, {"path": directory.relative, "device": str(metadata.st_dev),
                          "inode": str(metadata.st_ino)}
        if not directory.still_named_by(root):
            raise ValueError("The recorded PostgreSQL fixture directory changed.")


def bind_cleanup_workspace(db, grant_id, claim_id, cleanup_id, scope, workspace):
    recovery = require_cleanup_launch(db, grant_id, claim_id, scope)
    if not supports_cleanup_identity(db):
        return
    owner = current_runner_identity(recovery["boot_session"])
    with cleanup_fixture(workspace) as (_, identity):
        fixture = json.dumps(identity)
        if db.execute("UPDATE launch_cleanup SET workspace = ? WHERE claim_id = ? AND cleanup_id = ? "
                      "AND runner = ? AND (workspace IS NULL OR workspace = ?)",
                      (fixture, claim_id, cleanup_id, owner, fixture)).rowcount != 1:
            raise ValueError("The runner's exact cleanup workspace changed.")


def describe_cleanup_obligations(db, claim_id):
    return [{"cleanup_id": row["cleanup_id"],
             "runner": json.loads(row["runner"]) if row["runner"] is not None else None,
             "workspace": json.loads(row["workspace"]) if row["workspace"] is not None else None}
            for row in db.execute("SELECT cleanup_id, runner, workspace FROM launch_cleanup "
                                  "WHERE claim_id = ? ORDER BY cleanup_id", (claim_id,))]


def stopped_cleanup_receipt(obligation, grant_id, claim_id, boot):
    runner, fixture = obligation["runner"], obligation["workspace"]
    if (type(runner) is not dict or type(fixture) is not dict or runner.get("boot_session") != boot
            or type(runner.get("pid")) is not int or runner["pid"] <= 0):
        return False
    binding = {"grant_id": grant_id, "claim_id": claim_id, "cleanup_id": obligation["cleanup_id"]}
    try:
        if not process_absent(os.kill, runner["pid"]):
            return False
        with cleanup_fixture(fixture["path"]) as (directory, observed):
            if fixture != observed:
                return False
            receipt = json.loads(directory.read_file("runner.json", maximum=16384))
            return (type(receipt) is dict and receipt.get("state") == "stopped"
                    and receipt.get("workspace") == fixture["path"] and receipt.get("managed_shutdown") == binding)
    except (OSError, KeyError, ValueError, OverflowError):
        return False


def recover_stopped_cleanup(db, grant_id, claim_id, boot):
    if not supports_cleanup_identity(db):
        return False
    try:
        obligations = describe_cleanup_obligations(db, claim_id)
    except (TypeError, ValueError):
        return False
    if not all(stopped_cleanup_receipt(item, grant_id, claim_id, boot) for item in obligations):
        return False
    db.execute("DELETE FROM launch_cleanup WHERE claim_id = ?", (claim_id,))
    return True


def clear_claim(db, grant_id, claim_id):
    if db is None or db.execute("DELETE FROM managed_launch WHERE grant_id = ? AND claim_id = ?",
                                (grant_id, claim_id)).rowcount != 1:
        raise ValueError("The trusted launch claim is no longer current.")
    db.execute("DELETE FROM launch_recovery WHERE grant_id = ? AND claim_id = ? AND recovered_at IS NULL",
               (grant_id, claim_id))


def process_absent(probe, process_id):
    try:
        probe(process_id, 0)
    except ProcessLookupError:
        return True
    except PermissionError:
        return False
    return False


def describe_recovery(row):
    return {key: row[key] for key in ("launcher_pid", "workload_pgid", "recovered_at")} | {
        "exit_code": row["exit_code"] if "exit_code" in row.keys() else None}


def record_completed_launch(db, grant_id, claim_id, group, exit_code, scope, clock):
    claim = managed_launch(db, grant_id)
    evidence = launch_recovery(db, grant_id)
    request = grant_row(db, grant_id)
    if (claim is None or claim["claim_id"] != claim_id or claim["observed_pid"] != group
            or evidence is None or evidence["claim_id"] != claim_id or evidence["launcher_pid"] != os.getpid()
            or evidence["store_scope"] != scope() or evidence["recovered_at"] is not None
            or request is None or request["started_at"] is None):
        raise ValueError("The completed workload does not match the retained launch claim.")
    if pending_launch_cleanup(db, claim_id):
        return None
    try:
        if not process_absent(os.killpg, group):
            return None
    except (OSError, OverflowError):
        return None
    completed_at = max(int(clock()), request["started_at"], claim["claimed_at"])
    db.execute("UPDATE launch_recovery SET workload_pgid = ?, recovered_at = ?, exit_code = ? WHERE claim_id = ?",
               (group, completed_at, exit_code, claim_id))
    clear_claim(db, grant_id, claim_id)
    return describe_recovery(launch_recovery(db, grant_id))


def recover_launch(db, grant_id, scope, read_boot, clock):
    held = {"decision": "held", "grant_id": grant_id}
    request = grant_row(db, grant_id)
    if request is None:
        return {**held, "reason": "grant_missing"}
    claim = managed_launch(db, grant_id)
    recovery = launch_recovery(db, grant_id)
    if recovery is None:
        return {**held, "reason": "launch_evidence_missing" if claim is not None else "claim_missing"}
    if recovery["store_scope"] != scope():
        return {**held, "reason": "store_scope_changed"}
    result = {"decision": "recovered", "grant_id": grant_id}
    if claim is None and recovery["recovered_at"] is not None:
        return {**result, "replayed": True, "recovery": describe_recovery(recovery)}
    if (claim is None or claim["claim_id"] != recovery["claim_id"] or claim["observed_pid"] is None
            or request["started_at"] is None or recovery["boot_session"] is None or recovery["recovered_at"] is not None):
        return {**held, "reason": "launch_evidence_missing"}
    try:
        boot = read_boot()
    except (OSError, ValueError):
        return {**held, "reason": "boot_unavailable"}
    if recovery["boot_session"] != boot:
        return {**held, "reason": "boot_changed"}
    group = claim["observed_pid"]  # The trusted launcher starts a new session with this group leader.
    try:
        if not process_absent(os.kill, recovery["launcher_pid"]):
            return {**held, "reason": "launcher_pid_present"}
        if not process_absent(os.killpg, group):
            return {**held, "reason": "workload_group_present"}
    except (OSError, OverflowError):
        return {**held, "reason": "process_evidence_unavailable"}
    claim_id = claim["claim_id"]
    if pending_launch_cleanup(db, claim_id) and not recover_stopped_cleanup(db, grant_id, claim_id, boot):
        return {**held, "reason": "cleanup_unconfirmed"}
    recovered_at = max(int(clock()), request["started_at"], claim["claimed_at"])
    db.execute("UPDATE launch_recovery SET workload_pgid = ?, recovered_at = ? WHERE claim_id = ?",
               (group, recovered_at, claim_id))
    clear_claim(db, grant_id, claim_id)
    return {**result, "replayed": False, "recovery": describe_recovery(launch_recovery(db, grant_id))}


def requires_managed_custody(admission):
    return admission.get("trusted_launcher_required") is True


def requires_trusted_start(admission):
    return requires_managed_custody(admission) or admission.get("managed_overlap") is not None


def check_start(db, grant_id, now, read_memory, read_boot, ticks, clock, *, claim_id=None, trusted_launcher=False):
    request = describe(grant_row(db, grant_id), now)
    result = {"decision": "held", "grant_id": grant_id, "request": request}
    if request is None:
        return {**result, "reason": "grant_missing"}
    launch = managed_launch(db, grant_id)
    if launch is not None and claim_id != launch["claim_id"]:
        return {**result, "reason": "launch_claimed"}
    if request["state"] != "granted":
        return {**result, "reason": request["state"]}
    admission = request["admission"]
    if not trusted_launcher and requires_trusted_start(admission):
        return {**result, "reason": "trusted_launcher_required"}
    memory = sample_host_memory(read_memory, now, clock)
    recorded = last_pressure(db, read_boot, ticks, clock)
    observation = recorded["observation"]
    if observation is None:
        return {**result, "reason": "monitor_missing"}
    result["monitor"] = {key: observation[key] for key in ("state", "observed_at")}
    if not recorded["fresh"]:
        return {**result, "reason": "monitor_stale"}
    if observation["state"] == "memory_unavailable" or observation["state"] in UNSAFE_PRESSURE:
        return {**result, "reason": "monitor_unsafe"}
    granted_cap = request["admission"].get("max_used_percent", DEFAULT_HOST_USED_PERCENT)
    cap = min(granted_cap, observation["max_used_percent"])
    pressure = describe_pressure(db, cap, now, memory)
    result["pressure"] = pressure
    if memory is None or pressure["state"] in UNSAFE_PRESSURE:
        return {**result, "reason": pressure["state"]}
    if max(memory["sampled_at"], int(clock())) >= request["expected_end"]:
        return {**result, "reason": "overdue"}
    if 100 * pressure["projected_used_bytes"] > cap * memory["total_bytes"]:
        return {**result, "reason": "insufficient_headroom"}
    return {**result, "decision": "ready"}


def change_grant(db, action, grant_id, now, *, claim_id=None):
    row = grant_row(db, grant_id)
    if row is None:
        raise ValueError("The exact host grant was not found.")
    if action == "start":
        if row["released_at"] is not None:
            raise ValueError("The host grant has already been released.")
        if row["started_at"] is not None:
            return {"request": describe(row, now), "replayed": True}
        if requires_trusted_start(json.loads(row["admission"])):
            launch = managed_launch(db, grant_id)
            if launch is None or claim_id != launch["claim_id"]:
                raise ValueError("Only the trusted launcher can record the first start for this host grant.")
        db.execute("UPDATE requests SET started_at = ? WHERE grant_id = ?", (max(now, row["granted_at"]), grant_id))
    else:
        if row["released_at"] is not None:
            return {"request": describe(row, now), "replayed": True}
        if managed_launch(db, grant_id) is not None:
            raise ValueError("The trusted launcher still holds the exact grant for its workload.")
        db.execute("UPDATE requests SET released_at = ? WHERE grant_id = ?",
                   (max(now, row["started_at"] or row["granted_at"]), grant_id))
    return {"request": describe(request_row(db, row["request_id"]), now), "replayed": False}


def cancel(db, request_id, now):
    row = None if db is None else request_row(db, request_id)
    if row is None or row["grant_id"] is not None:
        raise ValueError("Only an ungranted request can be cancelled by request ID.")
    if row["cancelled_at"] is not None:
        return {"request": describe(row, now), "replayed": True}
    db.execute("UPDATE requests SET cancelled_at = ? WHERE request_id = ?", (max(now, row["submitted_at"]), request_id))
    clear_turn(db, request_id)
    return {"request": describe(request_row(db, request_id), now), "replayed": False}


def status(db, request_id, now):
    if request_id is not None:
        request = describe(None if db is None else request_row(db, request_id), now)
        report = {"request": request}
        if request is not None and request["state"] == "cancelled" and db.execute(
            "SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'mailbox_request_session_exits'"
        ).fetchone() and db.execute(
            "SELECT 1 FROM mailbox_request_session_exits WHERE request_id = ?", (request_id,)
        ).fetchone():
            report["cancellation_reason"] = "verified_session_exit"
        if request is not None and request["grant_id"] is not None:
            launch = managed_launch(db, request["grant_id"])
            recovery = launch_recovery(db, request["grant_id"])
            if launch is not None:
                report["managed_launch"] = {key: launch[key] for key in ("claimed_at", "observed_pid")}
                if recovery is not None:
                    report["managed_launch"]["launcher_pid"] = recovery["launcher_pid"]
                pending = pending_launch_cleanup(db, launch["claim_id"])
                if pending:
                    report["managed_launch"]["pending_cleanup"] = pending
                    if supports_cleanup_identity(db):
                        report["managed_launch"]["cleanup_obligations"] = describe_cleanup_obligations(
                            db, launch["claim_id"])
            if recovery is not None and recovery["recovered_at"] is not None:
                report["launch_recovery"] = describe_recovery(recovery)
        return report
    if db is None:
        return {"holder": None, "holders": [], "queue": []}
    active = [describe(row, now) for row in held_grants(db)]
    rows = db.execute(f"SELECT * FROM requests WHERE {QUEUED} ORDER BY position")
    report = {"holder": active[0] if active else None, "holders": active, "queue": [describe(row, now) for row in rows]}
    protected = saved_turn(db)
    if protected is not None:
        report["protection"] = protected
    return report


def main(argv=None, *, state_directory=STATE_DIRECTORY, read_memory=native_memory, clock=time.time,
         read_boot=native_boot_session, ticks=time.monotonic_ns, read_swap=native_swap):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", default=state_directory, help="private coordinator directory relative to the checkout")
    commands = parser.add_subparsers(dest="action", required=True)
    request = commands.add_parser("submit", help="record an authorized peer's request")
    request.add_argument("request_id", type=identifier, help="stable request UUID for retries")
    request.add_argument("--role", required=True, type=enrolled_role)
    request.add_argument("--duration-seconds", required=True, type=positive_integer)
    request.add_argument("--peak-bytes", required=True, type=positive_integer, help="estimated additional physical RAM")
    request.add_argument("--earliest", default=0, type=offset_timestamp, help="earliest start with an explicit UTC offset")
    request.add_argument("--pausable", action="store_true", help="record that the peer can pause the requested job")
    request.add_argument("--shared", action="store_true", help="allow overlap with other compatible shared work")
    inspect = commands.add_parser("status", help="read the current holders and queue without acquiring a grant")
    inspect.add_argument("--request", type=identifier, help="look up one request, including its released grant")
    admit = commands.add_parser("grant", help="admit the next eligible peer using fresh host memory evidence")
    admit.add_argument("--managed-overlap", action="store_true", help="allow short work bound to the trusted launcher")
    pressure = commands.add_parser("pressure", help="read fresh host pressure and the exact held budgets")
    retention = pressure.add_mutually_exclusive_group()
    retention.add_argument("--record", action="store_true", help="retain this pressure observation")
    retention.add_argument("--last", action="store_true", help="read the retained pressure observation")
    retention.add_argument("--watch", action="store_true", help="record pressure continuously and report transitions")
    retention.add_argument("--verify-queue", action="store_true", help="verify the exact queue without opening the writer")
    retention.add_argument("--health", action="store_true", help="read sample freshness from the exact queue")
    pressure.add_argument("--if-queue", help="authorized physical queue fingerprint")
    for command in (admit, pressure):
        command.add_argument("--max-used-percent", type=positive_integer, default=DEFAULT_HOST_USED_PERCENT,
                             metavar=f"1–{MAX_HOST_USED_PERCENT}")
    for action, help_text in (("check-start", "check current host pressure for an exact unstarted grant"),
                              ("start", "record the observed start of the exact host grant"),
                              ("recover-launch", "settle a detached launcher claim using exact process absence"),
                              ("release", "release the exact host grant when the work has stopped")):
        command = commands.add_parser(action, help=help_text)
        command.add_argument("grant_id", type=identifier)
    withdraw = commands.add_parser("cancel", help="withdraw a request before it receives a grant")
    withdraw.add_argument("request_id", type=identifier)
    upgrade = commands.add_parser("enable-launch-cleanup", help="enable cleanup tracking on an idle named queue")
    upgrade.add_argument("--if-queue", required=True, help="authorized physical queue fingerprint")
    args = parser.parse_args(argv)
    if args.action == "enable-launch-cleanup" and (
            len(args.if_queue) != 64 or set(args.if_queue) - set("0123456789abcdef")):
        parser.error("--if-queue requires the exact queue fingerprint")
    if args.action == "pressure":
        if (args.verify_queue or args.health) and args.if_queue is None:
            parser.error("--verify-queue and --health require --if-queue with the exact queue fingerprint")
        if args.if_queue is not None:
            if not (args.watch or args.verify_queue or args.health) or len(args.if_queue) != 64 or set(args.if_queue) - set("0123456789abcdef"):
                parser.error("--if-queue requires --watch, --verify-queue or --health and the exact queue fingerprint")
    os.umask(0o077)
    try:
        if args.action == "enable-launch-cleanup":
            print(json.dumps(enable_cleanup_on_idle_queue(args.state_dir, args.if_queue), sort_keys=True))
            return 0
        if args.action in {"grant", "pressure"}:
            require_memory_cap(args.max_used_percent)
        if args.action == "pressure" and args.verify_queue:
            with coordinator_scope(args.state_dir, DATABASE, PRESSURE_WRITER_LOCK, fingerprint=args.if_queue):
                print(json.dumps({"state": "verified"}))
            return 0
        if args.action == "pressure" and args.health:
            print(json.dumps(pressure_health(args.state_dir, args.if_queue, read_boot, ticks, clock)))
            return 0
        if args.action == "pressure" and (args.record or args.watch):
            return maintain_pressure(args.state_dir, args.max_used_percent, args.watch, read_memory, read_swap,
                                     read_boot, ticks, clock, fingerprint=args.if_queue)
        swap = read_swap() if args.action == "pressure" and not args.last else None
        with ExitStack() as scope_guard:
            verify, scope = (scope_guard.enter_context(pin_queue_identity()) if args.action == "recover-launch"
                             else (None, None))
            db = scope_guard.enter_context(queue_database(args.state_dir,
                                           change=args.action not in {"status", "pressure", "check-start"},
                                           create=args.action == "submit", check_identity=verify))
            now = int(clock())
            if args.action == "status":
                report = status(db, args.request, now)
            elif args.action == "submit":
                report = submit(db, args, now)
            elif args.action == "grant":
                report = grant(db, args.max_used_percent, now, read_memory, clock, managed_overlap=args.managed_overlap)
            elif args.action == "check-start":
                report = check_start(db, args.grant_id, now, read_memory, read_boot, ticks, clock)
            elif args.action == "recover-launch":
                report = recover_launch(db, args.grant_id, scope, read_boot, clock)
            elif args.action == "pressure":
                if args.last:
                    report = last_pressure(db, read_boot, ticks, clock)
                else:
                    memory = sample_host_memory(read_memory, now, clock)
                    report = describe_pressure(db, args.max_used_percent, now, memory, swap=swap)
            elif args.action == "cancel":
                report = cancel(db, args.request_id, now)
            else:
                report = change_grant(db, args.action, args.grant_id, now)
        print(json.dumps({"evaluated_at": max(now, int(clock())), **report}, sort_keys=True))
        return 0
    except KeyboardInterrupt:
        return 130
    except (OSError, RuntimeError, ValueError, sqlite3.Error) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.exit(main())
