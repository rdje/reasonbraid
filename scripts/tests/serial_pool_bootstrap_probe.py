"""Fixed test receiver for the unselected Rust sender, not its product factory."""
import fcntl
import os
from pathlib import Path
import selectors
import signal
import socket
import stat
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from harness_startup_rights import _StartupRightsReader, _drain, _raise_cleanup, _startup

PREFIX = b'RB-SERIAL-PIPES-1\n'


class Reader(_StartupRightsReader):
    __slots__ = ('_channel', '_cut')
    _rights_capacity = 18

    def __init__(self, channel, cut):
        self._channel, self._cut = channel, cut


def exact(fd, size, cut, *, stream=None):
    result = bytearray()
    with selectors.DefaultSelector() as selector:
        selector.register(fd, selectors.EVENT_READ)
        while len(result) < size:
            assert time.monotonic() < cut
            if not selector.select(min(.05, max(0, cut-time.monotonic()))):
                continue
            try:
                part = stream.recv(size-len(result)) if stream is not None else os.read(fd, size-len(result))
            except (BlockingIOError, InterruptedError):
                continue
            assert part
            result.extend(part)
    return bytes(result)


def eof(fd, cut, *, stream=None):
    with selectors.DefaultSelector() as selector:
        selector.register(fd, selectors.EVENT_READ)
        while True:
            assert time.monotonic() < cut
            if not selector.select(min(.05, max(0, cut-time.monotonic()))):
                continue
            try:
                part = stream.recv(1) if stream is not None else os.read(fd, 1)
            except (BlockingIOError, InterruptedError):
                continue
            assert part == b''
            return


def main():
    assert (len(sys.argv) == 1 and sys.flags.isolated and sys.flags.no_site
            and sys.flags.ignore_environment and sys.dont_write_bytecode)
    _startup()
    cut = time.monotonic()+5
    owned, failures = [], []
    channel = None
    saved = signal.pthread_sigmask(signal.SIG_BLOCK,
        signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP})
    try:
        channel = socket.socket(fileno=0)  # Borrow physical stdin; detach below.
        os.set_inheritable(0, False)
        channel.setblocking(False)
        reader = Reader(channel, cut)
        with selectors.DefaultSelector() as selector:
            selector.register(channel, selectors.EVENT_READ)
            first, _ = reader._piece(selector, 1, owned)
            first_imports = len(owned)
            assert first+reader._read(selector, len(PREFIX)-1, owned) == PREFIX
            count = reader._read(selector, 1, owned)[0]
            assert 1 <= count <= 8 and first_imports == len(owned) == 2+2*count
            trailing, ancillary = reader._piece(selector, 1, owned)
            assert trailing == b'' and not ancillary and len(owned) == 2+2*count
        for index, fd in enumerate(owned):
            held = os.fstat(fd)
            assert held.st_uid == os.geteuid()
            assert not os.get_inheritable(fd) and not os.get_blocking(fd)
            access = fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE
            if index == 1:
                assert stat.S_ISFIFO(held.st_mode) and access == os.O_WRONLY
            elif index == 0 or index % 2 == 1:
                assert stat.S_ISFIFO(held.st_mode) and access == os.O_RDONLY
            else:
                assert stat.S_ISSOCK(held.st_mode)
                stream = socket.socket(fileno=fd)
                try:
                    assert stream.family == socket.AF_UNIX and stream.type == socket.SOCK_STREAM
                    assert stream.getsockname() in ('', b'')
                finally:
                    stream.detach()
        assert os.write(owned[1], b'ADOP'+bytes((count,))) == 5
        assert exact(owned[0], 7, cut) == b'CONTROL'
        for index in range(count):
            stream = socket.socket(fileno=owned[2+2*index])
            try:
                assert exact(stream.fileno(), 2, cut, stream=stream) == bytes((73, index+1))
                eof(stream.fileno(), cut, stream=stream)
            finally:
                stream.detach()
            fd = owned[3+2*index]
            assert exact(fd, 2, cut) == bytes((82, index+1))
            eof(fd, cut)
        assert os.write(owned[1], b'POOL'+bytes((count,))) == 5
    except BaseException as error:
        failures.append(error)
    finally:
        closing = tuple(owned)
        owned.clear()
        failures.extend(_drain(closing))
        if channel is not None:
            try:
                channel.detach()
            except BaseException as error:
                failures.append(error)
        try:
            signal.pthread_sigmask(signal.SIG_SETMASK, saved)
        except BaseException as error:
            failures.append(error)
    _raise_cleanup(failures)


if __name__ == '__main__':
    main()
