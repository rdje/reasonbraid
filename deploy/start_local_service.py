#!/usr/bin/env python3
"""Start the retained checkout service independently of the caller's terminal."""

import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile
import time

from request_local_reload import ROOT, require_private

sys.path.insert(0, str(ROOT / "scripts"))
from project_env import local_directory


STARTED = "ReasonBraid is running independently of its launch terminal."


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
    return 1


def main() -> int:
    port = os.environ.get("REASONBRAID_LOCAL_PORT") or "4310"
    database_port = os.environ.get("REASONBRAID_LOCAL_PG_PORT") or "55432"
    ports = (port, database_port)
    if port == database_port or not all(
        re.fullmatch(r"[1-9][0-9]{0,4}", number) and int(number) <= 65535
        for number in ports
    ):
        print("ReasonBraid needs two different port numbers from 1 to 65535.", file=sys.stderr)
        return 2
    try:
        return start_service(port, database_port)
    except (OSError, ValueError) as error:
        print(f"ReasonBraid could not prepare its local service. {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
