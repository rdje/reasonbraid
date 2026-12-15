#!/usr/bin/env python3
"""Start the retained checkout service independently of the caller's terminal."""

import argparse
import fcntl
import os
from pathlib import Path
import re
import socket
import stat
import subprocess
import sys
import tempfile
import time

from request_local_reload import ROOT, require_private

sys.path.insert(0, str(ROOT / "scripts"))
from project_env import local_directory


STARTED = "ReasonBraid is running independently of its launch terminal."
PORT_ATTEMPTS = 32
START_ATTEMPTS = 3


def bind_port(listener: socket.socket, requested: int | None, service: str) -> None:
    try:
        listener.bind(("127.0.0.1", requested or 0))
    except OSError as error:
        if requested is None:
            raise
        raise ValueError(f"{service} port {requested} is unavailable ({error.strerror}).") from error


def reserve_new_instance(
    storage: Path, requested_port: int | None, requested_pg_port: int | None,
) -> tuple[str, str]:
    for _ in range(PORT_ATTEMPTS):
        with socket.socket() as server, socket.socket() as database:
            # Hold the explicit database port before asking the OS for an
            # automatic server port, so it cannot give both the same port.
            if requested_pg_port is not None:
                bind_port(database, requested_pg_port, "PostgreSQL")
            bind_port(server, requested_port, "ReasonBraid")
            if requested_pg_port is None:
                bind_port(database, None, "PostgreSQL")
            port = str(server.getsockname()[1])
            pg_port = str(database.getsockname()[1])
            try:
                # The HTTP port also names the retained store. Never adopt an
                # old enrollment just because its service is currently stopped.
                instance = storage / port
                instance.mkdir(mode=0o700)
            except FileExistsError:
                if requested_port is not None:
                    raise ValueError(
                        f"ReasonBraid port {port} already names a retained instance."
                        " Choose another port for a new instance."
                    ) from None
                continue
            (instance / "peer-lifetime-v1").touch(mode=0o600, exist_ok=False)
            return port, pg_port
    raise ValueError("could not select unused ports for a fresh local instance")


def start_new_instance(requested_port: int | None, requested_pg_port: int | None) -> int:
    state = ROOT / ".project-data"
    state.mkdir(mode=0o700, exist_ok=True)
    require_private(state, stat.S_ISDIR)
    lock = state / "reasonbraid-instance-start.lock"
    owner = os.open(lock, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    try:
        require_private(lock, stat.S_ISREG)
        # PostgreSQL and the server bind their own sockets. Serialize launches
        # between reserving the ports and confirming those binds.
        fcntl.flock(owner, fcntl.LOCK_EX)
        storage = local_directory(ROOT, ".project-data/reasonbraid-local")
        require_private(storage, stat.S_ISDIR)
        for _ in range(START_ATTEMPTS):
            port, pg_port = reserve_new_instance(storage, requested_port, requested_pg_port)
            status = start_service(port, pg_port)
            if status == 0:
                print(f"Instance ports are {port} for ReasonBraid and {pg_port} for PostgreSQL.")
            if status != os.EX_TEMPFAIL or requested_port is not None:
                return status
    finally:
        os.close(owner)
    return 1


def start_service(port: str, database_port: str) -> int:
    directory = local_directory(ROOT, f".project-data/reasonbraid-local/{port}/service")
    require_private(directory, stat.S_ISDIR)
    run = Path(tempfile.mkdtemp(prefix="run-", dir=directory))
    log = run / "service.log"
    command = [
        "bash", "scripts/dev.sh", "--prebuilt", "--retain-data",
        "--port", port, "--pg-port", database_port,
    ]
    with log.open("xb") as output:
        supervisor = subprocess.Popen(
            command,
            cwd=ROOT,
            env=dict(os.environ, REASONBRAID_LOCAL_SERVICE_START="1"),
            stdin=subprocess.DEVNULL,
            stdout=output,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
    started = False
    try:
        (run / "supervisor.pid").write_text(f"{supervisor.pid}\n", encoding="ascii")
        deadline = time.monotonic() + 55
        while supervisor.poll() is None and time.monotonic() < deadline:
            lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
            if STARTED in lines:
                started = True
                print("ReasonBraid is ready.")
                for line in lines:
                    if line.startswith(("Build ", f"http://127.0.0.1:{port}/onboarding?")):
                        print(line)
                print(f"Service log is at {log.relative_to(ROOT)}.")
                return 0
            time.sleep(0.1)
    finally:
        if not started and supervisor.poll() is None:
            supervisor.terminate()
            try:
                supervisor.wait(timeout=20)
            except subprocess.TimeoutExpired:
                print("ReasonBraid could not confirm that its attempted start stopped.", file=sys.stderr)
    print("ReasonBraid could not start a new local service.", file=sys.stderr)
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines()[-8:]:
        print(line, file=sys.stderr)
    print(f"Service log is at {log.relative_to(ROOT)}.", file=sys.stderr)
    return os.EX_TEMPFAIL if supervisor.returncode == os.EX_TEMPFAIL else 1


def valid_port(value: str) -> bool:
    return re.fullmatch(r"[1-9][0-9]{0,4}", value) is not None and int(value) <= 65535


def requested_port(value: str) -> int:
    if not valid_port(value):
        raise argparse.ArgumentTypeError("choose a port from 1 to 65535")
    return int(value)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--new", action="store_true", help="start a new retained instance")
    parser.add_argument("--port", type=requested_port, help="ReasonBraid port for a new instance")
    parser.add_argument("--pg-port", type=requested_port, help="PostgreSQL port for a new instance")
    options = parser.parse_args()
    if options.new:
        if options.port is not None and options.port == options.pg_port:
            parser.error("ReasonBraid and PostgreSQL need different ports")
        try:
            return start_new_instance(options.port, options.pg_port)
        except (OSError, ValueError) as error:
            print(f"ReasonBraid could not prepare a new local instance. {error}", file=sys.stderr)
            return 1
    if options.port is not None or options.pg_port is not None:
        parser.error("--port and --pg-port apply to --new")

    port = os.environ.get("REASONBRAID_LOCAL_PORT") or "4310"
    database_port = os.environ.get("REASONBRAID_LOCAL_PG_PORT") or "55432"
    if port == database_port or not all(map(valid_port, (port, database_port))):
        print("ReasonBraid needs two different port numbers from 1 to 65535.", file=sys.stderr)
        return 2
    try:
        return int(start_service(port, database_port) != 0)
    except (OSError, ValueError) as error:
        print(f"ReasonBraid could not prepare its local service. {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
