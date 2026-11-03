"""Test-only observation of the unchanged serial probe's actual socket reads."""
import fcntl
import json
import os
from pathlib import Path
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'CLAUDE.md').is_file())
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import serial_pool_bootstrap_probe as probe


def trace(event, fd, **fields):
    held = os.fstat(fd)
    print(json.dumps(dict(event=event, fd=fd, inode=held.st_ino, mode=held.st_mode,
                          flags=fcntl.fcntl(fd, fcntl.F_GETFL), **fields)),
          file=sys.stderr, flush=True)


original_exact = probe.exact


def exact(fd, size, cut, *, stream=None):
    trace('before-exact', fd, size=size, socket=stream is not None)

    class Receiver:
        def recv(self, count):
            result = stream.recv(count)
            trace('recv', fd, count=count, data=result.hex())
            return result

    return original_exact(fd, size, cut, stream=Receiver() if stream is not None else None)


probe.exact = exact
probe.main()
