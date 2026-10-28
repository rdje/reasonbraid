"""Observe an owned session leader without releasing its PID before signals.

Trusted callers launch start_new_session=True and exclusively own reaping.
This signals the owned group and consumes the direct child; it does not prove
that hostile descendants cannot escape the group or claim a hard OS deadline.
"""

import ctypes
import errno
import math
import os
import signal
import subprocess
from subprocess import Popen as ChildProcess
import time
import sys

from harness_private_store import Refused


def available():
    if (not all(hasattr(os, name) for name in ("waitid", "P_PID", "WEXITED", "WNOHANG", "WNOWAIT"))
            or signal.getsignal(signal.SIGCHLD) != signal.SIG_DFL):
        raise Refused("exclusive unreaped child observation unavailable")


def exited_unreaped(child):
    if (not isinstance(child, ChildProcess) or child.returncode is not None
            or type(child.pid) is not int or child.pid <= 0):
        raise Refused("unreaped owned child required")
    try:
        result = os.waitid(os.P_PID, child.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT)
    except (OSError, AttributeError) as error:
        raise Refused("owned child observation unavailable") from error
    if result is not None and (type(result.si_pid) is not int or result.si_pid != child.pid):
        raise Refused("owned child observation changed")
    return result is not None


def only_exited_leader(child):
    """Darwin EPERM is never ignored merely because the leader exited.

    The public bounded group census must contain exactly our held zombie PID.
    Anything else, including an unavailable census, remains unknown/refused.
    """
    if sys.platform != "darwin" or not exited_unreaped(child):
        return False
    try:
        library = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
        query = library.proc_listpgrppids
        query.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_int]
        query.restype = ctypes.c_int
        values = (ctypes.c_int * 2)()
        ctypes.set_errno(0)
        count = query(child.pid, values, ctypes.sizeof(values))
        return count == 1 and ctypes.get_errno() == 0 and list(values) == [child.pid, 0]
    except (OSError, AttributeError):
        return False


def signal_group(child, sig, *, reap_deadline=None):
    try:
        os.killpg(child.pid, sig)
    except ProcessLookupError:
        return True  # nonexistent group, PID still held by our unreaped child
    except OSError as error:
        if error.errno != errno.EPERM:
            return False
        # Darwin can remove signalability before WNOWAIT exposes the exit.
        # For the final KILL only, spend the existing reap wait while keeping
        # this exact PID reserved. Exit alone never replaces the group census.
        if sys.platform == "darwin" and reap_deadline is not None:
            while not exited_unreaped(child):
                remaining = reap_deadline-time.monotonic()
                if remaining <= 0:
                    return False
                time.sleep(min(0.01, remaining))
        return only_exited_leader(child)
    return True


def kill_and_reap(child, *, grace=0.2):
    if type(grace) not in (int, float) or not math.isfinite(grace) or not 0 <= grace <= 3:
        raise Refused("finite owned cleanup grace required")
    # WNOWAIT verifies it is still our unreaped child even when already exited.
    # No poll/wait/signal handler or other thread may consume it before us.
    exited_unreaped(child)
    failed, errors = False, []
    try:
        failed = not signal_group(child, signal.SIGTERM)
        until = time.monotonic() + grace
        while time.monotonic() < until:
            if exited_unreaped(child):
                break
            time.sleep(min(0.01, max(0, until - time.monotonic())))
    except BaseException as error:
        # TERM/grace interruption must not enter a reaping finally before KILL.
        failed = True
        errors.append(error)
    reap_deadline = None
    try:
        reap_deadline = time.monotonic() + 1
    except BaseException as error:
        failed = True
        errors.append(error)
    try:
        failed = not signal_group(child, signal.SIGKILL, reap_deadline=reap_deadline) or failed
    except BaseException as error:
        failed = True
        errors.append(error)
    # The only reaping operation follows the LAST group signal attempt, even
    # after TERM/grace interruption. Failed confirmation still refuses; there
    # is no signal after consuming the direct PID.
    try:
        child.wait(timeout=1 if reap_deadline is None else
                   max(0, reap_deadline-time.monotonic()))
    except subprocess.TimeoutExpired as error:
        if not errors:
            raise Refused("owned child cleanup unconfirmed") from error
        errors.append(error)
    except BaseException as error:
        errors.append(error)
    if len(errors) == 1:
        raise errors[0]
    if errors:
        raise BaseExceptionGroup("owned child cleanup failures", errors) from None
    if failed:
        raise Refused("owned group signals unconfirmed")
