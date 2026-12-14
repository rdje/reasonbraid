#!/usr/bin/env python3
"""Keep one checkout server and its child process group under the retained launcher."""

import argparse
import os
from select import select
import signal
import stat
import subprocess
import sys
import time


UNVERIFIED_SHUTDOWN = 125
STOP_STAGES = ((signal.SIGTERM, 2), (signal.SIGKILL, 3))


def group_present(server):
    server.poll()
    try:
        os.killpg(server.pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        # A dying Darwin group can report EPERM until its children are reaped.
        return True
    return True


def settle_group(server):
    if server.poll() is None:
        try:
            server.terminate()
            server.wait(timeout=5)
        except (ProcessLookupError, subprocess.TimeoutExpired):
            pass
    for signum, seconds in STOP_STAGES:
        if not group_present(server):
            return True
        try:
            os.killpg(server.pid, signum)
        except ProcessLookupError:
            return True
        except PermissionError:
            pass
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if not group_present(server):
                return True
            time.sleep(0.05)
    return not group_present(server)


def run(owner, command):
    stopping = False

    def request_stop(_signum, _frame):
        nonlocal stopping
        stopping = True

    for signum in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(signum, request_stop)

    pipe = os.open(owner, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW | os.O_CLOEXEC)
    try:
        if not stat.S_ISFIFO(os.fstat(pipe).st_mode):
            raise ValueError("The retained launcher's lifetime endpoint is not a FIFO.")
        if stopping or select([pipe], [], [], 0)[0]:
            return 0
        server = subprocess.Popen(command, start_new_session=True)
        try:
            while server.poll() is None and not stopping:
                if select([pipe], [], [], 0.1)[0]:
                    break
            status = server.poll()
        finally:
            drained = settle_group(server)
        if not drained:
            print(f"ReasonBraid could not confirm departure of its server process group {server.pid}.", file=sys.stderr)
            return UNVERIFIED_SHUTDOWN
        if status is None or status == 0:
            return 0
        if status < 0:
            return 128 - status
        return 1 if status == UNVERIFIED_SHUTDOWN else status
    finally:
        os.close(pipe)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("owner", help="private FIFO held open by the retained checkout launcher")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if not args.command:
        parser.error("The retained launcher must supply its server command.")
    try:
        return run(args.owner, args.command)
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    sys.exit(main())
