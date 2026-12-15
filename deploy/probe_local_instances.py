#!/usr/bin/env python3
"""Verify automatic retained instance allocation and independent lifecycle."""

from contextlib import contextmanager, ExitStack
import os
import re
import shutil
import signal
import socket
import subprocess

from probe_multi_peer_mailbox import RB, ROOT, require, wait_for


def listening(port):
    with socket.socket() as connection:
        connection.settimeout(0.5)
        return connection.connect_ex(("127.0.0.1", port)) == 0


@contextmanager
def instance(*, restart=None):
    environment = dict(os.environ)
    environment.pop("REASONBRAID_LOCAL_HOST_APP", None)
    if restart is None:
        command = [RB, "instance", "start"]
    else:
        port, pg_port = restart
        environment.update(REASONBRAID_LOCAL_PORT=str(port), REASONBRAID_LOCAL_PG_PORT=str(pg_port))
        command = ["python3", "-B", "deploy/start_local_service.py"]
    result = subprocess.run(command, cwd=ROOT, env=environment, capture_output=True, text=True, timeout=85)
    require(result.returncode == 0, f"Could not start the private instance. {result.stderr.strip()}")
    onboarding = re.search(r"^http://127\.0\.0\.1:(\d+)/onboarding\?tenant_id=ten_\S+$",
                           result.stdout, re.MULTILINE)
    log = re.search(r"^Service log is at (\.project-data/reasonbraid-local/\d+/service/run-[a-zA-Z0-9_]+/service\.log)\.$",
                    result.stdout, re.MULTILINE)
    require(onboarding and log, "The launcher did not report its private instance and log")
    port = int(onboarding[1])
    log_path = ROOT / log[1]
    store = ROOT / ".project-data/reasonbraid-local" / str(port)
    require(log_path.resolve() == log_path and log_path.is_relative_to(store),
            "The launcher reported an unrelated service log")
    pid = int(log_path.with_name("supervisor.pid").read_text())
    process_query = ["ps", "-p", str(pid), "-o", "lstart=", "-o", "command="]
    command_line = subprocess.check_output(process_query, text=True)
    launched = re.search(rf"scripts/dev\.sh --prebuilt --retain-data --port {port} --pg-port (\d+)\s*$",
                         command_line)
    require(launched and os.getpgid(pid) == pid, "The instance does not have the recorded supervisor")
    pg_port = int(launched[1])
    log_bytes = log_path.read_text()
    try:
        require(port != pg_port and listening(port) and listening(pg_port),
                "The instance did not bind two separate live ports")
        yield port, pg_port, pid, onboarding[0], log_bytes
    finally:
        current = subprocess.run(process_query, capture_output=True, text=True)
        if current.returncode == 0:
            require(current.stdout == command_line, "The original supervisor's process ID was reused")
            os.kill(pid, signal.SIGTERM)
        wait_for(lambda: not listening(port) and not listening(pg_port)
                 and "ReasonBraid stopped." in log_path.read_text(),
                 f"the retained instance on {port} to stop", timeout=25)


def exercise():
    with socket.socket() as held, socket.socket() as database:
        held.bind(("127.0.0.1", 0))
        database.bind(("127.0.0.1", 0))
        port = str(held.getsockname()[1])
        blocked = subprocess.run(
            ["bash", "scripts/dev.sh", "--prebuilt", "--retain-data",
             "--port", port, "--pg-port", str(database.getsockname()[1])],
            cwd=ROOT, capture_output=True, text=True, timeout=15,
        )
        require(blocked.returncode == os.EX_TEMPFAIL and f"could not open port {port}" in blocked.stderr,
                "The retained launcher did not identify a confirmed port collision")

    with ExitStack() as running:
        with instance() as first:
            second = running.enter_context(instance())
            require(len({*first[:2], *second[:2]}) == 4 and first[2] != second[2],
                    "Independent instances shared a port or supervisor")
            require(first[3].split("=")[-1] != second[3].split("=")[-1],
                    "An automatic start reused the other instance's tenant")
        require(listening(second[0]) and listening(second[1]) and os.getpgid(second[2]) == second[2],
                "Stopping the first instance affected the second")
        with instance(restart=first[:2]) as recovered:
            require(recovered[3] == first[3] and "Reused the local database." in recovered[4],
                    "Restart changed the original retained database or tenant")
            require(listening(second[0]) and listening(second[1]), "Restart affected the second instance")
    for port, pg_port, *_ in (first, second):
        require(not listening(port) and not listening(pg_port), "A fixture stayed live after shutdown")
        store = ROOT / ".project-data/reasonbraid-local" / str(port)
        require(store.resolve() == store, "The retired fixture's storage changed")
        shutil.rmtree(store)
    print("Two automatic starts used four different ports and two supervisor groups.")
    print("Stopping and reopening the first retained its tenant and left the second instance running.")


if __name__ == "__main__":
    exercise()
