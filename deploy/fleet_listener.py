"""Tie foreground mailbox groups to the lifetime of one fleet watcher."""

import os
from pathlib import Path
from select import select
import subprocess
import sys
import time

from run_local_server import UNVERIFIED_SHUTDOWN, settle_group


# Distinguish a reported CLI failure after cleanup from a guard crash.
RECOVERY_FAILED = 10


def guard_listener(command):
    """Only the watcher holds the write end, including across abrupt exit."""
    if select([0], [], [], 0)[0]:
        return 0
    listener = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL, start_new_session=True)
    try:
        print(listener.pid, flush=True)
        while listener.poll() is None and not select([0], [], [], 0.1)[0]:
            pass
        status = listener.poll()
    finally:
        drained = settle_group(listener)
    if not drained:
        print(f"Could not confirm departure of mailbox group {listener.pid}.", file=sys.stderr)
        return UNVERIFIED_SHUTDOWN
    return 0 if status in (0, None) else RECOVERY_FAILED


def retire(guards):
    # Request all stops before waiting so multiple roles share one grace period.
    for guard in guards:
        guard.stdin.close()
    failed = []
    for guard in guards:
        try:
            if guard.wait(timeout=12) not in (0, RECOVERY_FAILED):
                failed.append(guard.pid)
        except subprocess.TimeoutExpired:
            failed.append(guard.pid)
    if failed:
        raise ValueError(f"Unverified mailbox group shutdown for guards {failed}.")


class FleetListeners:
    """Retain guards only for processes that acquired their own worker."""

    def __init__(self):
        self.guards = set()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        retire(self.guards)

    def reap(self):
        finished = {guard for guard in self.guards if guard.poll() is not None}
        retire(finished)
        self.guards.difference_update(finished)

    def recover(self, command, work, env, timeout, worker_pid):
        command = [*command, "--foreground"]
        deadline = time.monotonic() + timeout
        guard = subprocess.Popen([sys.executable, "-E", "-s", "-B", Path(__file__).resolve(), *command],
                                 cwd=work, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 start_new_session=True)
        try:
            with guard.stdout as startup:
                if not select([startup], [], [], timeout)[0]:
                    raise subprocess.TimeoutExpired(command, timeout)
                announcement = startup.readline()
                if not announcement:
                    raise ValueError("The fleet guard exited before launching its listener.")
                group = int(announcement)
            while (remaining := deadline - time.monotonic()) > 0:
                try:
                    code = guard.wait(timeout=min(remaining, 0.1))
                except subprocess.TimeoutExpired:
                    pid = worker_pid()
                    try:
                        if pid is not None and os.getpgid(pid) == group and guard.poll() is None:
                            self.guards.add(guard)
                            return subprocess.CompletedProcess(command, 0, "Foreground mailbox worker started.", "")
                    except ProcessLookupError:
                        pass
                else:
                    # An existing owner or a preserved stop returns immediately.
                    return subprocess.CompletedProcess(command, code, "No new mailbox supervisor required.",
                                                       "Foreground mailbox recovery failed.")
            raise subprocess.TimeoutExpired(command, timeout)
        finally:
            if guard not in self.guards:
                retire([guard])


if __name__ == "__main__":
    sys.exit(guard_listener(sys.argv[1:]))
