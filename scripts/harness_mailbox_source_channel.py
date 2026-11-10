"""Once original mailbox source clock/preparation I/O; no material or grant."""
from contextlib import contextmanager
import selectors
import time

from harness_mailbox_input_wire import MAX_FRAME_BYTES
from harness_mailbox_source_startup import MailboxSourceStartup
from harness_mailbox_source_wire import parse_preparation
import harness_private_store as store
from harness_startup_rights import _raise_cleanup

CLOCK_STARTED = b'RB-MAILBOX-SOURCE-CLOCK-1\n'


@contextmanager
def _operation(startup, attempt, *, writing):
    if type(startup) is not MailboxSourceStartup:
        raise store.Refused('actual mailbox source startup required')
    token = object()
    with startup._lock:
        if getattr(startup, attempt):
            raise store.Refused('mailbox source preparation I/O already attempted')
        object.__setattr__(startup, attempt, True)
        if startup._active is not None:
            raise store.Refused('mailbox source preparation I/O already active')
        startup._guard()
        if not writing and not startup._clock_sent:
            raise store.Refused('original mailbox source clock required')
        object.__setattr__(startup, '_active', (token, writing))
    failures = []
    try:
        yield
    except BaseException as error:
        failures.append(error)
        with startup._lock:
            if startup._failure is None:
                object.__setattr__(startup, '_failure', error)
            object.__setattr__(startup, '_stopped', True)
    finally:
        with startup._lock:
            if startup._active is not None and startup._active[0] is token:
                object.__setattr__(startup, '_active', None)
            if startup._stopped:
                try:
                    startup.close()  # Every selector in this scope has ended.
                except BaseException as error:
                    failures.append(error)
        _raise_cleanup(failures)


def _wait(startup, selector, cut):
    while True:
        startup._guard(cut)
        if selector.select(min(.05, max(0, cut-time.monotonic()))):
            startup._guard(cut)
            return


def _announce_clock(startup):
    with _operation(startup, '_clock_attempted', writing=True):
        cut = startup.startup_started+5
        remaining = memoryview(CLOCK_STARTED)
        with selectors.DefaultSelector() as selector:
            selector.register(startup._control.write_fileno(), selectors.EVENT_WRITE)
            while remaining:
                _wait(startup, selector, cut)
                try:
                    count = startup._control.send(remaining)
                except (BlockingIOError, InterruptedError):
                    continue
                if count <= 0:
                    raise store.Refused('mailbox source clock publisher closed')
                remaining = remaining[count:]
        with startup._lock:
            startup._guard(cut)
            object.__setattr__(startup, '_clock_sent', True)


def _bytes(startup, selector, count, cut):
    data = bytearray()
    while len(data) < count:
        _wait(startup, selector, cut)
        try:
            piece = startup._control.recv(count-len(data))
        except (BlockingIOError, InterruptedError):
            continue
        startup._guard(cut)
        if not piece:
            raise store.Refused('complete mailbox source preparation required')
        data.extend(piece)
    return bytes(data)


def _receive_preparation(startup):
    with _operation(startup, '_preparation_attempted', writing=False):
        cut = startup.startup_started+5
        with selectors.DefaultSelector() as selector:
            selector.register(startup._control, selectors.EVENT_READ)
            size = int.from_bytes(_bytes(startup, selector, 4, cut), 'big')
            if not 1 <= size <= MAX_FRAME_BYTES:
                raise store.Refused('bounded mailbox source preparation frame required')
            data = parse_preparation(_bytes(startup, selector, size, cut))
        # Anchor to the origin captured before bootstrap receipt. Waiting for
        # this frame can only consume its lifetime, never start another timer.
        with startup._lock:
            startup._guard(cut)
            object.__setattr__(startup, '_deadline',
                               startup.startup_started+data.lifetime_ms/1000)
            startup._guard()
            object.__setattr__(startup, '_offer', data)
        return data
