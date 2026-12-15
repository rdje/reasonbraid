"""A time-limited test descendant whose exact liveness is visible through a lock."""

import fcntl
import shlex
import sys


def launch_descendant(path):
    hold = """
import fcntl, pathlib, sys, time
with pathlib.Path(sys.argv[1]).open('x+') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    time.sleep(20)
"""
    command = shlex.join([sys.executable, "-B", "-c", hold, str(path)])
    return f"{command} </dev/null >/dev/null 2>&1 &\n"


def descendant_is_live(path):
    try:
        with path.open("r+") as held:
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        return True
    except FileNotFoundError:
        pass
    return False
