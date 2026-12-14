#!/usr/bin/env python3
"""Broker one coordinator grant to a same-host peer worktree."""

import argparse
from contextlib import contextmanager
import hashlib
import hmac
import json
import math
import os
from pathlib import Path
import secrets
import select
import socket
import sqlite3
import stat
import struct
import subprocess
import sys
import time
from uuid import uuid4

# The peer can read this checkout without populating its Python caches.
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))

from coordinate_host import (PRESSURE_POLL_SECONDS, ROOT, STATE_DIRECTORY, change_grant,
                             check_start, enrolled_role, identifier, native_boot_session,
                             native_memory, pin_queue_identity, queue_database,
                             record_completed_launch, requires_managed_custody)
from harness_owned_child import available, exited_unreaped, kill_and_reap
from harness_private_store import Directory, component
from mailbox_worktree import current_worktree, local_path, require_ignored_paths, require_named_worktree
from run_host_grant import sustained_pressure


FRAME_LIMIT = 1024
EXCHANGE_SECONDS = 4
STOP_SECONDS = 3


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


def identify_peer(connection):
    if sys.platform == "darwin":
        return connection.getsockopt(0, 2)  # SOL_LOCAL, LOCAL_PEERPID
    if sys.platform == "linux":
        credentials = connection.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, struct.calcsize("3i"))
        pid, uid, _ = struct.unpack("3i", credentials)
        if uid == os.geteuid():
            return pid
    raise ValueError("Local peer credentials could not be verified.")


def verify_group(connection, group):
    if type(group) is not int or not 1 < group < 2**31:
        raise ValueError("Expected the peer's new process-group leader.")
    peer = identify_peer(connection)
    if peer <= 1 or group == peer:
        raise ValueError("Invalid peer process identity.")
    observed = subprocess.run(
        ["/bin/ps", "-p", str(group), "-o", "ppid=,uid="], check=True,
        stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=2,
    )
    if (observed.stdout.split() != [str(peer), str(os.geteuid())]
            or os.getpgid(group) != group or os.getsid(group) != group):
        raise ValueError("The process group is outside the connected peer's custody.")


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
def endpoint(relative):
    path = local_path(relative)
    name = component(path.name)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path)
        with root.walk(path.parent.relative_to(ROOT).as_posix(), private=True) as parent:
            with socket.socket(socket.AF_UNIX) as listener:
                if not parent.still_named_by(root):
                    raise ValueError("The launch socket directory changed.")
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


def await_departure(args, connection, request, claim, group, verify):
    deadline = request["expected_end"]
    cutoff = time.monotonic() + (deadline - time.time())
    next_pressure = time.monotonic() + PRESSURE_POLL_SECONDS
    stop_at = None
    requested_stop = None
    try:
        send(connection, kind="start", deadline=deadline, cutoff=cutoff)
        while True:
            if select.select([connection], [], [], 0.1)[0]:
                result = expect(read_frame(connection, cutoff=stop_at), "exit", "code", "reason")
                code = result["code"]
                if type(code) is not int or not -127 <= code <= 255:
                    raise ValueError("Invalid peer exit code.")
                reason = result["reason"]
                if reason not in (None, "sustained_pressure", "window_elapsed"):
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


def serve(args, key):
    with pin_queue_identity() as (verify, scope):
        with queue_database(args.state_dir, change=False, check_identity=verify) as db:
            expected_end = host_ready(db, args)["request"]["expected_end"]
        with endpoint(args.socket) as listener:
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
                code, stopped = await_departure(args, connection, request, claim, group, verify)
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


def exec_gated(descriptor, command):
    with os.fdopen(descriptor, "rb") as gate:
        if gate.read(1) != b"1":
            return 125
    os.execvp(command[0], command)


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
                start = receive(connection, "start", "deadline", "cutoff")
                deadline, cutoff = start["deadline"], start["cutoff"]
                if (type(deadline) is not int or type(cutoff) not in (int, float)
                        or not math.isfinite(cutoff) or time.time() >= deadline or time.monotonic() >= cutoff):
                    raise ValueError("The peer launch window has closed.")
                require_named_worktree(workspace, root)
                release.write(b"1")
                while not exited_unreaped(child):
                    if time.time() >= deadline or time.monotonic() >= cutoff:
                        stopped = "window_elapsed"
                        break
                    if select.select([connection], [], [], 0.05)[0]:
                        try:
                            stopped = expect(read_frame(connection, cutoff=cutoff, pending=pending),
                                             "stop", "reason")["reason"]
                        except TimeoutError:
                            if time.monotonic() < cutoff:
                                raise
                            stopped = "window_elapsed"
                        if stopped not in ("window_elapsed", "sustained_pressure"):
                            raise ValueError("Invalid host stop reason.")
                        break
            finally:
                kill_and_reap(child, grace=0)
    except (EOFError, OSError):
        raise ValueError("The peer launch channel stopped before confirmation.") from None
    return child.returncode, stopped


def run(args, key):
    with current_worktree() as (workspace, root):
        if workspace == ROOT:
            raise ValueError("Start the peer runner from the peer's own worktree.")
        with socket.socket(socket.AF_UNIX) as connection:
            connection.settimeout(EXCHANGE_SECONDS)
            path = Path(args.socket)
            directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
            try:
                socket_at(directory, component(path.name), connection.connect)
            finally:
                os.close(directory)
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


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if argv and argv[0] == "_gate":
        return exec_gated(int(argv[1]), argv[2:])
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    host = commands.add_parser("serve", help="Claim an exact peer grant from the coordinator checkout")
    host.add_argument("--state-dir", default=STATE_DIRECTORY)
    host.add_argument("grant", type=identifier)
    host.add_argument("role", type=enrolled_role)
    host.add_argument("socket", help="Unused socket path in a private ignored coordinator directory")
    peer = commands.add_parser("run", help="Run the command in the current peer worktree after admission")
    peer.add_argument("grant", type=identifier)
    peer.add_argument("socket", help="Coordinator endpoint from this launch offer")
    peer.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)
    os.umask(0o077)
    if args.action == "run":
        if args.command[:1] == ["--"]:
            args.command = args.command[1:]
        if not args.command:
            parser.error("Provide the peer command after --.")
    try:
        key = secret_from_stdin()
        result = serve(args, key) if args.action == "serve" else run(args, key)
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
