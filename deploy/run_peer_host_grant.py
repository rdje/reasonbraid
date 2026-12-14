#!/usr/bin/env python3
"""Broker one coordinator grant to a same-host peer worktree."""

import argparse
from contextlib import contextmanager
import ctypes
import fcntl
import hashlib
import hmac
import json
import math
import os
from pathlib import Path
import re
import secrets
import select
import socket
import sqlite3
import stat
import subprocess
import sys
import time
from uuid import UUID, uuid4

# The peer can read this checkout without populating its Python caches.
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))

from coordinate_host import (DATABASE, PRESSURE_POLL_SECONDS, ROOT, SIDECARS, STATE_DIRECTORY, change_grant,
                             check_start, enrolled_role, identifier, native_boot_session,
                             native_memory, pin_queue_identity, queue_database,
                             record_completed_launch, requires_managed_custody)
from harness_owned_child import available, exited_unreaped, kill_and_reap
from harness_private_store import Directory, component
from mailbox_worktree import current_worktree, local_path, require_ignored_paths, require_named_worktree
from peer_memory_budget import PeerMemoryBudget
from run_host_grant import sustained_pressure


FRAME_LIMIT = 1024
EXCHANGE_SECONDS = 4
STOP_SECONDS = 3
GRANT_TYPE = "reasonbraid.host.grant.v1"
ENDPOINT_PREFIX = "peer-launch-"
HOST_STOP_REASONS = ("sustained_pressure", "window_elapsed")
BUDGET_STOP_REASONS = ("memory_budget", "memory_observation_unavailable")


def send(connection, **frame):
    connection.sendall(json.dumps(frame, separators=(",", ":"), allow_nan=False).encode() + b"\n")


def read_frame(connection, *, cutoff=None, pending=None):
    deadline = time.monotonic() + EXCHANGE_SECONDS
    if cutoff is not None:
        deadline = min(deadline, cutoff)
    original = connection.gettimeout()
    frame = bytearray() if pending is None else pending
    try:
        while len(frame) < FRAME_LIMIT:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("The launch frame deadline elapsed.")
            connection.settimeout(remaining)
            unit = connection.recv(1)
            if not unit:
                raise EOFError("The launch channel closed.")
            if unit == b"\n":
                result = json.loads(frame)
                frame.clear()
                return result
            frame.extend(unit)
        raise ValueError("Invalid launch frame length.")
    finally:
        connection.settimeout(original)


def expect(frame, kind, *fields):
    if not isinstance(frame, dict) or set(frame) != {"kind", *fields} or frame["kind"] != kind:
        raise ValueError("Unexpected launch frame.")
    return frame


def receive(connection, kind, *fields):
    return expect(read_frame(connection), kind, *fields)


def secret_from_stdin():
    value = sys.stdin.buffer.readline(66).strip()
    if len(value) != 64:
        raise ValueError("Supply the one-use 32-byte launch key in hexadecimal on stdin.")
    key = bytes.fromhex(value.decode("ascii"))
    if len(key) != 32:
        raise ValueError("Invalid launch key.")
    return key


def proof(key, side, grant, client_nonce, host_nonce):
    message = "/".join(("reasonbraid-peer-launch-v1", side, grant, client_nonce, host_nonce))
    return hmac.new(key, message.encode("ascii"), hashlib.sha256).hexdigest()


def check_proof(expected, actual):
    if not isinstance(actual, str) or not actual.isascii() or not hmac.compare_digest(expected, actual):
        raise ValueError("The launch channel could not be authenticated.")


def nonce(value):
    if not isinstance(value, str) or len(value) != 32 or bytes.fromhex(value).hex() != value:
        raise ValueError("Invalid launch nonce.")
    return value


class ProcessInfo(ctypes.Structure):
    """The macOS SDK's proc_bsdshortinfo layout."""

    _fields_ = [
        ("pid", ctypes.c_uint32), ("parent", ctypes.c_uint32), ("group", ctypes.c_uint32),
        ("status", ctypes.c_uint32), ("command", ctypes.c_char * 16),
        ("flags", ctypes.c_uint32), ("uid", ctypes.c_uint32), ("user_fields", ctypes.c_uint32 * 6),
    ]


def verify_group(connection, group):
    if type(group) is not int or not 1 < group < 2**31:
        raise ValueError("Expected the peer's new process-group leader.")
    peer = connection.getsockopt(0, 2)  # SOL_LOCAL, LOCAL_PEERPID
    if peer <= 1 or group == peer:
        raise ValueError("Invalid peer process identity.")
    proc = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True).proc_pidinfo
    proc.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int]
    proc.restype = ctypes.c_int
    info = ProcessInfo()
    size = ctypes.sizeof(info)
    received = proc(group, 13, 0, ctypes.byref(info), size)  # PROC_PIDT_SHORTBSDINFO
    if (received != size or (info.pid, info.parent, info.group, info.uid) != (group, peer, group, os.geteuid())
            or os.getsid(group) != group):
        raise ValueError("The process group is outside the connected peer's custody.")


def require_broker_outputs():
    null = os.stat(os.devnull)
    refused = []
    for descriptor in (1, 2):
        try:
            metadata = os.fstat(descriptor)
        except OSError:
            refused.append(descriptor)
            continue
        if (not stat.S_ISFIFO(metadata.st_mode) and not stat.S_ISSOCK(metadata.st_mode)
                and not os.isatty(descriptor) and not os.path.samestat(metadata, null)):
            refused.append(descriptor)
    if refused:
        # A file opened before sandbox installation can retain write access.
        with open(os.devnull, "wb") as sink:
            for descriptor in refused:
                os.dup2(sink.fileno(), descriptor)
        raise ValueError("Use a terminal or pipe for broker output.")


def confine_broker(state_dir, socket_path):
    require_broker_outputs()
    if sys.platform != "darwin":
        raise ValueError("The peer launch broker requires macOS write confinement.")
    queue = local_path(state_dir)
    launch_socket = local_path(socket_path)
    component(launch_socket.name)
    queue_files = [queue / name for name in (DATABASE, *SIDECARS)]
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), *queue_files, launch_socket)
        with (root.walk(queue.relative_to(ROOT).as_posix(), private=True) as state,
              root.walk(launch_socket.parent.relative_to(ROOT).as_posix(), private=True) as endpoint_dir):
            if not state.still_named_by(root) or not endpoint_dir.still_named_by(root):
                raise ValueError("The broker's writable paths changed.")
            # Native meminfo writes its sample to the inherited output pipe.
            paths = [*map(str, queue_files), str(launch_socket), "/dev/null", "/dev/stdout", "/dev/fd/1"]
            rules = "".join(f"(allow file-write* (literal {json.dumps(path, ensure_ascii=False)}))"
                            for path in paths)
            profile = ("(version 1)(allow default)(deny file-write*)" + rules).encode()
            sandbox = ctypes.CDLL("/usr/lib/libsandbox.1.dylib", use_errno=True)
            sandbox.sandbox_init.argtypes = [ctypes.c_char_p, ctypes.c_uint64, ctypes.POINTER(ctypes.c_char_p)]
            sandbox.sandbox_init.restype = ctypes.c_int
            sandbox.sandbox_free_error.argtypes = [ctypes.c_char_p]
            sandbox.sandbox_free_error.restype = None
            error = ctypes.c_char_p()
            if sandbox.sandbox_init(profile, 0, ctypes.byref(error)):
                if error.value is not None:
                    sandbox.sandbox_free_error(error)
                raise ValueError("The host broker's write confinement could not be installed.")


def socket_at(directory, name, operation):
    """Keep Unix socket addresses independent of the checkout path length."""
    original = os.open(".", os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
    try:
        os.fchdir(directory)
        operation(name)
    finally:
        try:
            os.fchdir(original)
        finally:
            os.close(original)


@contextmanager
def endpoint(relative, *, lease=None):
    path = local_path(relative)
    name = component(path.name)
    if path.parent.name.startswith(ENDPOINT_PREFIX) and lease is None:
        raise ValueError("Use the managed broker for a reserved peer-launch directory.")
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path)
        with root.walk(path.parent.relative_to(ROOT).as_posix(), private=True) as parent:
            with socket.socket(socket.AF_UNIX) as listener:
                if not parent.still_named_by(root):
                    raise ValueError("The launch socket directory changed.")
                if lease is not None:
                    if not os.path.samestat(lease.check(), parent.check()):
                        raise ValueError("The managed launch socket directory changed.")
                    try:
                        stale = os.stat(name, dir_fd=parent.fd, follow_symlinks=False)
                    except FileNotFoundError:
                        pass
                    else:
                        if (not stat.S_ISSOCK(stale.st_mode) or stale.st_uid != os.geteuid()
                                or stale.st_dev != parent.device or stale.st_mode & 0o077):
                            raise ValueError("The managed launch endpoint is not a private owned socket.")
                        os.unlink(name, dir_fd=parent.fd)
                socket_at(parent.fd, name, listener.bind)
                bound = os.stat(name, dir_fd=parent.fd, follow_symlinks=False)
                try:
                    if not stat.S_ISSOCK(bound.st_mode) or not parent.still_named_by(root):
                        raise ValueError("The launch socket changed.")
                    listener.listen(1)
                    yield listener
                finally:
                    try:
                        current = os.stat(name, dir_fd=parent.fd, follow_symlinks=False)
                    except FileNotFoundError:
                        pass
                    else:
                        if os.path.samestat(bound, current):
                            os.unlink(name, dir_fd=parent.fd)


def host_ready(db, args):
    now = int(time.time())
    gate = check_start(db, args.grant, now, native_memory, native_boot_session,
                       time.monotonic_ns, time.time, trusted_launcher=True)
    request = gate["request"]
    if (request is None or request["role"] != args.role
            or not requires_managed_custody(request["admission"] or {})):
        raise ValueError("The exact managed grant does not belong to this peer.")
    if gate["decision"] != "ready":
        raise ValueError(f'The exact host grant is held: {gate["reason"]}.')
    return gate


def begin_launch(db, args, connection, group, scope):
    verify_group(connection, group)
    boot = native_boot_session()
    gate = host_ready(db, args)
    claim = str(uuid4())
    observed_at = gate["pressure"]["memory"]["sampled_at"]
    db.execute("INSERT INTO managed_launch (grant_id, claim_id, claimed_at, observed_pid) "
               "VALUES (?, ?, ?, ?)", (args.grant, claim, observed_at, group))
    db.execute("INSERT INTO launch_recovery (grant_id, claim_id, boot_session, store_scope, launcher_pid) "
               "VALUES (?, ?, ?, ?, ?)", (args.grant, claim, boot, scope(), os.getpid()))
    request = change_grant(db, "start", args.grant, observed_at, claim_id=claim)["request"]
    return claim, request


def await_departure(args, connection, request, claim, group, verify, *, guard_budget):
    deadline = request["expected_end"]
    cutoff = time.monotonic() + (deadline - time.time())
    next_pressure = time.monotonic() + PRESSURE_POLL_SECONDS
    stop_at = None
    requested_stop = None
    budget = {"peak_bytes": request["peak_bytes"]} if guard_budget else {}
    stop_reasons = HOST_STOP_REASONS + BUDGET_STOP_REASONS if guard_budget else HOST_STOP_REASONS
    try:
        send(connection, kind="start", deadline=deadline, cutoff=cutoff, **budget)
        while True:
            if select.select([connection], [], [], 0.1)[0]:
                result = expect(read_frame(connection, cutoff=stop_at), "exit", "code", "reason")
                code = result["code"]
                if type(code) is not int or not -127 <= code <= 255:
                    raise ValueError("Invalid peer exit code.")
                reason = result["reason"]
                if reason is not None and reason not in stop_reasons:
                    raise ValueError("Invalid peer stop reason.")
                return code, requested_stop or reason
            now = time.monotonic()
            if stop_at is not None:
                if now >= stop_at:
                    break
                continue
            reason = None
            if now >= cutoff or time.time() >= deadline:
                requested_stop = "window_elapsed"
                stop_at = now + STOP_SECONDS
            elif request["pausable"] and now >= next_pressure:
                next_pressure = now + PRESSURE_POLL_SECONDS
                with queue_database(args.state_dir, change=False, check_identity=verify) as db:
                    if sustained_pressure(db, args.grant, claim, group, native_memory,
                                          native_boot_session, time.monotonic_ns, time.time):
                        reason = "sustained_pressure"
            if reason:
                send(connection, kind="stop", reason=reason)
                requested_stop = reason
                stop_at = now + STOP_SECONDS
    except (OSError, EOFError, ValueError):
        pass
    return None, None


def serve(args, key, *, lease=None):
    confine_broker(args.state_dir, args.socket)
    with pin_queue_identity() as (verify, scope):
        with queue_database(args.state_dir, change=False, check_identity=verify) as db:
            expected_store = getattr(args, "if_store", None)
            if expected_store is not None and scope() != expected_store:
                raise ValueError("The broker's store does not match the dispatcher queue.")
            expected_end = host_ready(db, args)["request"]["expected_end"]
        with endpoint(args.socket, lease=lease) as listener:
            listener.settimeout(max(0.1, expected_end - time.time()))
            print(json.dumps({"state": "ready", "socket": args.socket, "grant_id": args.grant}), flush=True)
            connection, _ = listener.accept()
            with connection:
                connection.settimeout(EXCHANGE_SECONDS)
                hello = receive(connection, "hello", "grant", "nonce")
                if hello["grant"] != args.grant:
                    raise ValueError("The peer named a different grant.")
                client_nonce = nonce(hello["nonce"])
                host_nonce = secrets.token_hex(16)
                send(connection, kind="proof", nonce=host_nonce,
                     proof=proof(key, "host", args.grant, client_nonce, host_nonce))
                offer = receive(connection, "prepare", "proof", "group")
                check_proof(proof(key, "peer", args.grant, client_nonce, host_nonce), offer["proof"])
                group = offer["group"]
                with queue_database(args.state_dir, change=True, check_identity=verify) as db:
                    claim, request = begin_launch(db, args, connection, group, scope)
                code, stopped = await_departure(args, connection, request, claim, group, verify,
                                                guard_budget=lease is not None)
                departure = None
                if code is not None:
                    with queue_database(args.state_dir, change=True, check_identity=verify) as db:
                        departure = record_completed_launch(db, args.grant, claim, group, code, scope, time.time)
                if departure is None:
                    return {"decision": "held", "reason": "peer_departure_unconfirmed", "grant_id": args.grant}
                report = {"decision": "completed", "grant_id": args.grant, "exit_code": code,
                          "departure": departure}
                if stopped:
                    report.update(decision="stopped", reason=stopped)
                try:
                    send(connection, kind="result", report=report)
                except OSError:
                    pass  # The exact completion is durable even if the peer disconnects.
                return report


def managed_socket(state_dir, grant):
    return (local_path(state_dir) / f"{ENDPOINT_PREFIX}{grant}" / "launch.sock").relative_to(ROOT).as_posix()


def serve_managed(args, key):
    args.socket = managed_socket(args.state_dir, args.grant)
    relative = Path(args.socket).parent.as_posix()
    with Directory.root() as root, root.walk(relative, private=True) as lease:
        try:
            fcntl.flock(lease.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise ValueError("A managed broker already owns this grant's endpoint.") from error
        return serve(args, key, lease=lease)


def exec_gated(descriptor, command):
    with os.fdopen(descriptor, "rb") as gate:
        if gate.read(1) != b"1":
            return 125
    os.execvp(command[0], command)


def supervise_peer(child, connection, deadline, cutoff, pending, budget):
    while not exited_unreaped(child):
        if time.time() >= deadline or time.monotonic() >= cutoff:
            return "window_elapsed"
        if budget is not None:
            try:
                if budget.exceeded():
                    return "memory_budget"
            except (OSError, ValueError):
                return None if exited_unreaped(child) else "memory_observation_unavailable"
        if select.select([connection], [], [], 0.05)[0]:
            try:
                reason = expect(read_frame(connection, cutoff=cutoff, pending=pending), "stop", "reason")["reason"]
            except TimeoutError:
                if time.monotonic() < cutoff:
                    raise
                return "window_elapsed"
            if reason not in HOST_STOP_REASONS:
                raise ValueError("Invalid host stop reason.")
            return reason
    return None


def peer_workload(connection, prepare, command, workspace, root, pending):
    available()
    stopped = None
    read_end, write_end = os.pipe()
    try:
        with os.fdopen(read_end, "rb") as gate, os.fdopen(write_end, "wb", buffering=0) as release:
            require_named_worktree(workspace, root)
            env = dict(os.environ)
            env.pop("REASONBRAID_MANAGED_HOST_WINDOW", None)
            child = subprocess.Popen(
                [sys.executable, "-B", __file__, "_gate", str(gate.fileno()), *command],
                cwd=workspace, env=env, pass_fds=(gate.fileno(),), start_new_session=True,
                stdin=subprocess.DEVNULL,
            )
            gate.close()
            try:
                send(connection, kind="prepare", proof=prepare, group=child.pid)
                start = read_frame(connection)
                guarded = isinstance(start, dict) and "peak_bytes" in start
                budget_fields = ("peak_bytes",) if guarded else ()
                expect(start, "start", "deadline", "cutoff", *budget_fields)
                deadline, cutoff = start["deadline"], start["cutoff"]
                if (type(deadline) is not int or type(cutoff) not in (int, float)
                        or not math.isfinite(cutoff) or time.time() >= deadline or time.monotonic() >= cutoff):
                    raise ValueError("The peer launch window has closed.")
                peak_bytes = start.get("peak_bytes")
                if guarded and (type(peak_bytes) is not int or peak_bytes <= 0):
                    raise ValueError("Invalid peer memory budget.")
                try:
                    budget = PeerMemoryBudget(child.pid, peak_bytes) if guarded else None
                except (AttributeError, OSError, ValueError):
                    stopped = "memory_observation_unavailable"
                else:
                    require_named_worktree(workspace, root)
                    release.write(b"1")
                    stopped = supervise_peer(child, connection, deadline, cutoff, pending, budget)
            finally:
                kill_and_reap(child, grace=0)
    except (EOFError, OSError):
        raise ValueError("The peer launch channel stopped before confirmation.") from None
    return child.returncode, stopped


def run(args, key, *, named_endpoint=None):
    with current_worktree() as (workspace, root):
        if workspace == ROOT:
            raise ValueError("Start the peer runner from the peer's own worktree.")
        with socket.socket(socket.AF_UNIX) as connection:
            connection.settimeout(EXCHANGE_SECONDS)
            path = Path(args.socket)
            if named_endpoint is None:
                directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
                try:
                    socket_at(directory, component(path.name), connection.connect)
                finally:
                    os.close(directory)
            else:
                socket_at(named_endpoint.fd, component(path.name), connection.connect)
            client_nonce = secrets.token_hex(16)
            send(connection, kind="hello", grant=args.grant, nonce=client_nonce)
            offered = receive(connection, "proof", "nonce", "proof")
            host_nonce = nonce(offered["nonce"])
            check_proof(proof(key, "host", args.grant, client_nonce, host_nonce), offered["proof"])
            prepare = proof(key, "peer", args.grant, client_nonce, host_nonce)
            pending = bytearray()
            code, stopped = peer_workload(connection, prepare, args.command, workspace, root, pending)
            send(connection, kind="exit", code=code, reason=stopped)
            result = read_frame(connection, pending=pending)
            if isinstance(result, dict) and result.get("kind") == "stop":
                expect(result, "stop", "reason")
                result = read_frame(connection)
            report = expect(result, "result", "report")["report"]
            if (not isinstance(report, dict) or report.get("decision") not in ("completed", "stopped")
                    or report.get("grant_id") != args.grant or report.get("exit_code") != code):
                raise ValueError("The host did not confirm the exact peer departure.")
            return report


def notice_message_id(value):
    if not isinstance(value, str) or re.fullmatch(r"msg_[0-9a-f]{32}", value) is None:
        raise argparse.ArgumentTypeError("expected a canonical mailbox message ID")
    return value


def run_notice(args):
    from supervise_mailboxes import unique_fields

    coordinator = args.coordinator
    if args.coordinator_stdin:
        try:
            value = sys.stdin.buffer.readline(43).strip().decode("ascii")
            coordinator = enrolled_role(value)
            if coordinator != value:
                raise ValueError("Noncanonical coordinator role.")
        except (UnicodeError, argparse.ArgumentTypeError, ValueError) as error:
            raise ValueError("Supply the canonical coordinator role ID on standard input.") from error
    command = ["rb", "mailbox", "read-acknowledged", args.notice, f"--as={args.as_role}", "--json"]
    with current_worktree() as (workspace, root):
        if workspace == ROOT:
            raise ValueError("Read the grant notice from the peer's own worktree.")
        receipt = subprocess.run(command, cwd=workspace, stdin=subprocess.DEVNULL, capture_output=True,
                                 timeout=10, check=False)
        require_named_worktree(workspace, root)
    if receipt.returncode:
        raise ValueError("Could not read the exact notice from the saved peer mailbox. Check its acknowledgement.")
    try:
        message = json.loads(receipt.stdout, object_pairs_hook=unique_fields)
        if (message["message_id"] != args.notice or message["sender_id"] != coordinator
                or message["kind"] != "other" or not message["acknowledged_at"]
                or len(message["body"].encode()) > 4096):
            raise ValueError("Invalid grant notice sender or receipt.")
        grant = json.loads(message["body"], object_pairs_hook=unique_fields)
        if (grant["type"] != GRANT_TYPE or grant["source_message"] != args.request
                or grant["request_id"] != str(UUID(args.request[4:]))
                or type(grant["expected_end"]) is not int):
            raise ValueError("Invalid grant notice terms.")
        args.grant = identifier(grant["grant_id"])
        offer = grant["launch"]
        key_text = offer["key"]
        if set(offer) != {"socket", "key"} or re.fullmatch(r"[0-9a-f]{64}", key_text) is None:
            raise ValueError("Invalid grant offer.")
        args.socket = offer["socket"]
        path = local_path(args.socket)
        relative = path.parent.parent.relative_to(ROOT).as_posix()
        if managed_socket(relative, args.grant) != args.socket:
            raise ValueError("Invalid grant offer endpoint.")
        key = bytes.fromhex(key_text)
    except (AttributeError, argparse.ArgumentTypeError, KeyError, TypeError, ValueError) as error:
        raise ValueError("The grant notice did not match the coordinator, request and managed endpoint.") from error
    if time.time() >= grant["expected_end"]:
        raise ValueError("The exact host grant window has closed.")
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path)
        with root.walk(path.parent.relative_to(ROOT).as_posix(), private=True) as endpoint:
            if not endpoint.still_named_by(root):
                raise ValueError("The managed launch endpoint directory changed.")
            return run(args, key, named_endpoint=endpoint)


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if argv and argv[0] == "_gate":
        return exec_gated(int(argv[1]), argv[2:])
    if argv and argv[0] in ("serve", "serve-managed"):
        try:
            require_broker_outputs()
        except ValueError as error:
            print(str(error), file=sys.stderr)
            return 2
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    host = commands.add_parser("serve", help="Claim an exact peer grant from the coordinator checkout")
    host.add_argument("--state-dir", default=STATE_DIRECTORY)
    host.add_argument("grant", type=identifier)
    host.add_argument("role", type=enrolled_role)
    host.add_argument("socket", help="Unused socket path in a private ignored coordinator directory")
    managed = commands.add_parser("serve-managed", help="Serve a prepared grant-specific coordinator endpoint")
    managed.add_argument("--state-dir", default=STATE_DIRECTORY)
    managed.add_argument("--if-store", help="Exact checkout, directory and database identity from the dispatcher")
    managed.add_argument("grant", type=identifier)
    managed.add_argument("role", type=enrolled_role)
    peer = commands.add_parser("run", help="Run the command in the current peer worktree after admission")
    peer.add_argument("grant", type=identifier)
    peer.add_argument("socket", help="Coordinator endpoint from this launch offer")
    peer.add_argument("command", nargs=argparse.REMAINDER)
    notice = commands.add_parser("run-notice", help="Run a peer command under its acknowledged coordinator notice")
    notice.add_argument("--as", dest="as_role", required=True, help="Saved peer mailbox name")
    coordinator = notice.add_mutually_exclusive_group(required=True)
    coordinator.add_argument("--coordinator", type=enrolled_role, help="Exact coordinator role ID")
    coordinator.add_argument("--coordinator-stdin", action="store_true", help="Read the exact coordinator role ID on stdin")
    notice.add_argument("--request", type=notice_message_id, required=True, help="Original request message ID")
    notice.add_argument("notice", type=notice_message_id, help="Acknowledged grant notice message ID")
    notice.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)
    os.umask(0o077)
    if args.action in ("run", "run-notice"):
        if args.command[:1] == ["--"]:
            args.command = args.command[1:]
        if not args.command:
            parser.error("Provide the peer command after --.")
    try:
        if args.action == "run-notice":
            result = run_notice(args)
        else:
            launch = {"serve": serve, "serve-managed": serve_managed, "run": run}[args.action]
            result = launch(args, secret_from_stdin())
    except (EOFError, OSError, ValueError, sqlite3.Error, subprocess.SubprocessError) as error:
        parser.error(str(error))
    print(json.dumps(result, sort_keys=True), flush=True)
    if result["decision"] not in ("completed", "stopped"):
        return 2
    code = result["exit_code"]
    if result["decision"] == "stopped" and code == 0:
        return 2
    return code if code >= 0 else 128 - code


if __name__ == "__main__":
    sys.exit(main())
