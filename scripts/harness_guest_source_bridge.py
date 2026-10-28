"""Dedicated source publication bridge shape; no Node/peer origin authority."""
import errno
import fcntl
import os
import socket
import stat
import sys
import threading

import harness_private_store as store
from harness_worker_control import prepare_channel, is_control_channel


def require_fixed_stdio():
    """Refuse ambient inherited FDs at fixed entry, before resources or threads.

    This is read-only inspection, never a closing table sweep. The kernel's FD
    directory is an OS dependency, not project storage. Its own transient listing
    descriptor has closed on return; only EBADF entries may be ignored. The fixed
    mains call this before duplicating their three original stdio roles.
    """
    if (threading.current_thread() is not threading.main_thread()
            or threading.active_count() != 1 or sys.platform not in ('darwin', 'linux')):
        raise store.Refused('single-threaded fixed stdio startup required')
    try:
        for name in os.listdir('/dev/fd'):
            if not name.isascii() or not name.isdecimal():
                raise store.Refused('kernel descriptor inventory required')
            fd = int(name)
            if fd <= 2:
                continue
            try:
                fcntl.fcntl(fd, fcntl.F_GETFD)
            except OSError as error:
                if error.errno == errno.EBADF:
                    continue
                raise
            raise store.Refused('unexpected inherited descriptor at fixed startup')
    except OSError:
        raise store.Refused('fixed startup descriptor inventory unavailable') from None


def prepare_bridge(control, bridge):
    """Mark the borrowed source endpoint before any watcher thread or exec.

    A later fixed Node launch supplies its stdio slot. This helper authenticates
    no creator/peer and accepts no descriptor numbers or alternative commands.
    """
    if (threading.current_thread() is not threading.main_thread()
            or threading.active_count() != 1
            or not is_control_channel(control) or type(bridge) is not socket.socket):
        raise store.Refused('single-threaded original source bridge startup required')
    try:
        prepare_channel(control)
        left, right = os.fstat(control.fileno()), os.fstat(bridge.fileno())
        if (control.fileno() == bridge.fileno()
                or (type(control) is socket.socket
                    and (left.st_dev, left.st_ino) == (right.st_dev, right.st_ino))):
            raise store.Refused('source bridge must differ from parent control')
        prepare_channel(bridge)
    except OSError:
        raise store.Refused('private source bridge unavailable') from None


def require_bootstrap_bridge():
    """Check the fixed socket roles before retiring bootstrap slot0.

    Local shape proves no launcher identity. In particular the source bridge
    must not alias the socket whose directions the fixed factory will retire.
    """
    bootstrap, bridge = os.fstat(0), os.fstat(1)
    if (not stat.S_ISSOCK(bootstrap.st_mode) or not stat.S_ISSOCK(bridge.st_mode)
            or (bootstrap.st_dev, bootstrap.st_ino) == (bridge.st_dev, bridge.st_ino)):
        raise store.Refused('distinct fixed bootstrap and source sockets required')
