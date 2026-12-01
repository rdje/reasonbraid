"""Matched one-shot mailbox header custody; no key file, consumer or grant."""
import os
import re
import selectors
import threading
import time
import weakref

from harness_guest_input_capsule import _PrivateOwner
from harness_mailbox_input_match import match_inputs
from harness_mailbox_source_channel import _operation
from harness_mailbox_source_startup import MailboxSourceStartup
from harness_mailbox_source_wire import MailboxSourceData
import harness_private_store as store

PREFIX = b'header = "Authorization: Bearer '
SUFFIX = b'"\n'
MAX_HEADER_BYTES = len(PREFIX)+512+len(SUFFIX)
_HEADER = re.compile(re.escape(PREFIX)+rb'([A-Za-z0-9_.+=/-]{8,512})'+re.escape(SUFFIX))


class _HeaderState:
    """Original root retains actual bindings even when no alias is returned."""
    __slots__ = ('_startup', '_inputs', '_lock', '_value', '_complete', '_closed', '_deadline')

    def __init__(self, startup, inputs):
        self._startup, self._inputs = weakref.ref(startup), inputs
        self._lock, self._value = threading.RLock(), None
        self._complete, self._closed, self._deadline = False, False, startup.deadline

    def check(self, *, complete=True):
        with self._lock:
            startup = self._startup()
            if (startup is None or self._closed or complete and not self._complete
                    or complete and self._value is None
                    or startup._credential_state is not self
                    or startup.deadline != self._deadline):
                raise store.Refused('live original mailbox header state required')
            startup.check_preparation()
            capsule, profile, work, body, certificate, request = self._inputs
            match_inputs(capsule, profile=profile, work=work, body=body,
                         certificate=certificate, request=request,
                         call=startup.preparation_data.call)
            if profile.relative != startup.preparation_data.provider_profile:
                raise store.Refused('original mailbox provider profile required')
            if self._value is not None and self._value in request._reflection_shadow:
                raise store.Refused('mailbox header credential reflection refused')
            startup.check_preparation()

    def close(self):
        # Called outside the root lock: current checks hold this state lock
        # while rechecking the actual root, files and received leases.
        with self._lock:
            self._closed, self._value = True, None


class MailboxSourceCredential(_PrivateOwner):
    """Sealed alias to actual matched header custody; public checks only.

    The original root owns cleanup, including incomplete preparation. No key/
    header/FD getter, Clone, serialization or constructor from bytes or DATA.
    Anonymous bytes authenticate no original key file, Node or provider use.
    """
    __slots__ = ('_startup', '_state')

    def __init__(self):
        raise TypeError('original mailbox header preparation required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox source credential cannot be extended')

    def check(self):
        if self._startup._credential_state is not self._state:
            raise store.Refused('original mailbox header association required')
        self._state.check()

    def __repr__(self):
        return '<MailboxSourceCredential private original header; redacted>'


def _alias(startup, state):
    owner = object.__new__(MailboxSourceCredential)
    object.__setattr__(owner, '_startup', startup)
    object.__setattr__(owner, '_state', state)
    return owner


def _read_header(startup, state):
    cut = min(startup.deadline, startup.startup_started+5)
    data = bytearray()
    with selectors.DefaultSelector() as selector:
        selector.register(startup._header, selectors.EVENT_READ)
        while True:
            state.check(complete=False)
            startup._guard(cut)
            if not selector.select(min(.05, max(0, cut-time.monotonic()))):
                continue
            state.check(complete=False)
            startup._guard(cut)
            try:
                piece = os.read(startup._header, MAX_HEADER_BYTES+1-len(data))
            except (BlockingIOError, InterruptedError):
                continue
            state.check(complete=False)
            startup._guard(cut)
            if not piece:
                break
            data.extend(piece)
            if len(data) > MAX_HEADER_BYTES:
                raise store.Refused('bounded mailbox credential header required')
    matched = _HEADER.fullmatch(data)
    if matched is None:
        raise store.Refused('exact fixed mailbox credential header required')
    return matched.group(1)


def _prepare(startup, capsule, *, profile, work, body, certificate, request):
    if type(startup) is not MailboxSourceStartup:
        raise store.Refused('actual original mailbox source startup required')
    with _operation(startup, '_credential_attempted', writing=False):
        startup.check_preparation()
        if type(startup.preparation_data) is not MailboxSourceData:
            raise store.Refused('fixture mailbox source preparation required')
        state = _HeaderState(startup, (capsule, profile, work, body, certificate, request))
        with startup._lock:
            startup._guard()
            object.__setattr__(startup, '_credential_state', state)
        state.check(complete=False)  # Actual FD/file matching precedes material.
        value = _read_header(startup, state)
        with state._lock:
            if value in request._reflection_shadow:
                raise store.Refused('mailbox header credential reflection refused')
            state._value = value  # Retained before any final current checks.
            state.check(complete=False)
            with startup._lock:
                startup._guard(min(startup.deadline, startup.startup_started+5))
                state._complete = True
        return _alias(startup, state)
