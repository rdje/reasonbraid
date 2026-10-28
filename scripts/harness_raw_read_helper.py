"""One fixed quiescent raw read; never a worker, executable selector or grant."""
import fcntl
import math
import os
from pathlib import Path
import resource
import selectors
import socket
import stat
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness_guest_source_bridge import require_fixed_stdio
import harness_private_store as store
import harness_raw_read_protocol as wire
from harness_startup_rights import _StartupRightsReader, _drain, _raise_cleanup


def _guard(cut):
    if (type(cut) not in (int, float) or not math.isfinite(cut)
            or not 0 < cut-time.monotonic() <= 5):
        raise store.Refused('private raw read deadline expired or invalid')


def _roles():
    require_fixed_stdio()
    _, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    cap = wire.FD_CAP if hard == resource.RLIM_INFINITY else min(wire.FD_CAP, hard)
    if cap < 8:
        raise store.Refused('raw read descriptor reserve unavailable')
    resource.setrlimit(resource.RLIMIT_NOFILE, (cap, cap))  # Helper only.
    for fd, access in ((1, os.O_WRONLY), (2, os.O_RDONLY)):
        metadata = os.fstat(fd)
        if (not stat.S_ISFIFO(metadata.st_mode) or metadata.st_uid != os.geteuid()
                or fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE != access):
            raise store.Refused('fixed directional raw read pipes required')
        os.set_inheritable(fd, False)
        os.set_blocking(fd, False)
    channel = socket.socket(fileno=0)
    try:
        if (channel.family != socket.AF_UNIX or channel.type != socket.SOCK_STREAM
                or channel.getsockname() not in ('', b'')):
            raise store.Refused('fixed anonymous raw read socket required')
        # The peer may already have exited after queuing valid data. Local
        # shape is not origin; do not require a still-connected getpeername.
        os.set_inheritable(0, False)
        channel.setblocking(False)
        return channel
    except BaseException:
        channel.detach()
        raise


def _request(cut):
    data = bytearray()
    with selectors.DefaultSelector() as selector:
        selector.register(2, selectors.EVENT_READ)
        while len(data) < wire.REQUEST_BYTES:
            _guard(cut)
            if not selector.select(.05):
                continue
            try:
                part = os.read(2, wire.REQUEST_BYTES-len(data))
            except BlockingIOError:
                continue
            if not part:
                raise store.Refused('private raw read request closed')
            data.extend(part)
    return wire.parse_request(bytes(data))


class _Receiver(_StartupRightsReader):
    __slots__ = ('_channel', '_cut')
    _rights_capacity = 0

    def __init__(self, channel, cut):
        self._channel, self._cut = channel, cut

    def _wait(self, selector):
        while True:
            _guard(self._cut)
            events = selector.select(min(.05, max(0, self._cut-time.monotonic())))
            # Cancel/extra input wins even if raw bytes are simultaneously ready.
            if any(key.fd == 2 for key, _ in events):
                try:
                    data = os.read(2, 1)
                except BlockingIOError:
                    continue
                raise store.Refused('extra raw read request' if data else 'private raw read cancelled')
            if any(key.fd == 0 for key, _ in events):
                _guard(self._cut)
                return


def _receive(channel, minimum, maximum, cut):
    owned, failures, data = [], [], bytearray()
    status = wire.DATA
    try:
        reader = _Receiver(channel, cut)
        with selectors.DefaultSelector() as selector:
            selector.register(0, selectors.EVENT_READ)
            selector.register(2, selectors.EVENT_READ)
            while len(data) < minimum:
                part, ancillary = reader._piece(selector, maximum-len(data), owned)
                if ancillary or owned:
                    raise store.Refused('ancillary raw read data refused')
                if not part:
                    status = wire.EOF
                    break
                data.extend(part)
    except BaseException as error:
        failures.append(error)
    finally:
        closing, owned = tuple(owned), []  # Claim before close; no ambiguous retry.
        failures.extend(_drain(closing))
    _raise_cleanup(failures)
    return status, bytes(data)


def _emit(frame):
    # Error/cleanup publication is allowed after the read cut. It grants no new
    # I/O/work lifetime; the parent must recheck its own cut after the exact wait.
    cut = time.monotonic()+1
    remaining = memoryview(frame)
    with selectors.DefaultSelector() as selector:
        selector.register(1, selectors.EVENT_WRITE)
        while remaining:
            _guard(cut)
            if not selector.select(.05):
                continue
            try:
                count = os.write(1, remaining)
            except (BlockingIOError, InterruptedError):
                continue
            if count <= 0:
                raise store.Refused('private raw read result closed')
            remaining = remaining[count:]


def main():
    if (len(sys.argv) != 1 or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        return 2  # stderr2 is a request reader, never a diagnostic console.
    channel = None
    failures = []
    status, payload = wire.INCOMPLETE, b''
    try:
        cut = time.monotonic()+5
        channel = _roles()
        minimum, maximum = _request(cut)
        status, payload = _receive(channel, minimum, maximum, cut)
    except BaseException as error:
        failures.append(error)
    finally:
        if channel is not None:
            try:
                channel.detach()  # Physical stdio0 remains its original owner.
            except BaseException as error:
                failures.append(error)
    if failures:
        error = failures[0] if len(failures) == 1 else BaseExceptionGroup('raw read failures', failures)
        status = (wire.REFUSED if isinstance(error, store.Refused)
                  and error.__cause__ is None and error.__context__ is None else wire.ERROR)
        try:
            payload = wire.error_payload(error)
        except BaseException:
            # No truncated/unknown failure can be presented as complete or data.
            status, payload = wire.INCOMPLETE, b''
    try:
        _emit(wire.result_frame(status, payload))
    except BaseException:
        return 1  # Parent retains failed response/exit, never successful bytes.
    return 0 if status in (wire.DATA, wire.EOF, wire.REFUSED) else 1


if __name__ == '__main__':
    raise SystemExit(main())
