"""Dedicated source publication bridge shape; no Node/peer origin authority."""
import os
import socket
import threading

import harness_private_store as store
from harness_worker_control import prepare_channel


def prepare_bridge(control, bridge):
    """Mark the borrowed source endpoint before any watcher thread or exec.

    A later fixed Node launch supplies its stdio slot. This helper authenticates
    no creator/peer and accepts no descriptor numbers or alternative commands.
    """
    if (threading.current_thread() is not threading.main_thread()
            or threading.active_count() != 1
            or type(control) is not socket.socket or type(bridge) is not socket.socket):
        raise store.Refused('single-threaded original source bridge startup required')
    try:
        left, right = os.fstat(control.fileno()), os.fstat(bridge.fileno())
        if (control.fileno() == bridge.fileno()
                or (left.st_dev, left.st_ino) == (right.st_dev, right.st_ino)):
            raise store.Refused('source bridge must differ from parent control')
        prepare_channel(bridge)
    except OSError:
        raise store.Refused('private source bridge unavailable') from None
