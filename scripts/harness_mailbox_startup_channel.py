"""Original mailbox preparation/publication I/O; no Node, Call or execution grant."""
from contextlib import contextmanager
import hashlib
import selectors
import time

from harness_mailbox_execute_wire import parse_execution
from harness_mailbox_input_wire import MAX_FRAME_BYTES
from harness_mailbox_startup import MailboxStartup
from harness_mailbox_startup_wire import readiness_frame
import harness_private_store as store
from harness_worker_control import write_channel_fd

CLOCK_STARTED = b'RB-MAILBOX-CLOCK-1\n'


@contextmanager
def _operation(startup, attempt, *, writing, clock=False, waiting=False):
    if type(startup) is not MailboxStartup:
        raise store.Refused('actual original mailbox startup required')
    token, active = object(), None
    try:
        with startup._lock:
            if getattr(startup, attempt):
                raise store.Refused('original mailbox preparation I/O already claimed')
            object.__setattr__(startup, attempt, True)
            if startup._receiving or startup._publishing:
                raise store.Refused('original mailbox preparation I/O already active')
            startup._guard()
            if clock:
                if startup._attempted:
                    raise store.Refused('mailbox clock must precede input receive')
                sources = None
            else:
                if (not startup._clock_sent or startup._sources is None
                        or not startup._sources.work_prepared
                        or waiting and not startup._ready_sent):
                    raise store.Refused('original complete mailbox preparation required')
                sources = startup.retained_profile_sources()
            active = '_publishing' if writing else '_receiving'
            object.__setattr__(startup, active, token)
        # No source lock is taken while holding the startup lock. Source checks
        # themselves borrow that startup for its original cancellation/cut.
        if sources is not None:
            sources.check_preparation()
        yield sources
    finally:
        if active is not None:
            with startup._lock:
                if getattr(startup, active) is token:
                    object.__setattr__(startup, active, False)


def _check(startup, sources):
    startup._guard()
    if sources is not None:
        sources.check_preparation()
    startup._guard()


def _publish(startup, sources, payload):
    remaining = memoryview(payload)
    with selectors.DefaultSelector() as selector:
        selector.register(write_channel_fd(startup._control), selectors.EVENT_WRITE)
        while remaining:
            _check(startup, sources)
            if not selector.select(min(.05, max(0, startup.deadline - time.monotonic()))):
                continue
            _check(startup, sources)
            try:
                count = startup._control.send(remaining)
            except (BlockingIOError, InterruptedError):
                continue
            if count <= 0:
                raise store.Refused('original mailbox preparation publisher closed')
            remaining = remaining[count:]
    _check(startup, sources)


def _announce_clock(startup):
    with _operation(startup, '_clock_attempted', writing=True, clock=True):
        _publish(startup, None, CLOCK_STARTED)
        with startup._lock:
            startup._guard()
            object.__setattr__(startup, '_clock_sent', True)


def _announce_readiness(startup):
    with _operation(startup, '_ready_attempted', writing=True) as sources:
        _publish(startup, sources, readiness_frame(startup.offer.scope_id))
        with startup._lock:
            startup._guard()
            object.__setattr__(startup, '_ready_sent', True)


def _wait_preparation_end(startup):
    with _operation(startup, '_wait_attempted', writing=False, waiting=True) as sources:
        with selectors.DefaultSelector() as selector:
            selector.register(startup._control, selectors.EVENT_READ)
            while True:
                _check(startup, sources)
                if not selector.select(min(.05, max(0, startup.deadline - time.monotonic()))):
                    continue
                _check(startup, sources)
                try:
                    data = startup._control.recv(1)
                except (BlockingIOError, InterruptedError):
                    continue
                _check(startup, sources)
                if data:
                    raise store.Refused('unexpected data after mailbox preparation')
                return 'parent_closed'


def _execution_bytes(startup, sources, count, *, initial=False):
    """Borrow the same original control owner through every partial read."""
    data = bytearray()
    with selectors.DefaultSelector() as selector:
        selector.register(startup._control, selectors.EVENT_READ)
        while len(data) < count:
            _check(startup, sources)
            if not selector.select(min(.05, max(0, startup.deadline - time.monotonic()))):
                continue
            _check(startup, sources)
            try:
                chunk = startup._control.recv(count - len(data))
            except (BlockingIOError, InterruptedError):
                continue
            _check(startup, sources)
            if not chunk:
                if initial and not data:
                    return None
                raise store.Refused('incomplete original mailbox execution publication')
            data.extend(chunk)
    _check(startup, sources)
    return bytes(data)


def _receive_execution(startup):
    with _operation(startup, '_wait_attempted', writing=False, waiting=True) as sources:
        # Only the claimed reader can terminate its startup on a read failure.
        # A duplicate/concurrent attempt must not cancel that original reader.
        try:
            header = _execution_bytes(startup, sources, 4, initial=True)
            if header is None:
                return None
            size = int.from_bytes(header, 'big')
            if not 1 <= size <= MAX_FRAME_BYTES:
                raise store.Refused('bounded original mailbox execution publication required')
            data = parse_execution(_execution_bytes(startup, sources, size))
            if (data.scope_id != startup.offer.scope_id
                    or data.input_sha256 != hashlib.sha256(startup.input).hexdigest()):
                raise store.Refused('original mailbox execution input/scope mismatch')
            _check(startup, sources)
            with startup._lock:
                startup._guard()
                object.__setattr__(startup, '_execution', data)
            return data
        except BaseException:
            startup.close()
            raise
