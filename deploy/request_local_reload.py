#!/usr/bin/env python3
"""Request a replacement from the local development service owner."""

import errno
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


def request_reload(control: Path) -> int:
    request_id = secrets.token_hex(16)
    fifo = control / "commands"
    require_private(fifo, stat.S_ISFIFO)
    fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
    try:
        # A whole request fits in one atomic pipe write.
        os.write(fd, f"reload {request_id}\n".encode("ascii"))
    finally:
        os.close(fd)

    reply = control / f"{request_id}.reply"
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        try:
            require_private(reply, stat.S_ISREG)
            status, message = reply.read_text(encoding="utf-8").splitlines()
        except FileNotFoundError:
            if not control.is_dir():
                break
            time.sleep(0.1)
            continue
        reply.unlink()
        if status not in {"ok", "error"}:
            raise ValueError("the local service sent an invalid reload result")
        print(message, file=sys.stdout if status == "ok" else sys.stderr)
        return int(status == "error")
    print("ReasonBraid did not confirm the reload. Check the original service terminal for the result.", file=sys.stderr)
    return 1


def main() -> int:
    port = os.environ.get("REASONBRAID_LOCAL_PORT") or "4310"
    if not re.fullmatch(r"[1-9][0-9]{0,4}", port) or int(port) > 65535:
        print("Set REASONBRAID_LOCAL_PORT to a port from 1 to 65535.", file=sys.stderr)
        return 2
    try:
        return request_reload(reload_control(port))
    except BlockingIOError:
        print("ReasonBraid is busy. Check the service terminal and try again.", file=sys.stderr)
    except OSError as error:
        if error.errno in {errno.ENOENT, errno.ENXIO, errno.EPIPE}:
            print("No reload-enabled ReasonBraid service was found. Start it once with 'make start'.", file=sys.stderr)
        else:
            print(f"ReasonBraid could not request the reload. {error}", file=sys.stderr)
    except ValueError as error:
        print(f"ReasonBraid could not request the reload. {error}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
