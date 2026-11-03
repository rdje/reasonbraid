"""R1198 diagnostic only: contrast I/O on actual held transferred sockets."""
import array
import ctypes
import errno
import fcntl
import json
import os
from pathlib import Path
import selectors
import sys
import termios

ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'CLAUDE.md').is_file())
assert len(sys.argv) == 2 and sys.argv[1] in ('recv', 'osread', 'libc', 'poll')
mode = sys.argv.pop()
sys.path.insert(0, str(ROOT / 'scripts/tests'))
import serial_pool_bootstrap_probe as probe

if mode == 'poll':
    selectors.DefaultSelector = selectors.PollSelector

native = ctypes.CDLL(None, use_errno=True)
native.recv.argtypes = (ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int)
native.recv.restype = ctypes.c_ssize_t
original_exact = probe.exact


def available(fd):
    count = array.array('i', [0])
    fcntl.ioctl(fd, termios.FIONREAD, count, True)
    return count[0]


def exact(fd, size, cut, *, stream=None):
    if stream is None:
        return original_exact(fd, size, cut)
    assert fd == stream.fileno() and 0 < size <= 2

    class Receiver:
        def recv(self, count):
            assert 0 < count <= 2
            before = available(fd)
            if mode == 'osread':
                result = os.read(fd, count)
            elif mode == 'libc':
                buffer = ctypes.create_string_buffer(count)
                length = native.recv(fd, buffer, count, 0)
                if length < 0:
                    code = ctypes.get_errno()
                    if code in (errno.EAGAIN, errno.EWOULDBLOCK):
                        raise BlockingIOError(code, os.strerror(code))
                    if code == errno.EINTR:
                        raise InterruptedError(code, os.strerror(code))
                    raise OSError(code, os.strerror(code))
                result = buffer.raw[:length]
            else:
                result = stream.recv(count)
            print(json.dumps({'mode': mode, 'fd': fd, 'available_before': before,
                              'available_after': available(fd), 'data': result.hex()}),
                  file=sys.stderr, flush=True)
            return result

    return original_exact(fd, size, cut, stream=Receiver())


probe.exact = exact
probe.main()
