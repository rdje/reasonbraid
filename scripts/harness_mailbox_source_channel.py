"""Once source preparation/readiness/publication I/O; no Node or use grant."""
from contextlib import contextmanager
from dataclasses import asdict
import selectors
import time

from harness_mailbox_input_wire import MAX_FRAME_BYTES
from harness_mailbox_source_startup import MailboxSourceStartup
from harness_mailbox_source_wire import parse_preparation, parse_system_preparation
import harness_mailbox_source_messages as messages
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


def _receive_preparation(startup, *, system=False):
    decode = parse_system_preparation if system else parse_preparation
    with _operation(startup, '_preparation_attempted', writing=False):
        cut = startup.startup_started+5
        with selectors.DefaultSelector() as selector:
            selector.register(startup._control, selectors.EVENT_READ)
            size = int.from_bytes(_bytes(startup, selector, 4, cut), 'big')
            if not 1 <= size <= MAX_FRAME_BYTES:
                raise store.Refused('bounded mailbox source preparation frame required')
            data = decode(_bytes(startup, selector, size, cut))
        # Anchor to the origin captured before bootstrap receipt. Waiting for
        # this frame can only consume its lifetime, never start another timer.
        with startup._lock:
            startup._guard(cut)
            object.__setattr__(startup, '_deadline',
                               startup.startup_started+data.lifetime_ms/1000)
            startup._guard()
            object.__setattr__(startup, '_offer', data)
        return data


def _unused_call(startup, *, full=True):
    startup.check_preparation()
    call = startup.retained_source_call()
    if call is None or call.used:
        raise store.Refused('actual complete unused mailbox source call required')
    if full:
        call.check()
    return call


def _call_labels(startup):
    # Re-encode only immutable received labels. No new Call/source owner is
    # reconstructed; _unused_call checks the actual root-retained preparation.
    return {'protocol':5, 'kind':'guest_mailbox_call', **asdict(startup.preparation_data.call)}


def _announce_readiness(startup):
    with _operation(startup, '_ready_attempted', writing=True):
        _unused_call(startup)
        cut = min(startup.deadline, startup.startup_started+5)
        with startup._lock:
            startup._guard(cut)
            # Capture once before publishing. Delaying the later read cannot
            # restart its bounded wait or extend the original overall lifetime.
            object.__setattr__(startup, '_dispatch_cut', min(startup.deadline, time.monotonic()+5))
        frame = messages.ready_frame({'protocol':5, 'kind':messages.READY,
            'call':_call_labels(startup), 'response_bytes':messages.MAX_RESPONSE_BYTES})
        remaining = memoryview(frame)
        with selectors.DefaultSelector() as selector:
            selector.register(startup._control.write_fileno(), selectors.EVENT_WRITE)
            while remaining:
                # Only immutable labels are being sent. Check actual root/
                # pipe/header/unused-call custody per fragment, with full input
                # matching before and after the complete publication.
                _unused_call(startup, full=False)
                _wait(startup, selector, cut)
                _unused_call(startup, full=False)
                try:
                    count = startup._control.send(remaining)
                except (BlockingIOError, InterruptedError):
                    continue
                if count <= 0:
                    raise store.Refused('mailbox source readiness publisher closed')
                remaining = remaining[count:]
        _unused_call(startup)
        with startup._lock:
            startup._guard(cut)
            object.__setattr__(startup, '_ready_sent', True)


def _receive_dispatch(startup):
    with _operation(startup, '_dispatch_attempted', writing=False):
        _unused_call(startup)
        if not startup._ready_sent or startup._dispatch_cut is None:
            raise store.Refused('actual original source readiness required')
        cut = startup._dispatch_cut
        buffer, size = bytearray(), None
        with selectors.DefaultSelector() as selector:
            selector.register(startup._control, selectors.EVENT_READ)
            while True:
                _unused_call(startup, full=False)
                _wait(startup, selector, cut)
                _unused_call(startup, full=False)
                try:
                    piece = startup._control.recv(MAX_FRAME_BYTES+5-len(buffer))
                except (BlockingIOError, InterruptedError):
                    continue
                startup._guard(cut)
                if not piece:
                    if buffer:
                        raise store.Refused('complete original mailbox dispatch required')
                    startup.close()
                    return None
                buffer.extend(piece)
                if size is None and len(buffer) >= 4:
                    size = int.from_bytes(buffer[:4], 'big')
                    if not 1 <= size <= MAX_FRAME_BYTES:
                        raise store.Refused('bounded original mailbox dispatch required')
                if size is not None and len(buffer) >= size+4:
                    if len(buffer) != size+4:
                        raise store.Refused('extra mailbox dispatch input refused')
                    data = messages.parse_dispatch(bytes(buffer[4:]))
                    if data.call != startup.preparation_data.call:
                        raise store.Refused('original complete mailbox Call labels required')
                    _unused_call(startup)
                    with startup._lock:
                        startup._guard(cut)
                        object.__setattr__(startup, '_dispatch', data)
                    return data


def _check_dispatch(startup):
    if type(startup) is not MailboxSourceStartup:
        raise store.Refused('actual mailbox source startup required')
    _unused_call(startup)
    if (not startup._ready_sent or startup._dispatch is None
            or startup._dispatch.call != startup.preparation_data.call):
        raise store.Refused('actual matched original dispatch receive required')
    startup._guard()  # Receiving labels never renews the overall use cut.
