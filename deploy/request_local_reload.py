#!/usr/bin/env python3
"""Request a reload or stop from the retained local service owner."""

import argparse
import errno
import json
import os
import re
import secrets
import stat
import sys
import time
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def require_local_directory(path: Path) -> None:
    device = ROOT.stat().st_dev
    current = ROOT
    for part in path.relative_to(ROOT).parts:
        current /= part
        metadata = current.lstat()
        if not stat.S_ISDIR(metadata.st_mode) or metadata.st_dev != device:
            raise ValueError(f"{current.relative_to(ROOT)} is not a directory on the repository volume")


def require_private(path: Path, check_type: Callable[[int], bool]) -> None:
    metadata = path.lstat()
    if (
        not check_type(metadata.st_mode)
        or metadata.st_dev != ROOT.stat().st_dev
        or metadata.st_uid != os.geteuid()
        or metadata.st_mode & 0o077
    ):
        raise ValueError(f"{path.relative_to(ROOT)} is not a private local control path")


def reload_control(port: str) -> Path:
    store = ROOT / ".project-data" / "reasonbraid-local" / port
    require_local_directory(store)
    require_private(store, stat.S_ISDIR)
    locator = store / "reload.locator"
    require_private(locator, stat.S_ISREG)
    relative = locator.read_text(encoding="ascii").strip()
    if not re.fullmatch(r"target/dev-runtime\.[A-Za-z0-9]{6}/reload", relative):
        raise ValueError("the local reload address is invalid")
    control = ROOT / relative
    require_local_directory(control)
    require_private(control.parent, stat.S_ISDIR)
    require_private(control, stat.S_ISDIR)
    return control


def request(control: Path, action: str, *, store: Path | None = None) -> int:
    request_id = secrets.token_hex(16)
    fifo = control / "commands"
    require_private(fifo, stat.S_ISFIFO)
    fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
    try:
        # A whole request fits in one atomic pipe write.
        os.write(fd, f"{action} {request_id}\n".encode("ascii"))
    finally:
        os.close(fd)

    # A stop result survives deletion of the launcher's runtime directory.
    reply = (store / f"stop-{request_id}.reply" if store is not None
             else control / f"{request_id}.reply")
    deadline = time.monotonic() + (90 if store is not None else 60)
    while time.monotonic() < deadline:
        try:
            require_private(reply, stat.S_ISREG)
            status, message = reply.read_text(encoding="utf-8").splitlines()
        except FileNotFoundError:
            if store is None and not control.is_dir():
                break
            time.sleep(0.1)
            continue
        reply.unlink()
        if status not in {"ok", "error"}:
            raise ValueError(f"the local service sent an invalid {action} result")
        print(message, file=sys.stdout if status == "ok" else sys.stderr)
        return int(status == "error")
    print(f"ReasonBraid did not confirm the {action}. Check the instance's service log or terminal.",
          file=sys.stderr)
    return 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stop", metavar="PORT", help="stop the selected retained instance")
    options = parser.parse_args()
    action = "stop" if options.stop is not None else "reload"
    port = options.stop if options.stop is not None else os.environ.get("REASONBRAID_LOCAL_PORT") or "4310"
    if not re.fullmatch(r"[1-9][0-9]{0,4}", port) or int(port) > 65535:
        message = ("Choose a ReasonBraid port from 1 to 65535." if action == "stop"
                   else "Set REASONBRAID_LOCAL_PORT to a port from 1 to 65535.")
        print(message, file=sys.stderr)
        return 2
    try:
        control = reload_control(port)
        if action == "reload":
            return request(control, action)
        record = control / "instance.json"
        require_private(record, stat.S_ISREG)
        with record.open("rb") as source:
            instance = json.loads(source.read(2048))
        if not isinstance(instance, dict) or instance.get("port") != int(port):
            raise ValueError("the live instance record does not match the selected port")
        if instance.get("stop_protocol") != 1:
            raise ValueError("the running launcher needs a retained restart to accept this command")
        store = ROOT / ".project-data" / "reasonbraid-local" / port
        return request(control, action, store=store)
    except BlockingIOError:
        print("ReasonBraid is busy. Check the service terminal and try again.", file=sys.stderr)
    except OSError as error:
        if error.errno in {errno.ENOENT, errno.ENXIO, errno.EPIPE}:
            message = (f"No running retained ReasonBraid instance was found on port {port}."
                       if action == "stop" else
                       "No reload-enabled ReasonBraid service was found. Start it once with 'make start'.")
            print(message, file=sys.stderr)
        else:
            print(f"ReasonBraid could not request the {action}. {error}", file=sys.stderr)
    except ValueError as error:
        print(f"ReasonBraid could not request the {action}. {error}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
