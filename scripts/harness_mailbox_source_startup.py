"""Unselected mailbox source bootstrap; physical custody, never a Node grant.

The fixed caller adopts before any watcher/runtime/other descriptor actor. This
closed family owns control read/write and an anonymous key-header reader. It
reads no key material. The original launcher supplies pairing and provenance.
"""
import fcntl
import os
import selectors
import signal
import socket
import stat
import threading
import time

import harness_data_control as control
from harness_guest_input_capsule import _PrivateOwner
import harness_private_store as store
from harness_provider_credentials import guard
from harness_startup_rights import _StartupRightsReader, _startup, _drain, _raise_cleanup
from harness_worker_control import prepare_channel

BOOTSTRAP = b'RB-MAILBOX-SOURCE-PIPES-1\n'


class _Reader(_StartupRightsReader):
    __slots__ = ('_channel', '_cut')
    _rights_capacity = 3

    def __init__(self, channel, cut):
        self._channel, self._cut = channel, cut


class MailboxSourceCleanupPending(RuntimeError):
    """Retain actual source imports until the active I/O scope has returned."""
    def __init__(self, owner, causes=()):
        super().__init__('original mailbox source I/O cleanup remains owned')
        self.owner, self.causes = owner, tuple(causes)

    def finish_cleanup(self):
        self.owner.finish()


class MailboxSourceStartup(_PrivateOwner):
    """Own actual imports until every consumer/selector borrow has ended.

    close() stops new I/O and control writes; it retains both readers. The
    fixed caller must join every borrow before finish() drains those readers.
    No key/header-FD getter, material read, task/command selector or grant exists.
    Python-local types and pipe metadata authenticate neither key nor creator.
    """
    __slots__ = ('_pending', '_control', '_header', '_header_pin', '_lock',
                 '_started', '_stopped', '_finished', '_errors', '_deadline',
                 '_clock_attempted', '_clock_sent', '_preparation_attempted',
                 '_active', '_offer', '_failure', '_credential_attempted',
                 '_credential_state', '_finish_lock', '_stdin_attempted', '_stdin_state',
                 '_cancel', '_native_used', '_native_active', '_native_pending',
                 '_source_call_attempted', '_source_call_state', '_ready_attempted',
                 '_ready_sent', '_dispatch_attempted', '_dispatch_cut', '_dispatch',
                 '_publication_attempted', '_publication_state', '_response_attempted',
                 '_completion_attempted', '_parent_attempted', '_parent_state', '__weakref__')

    def __init__(self):
        raise TypeError('fixed mailbox source startup required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox source startup cannot be extended')

    @classmethod
    def from_stdio(cls):
        """Once receive three fixed pipe roles on slot0 and complete EOF.

        Native receipt owns every actual import before ancillary labels or
        roles are interpreted. Share the serial/one-call bootstrap claim so a
        failed family cannot retry through a different public startup factory.
        """
        started = time.monotonic()
        with control._claim_lock:
            if control._claimed:
                raise store.Refused('fixed control bootstrap already attempted')
            control._claimed = True
        _startup()
        owner = object.__new__(cls)
        for name, value in (('_pending', []), ('_control', None), ('_header', -1),
                            ('_header_pin', None), ('_lock', threading.RLock()),
                            ('_started', started), ('_stopped', False),
                            ('_finished', False), ('_errors', []), ('_deadline', started+5),
                            ('_clock_attempted', False), ('_clock_sent', False),
                            ('_preparation_attempted', False), ('_active', None),
                            ('_offer', None), ('_failure', None),
                            ('_credential_attempted', False), ('_credential_state', None),
                            ('_finish_lock', threading.RLock()), ('_stdin_attempted', False),
                            ('_stdin_state', None), ('_cancel', threading.Event()),
                            ('_native_used', False), ('_native_active', None), ('_native_pending', None),
                            ('_source_call_attempted', False), ('_source_call_state', None),
                            ('_ready_attempted', False), ('_ready_sent', False),
                            ('_dispatch_attempted', False), ('_dispatch_cut', None), ('_dispatch', None),
                            ('_publication_attempted', False), ('_publication_state', None),
                            ('_response_attempted', False), ('_completion_attempted', False),
                            ('_parent_attempted', False), ('_parent_state', None)):
            object.__setattr__(owner, name, value)
        channel = saved = None
        received_eof = False
        cut, failures = started+5, []
        try:
            saved = signal.pthread_sigmask(signal.SIG_BLOCK,
                signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP})
            channel = socket.socket(fileno=0)  # Borrow; detach on every path.
            prepare_channel(channel)
            reader = _Reader(channel, cut)
            with selectors.DefaultSelector() as selector:
                selector.register(channel, selectors.EVENT_READ)
                first, _ = reader._piece(selector, 1, owner._pending)
                if not first or len(owner._pending) != 3:
                    raise store.Refused('three mailbox source pipes on first byte required')
                prefix = first+reader._read(selector, len(BOOTSTRAP)-1, owner._pending)
                if prefix != BOOTSTRAP:
                    raise store.Refused('fixed mailbox source bootstrap prefix required')
                trailing, ancillary = reader._piece(selector, 1, owner._pending)
                if trailing or ancillary:
                    raise store.Refused('complete mailbox source bootstrap EOF required')
                received_eof = True
            owner._adopt()
            owner.check()
            guard(cut, None)
        except BaseException as error:
            failures.append(error)
        finally:
            if channel is not None:
                directions = (socket.SHUT_WR,) if received_eof else (socket.SHUT_WR, socket.SHUT_RD)
                for direction in directions:
                    try:
                        channel.shutdown(direction)
                    except BaseException as error:
                        failures.append(error)
                try:
                    channel.detach()
                except BaseException as error:
                    failures.append(error)
            # Failed adoption drains while signals are still blocked.
            if failures:
                try:
                    owner.finish()
                except BaseException as error:
                    failures.append(error)
            if saved is not None:
                try:
                    signal.pthread_sigmask(signal.SIG_SETMASK, saved)
                except BaseException as error:
                    failures.append(error)
        if not failures:
            try:
                guard(cut, None)
            except BaseException as error:
                failures.append(error)
        if failures:
            if not owner._finished:
                try:
                    owner.finish()
                except BaseException as error:
                    failures.append(error)
            _raise_cleanup(failures)
        return owner

    def _adopt(self):
        """Private transfer from this factory's actual three-FD ledger only."""
        pending = self._pending
        pins = [control._pin(pending[0], os.O_RDONLY),
                control._pin(pending[1], os.O_WRONLY)]
        # Rust's bounded writer is already closed. Receipt changes no material
        # bytes; only this adopted reader's shared status becomes nonblocking.
        held = os.fstat(pending[2])
        if (not stat.S_ISFIFO(held.st_mode) or held.st_uid != os.geteuid()
                or fcntl.fcntl(pending[2], fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY
                or os.get_inheritable(pending[2])):
            raise store.Refused('private read-only mailbox header pipe required')
        os.set_blocking(pending[2], False)
        pins.append(control._pin(pending[2], os.O_RDONLY))
        if len({pin[:2] for pin in pins}) != 3:
            raise store.Refused('known mailbox source pipe identity alias refused')
        # Darwin opposite pipe ends can have different pins. Only the actual
        # original Node constructor can establish independent directional pairs.
        typed = object.__new__(control.FixedDataControl)
        for name, value in (('_fds', []), ('_pins', tuple(pins[:2])),
                            ('_lock', threading.RLock()), ('_stopped', False),
                            ('_close_errors', []), ('_started', self._started)):
            object.__setattr__(typed, name, value)
        object.__setattr__(self, '_control', typed)  # Retain before transfer.
        object.__setattr__(typed, '_fds', list(pending[:2]))
        pending[0] = pending[1] = -1
        object.__setattr__(self, '_header', pending[2])
        pending[2] = -1
        object.__setattr__(self, '_header_pin', pins[2])
        pending.clear()

    @property
    def startup_started(self):
        """Original local origin before receipt; DATA, never a renewed cut."""
        return self._started

    @property
    def control(self):
        self.check()
        return self._control

    @property
    def deadline(self):
        """Original anchored local cut, DATA rather than current permission."""
        return self._deadline

    @property
    def preparation_data(self):
        """Retained immutable labels, including after close; never an owner."""
        return self._offer

    def _guard(self, cut=None):
        self.check()
        guard(self._deadline if cut is None else min(cut, self._deadline), None)

    def announce_clock(self):
        """Once send the fixed preface before any source preparation receive."""
        from harness_mailbox_source_channel import _announce_clock
        _announce_clock(self)

    def receive_preparation(self):
        """Once receive bounded source DATA on this actual original control."""
        from harness_mailbox_source_channel import _receive_preparation
        return _receive_preparation(self)

    def receive_system_preparation(self):
        """Once receive system preparation on the original control."""
        from harness_mailbox_source_channel import _receive_preparation
        from harness_mailbox_source_wire import parse_system_preparation
        return _receive_preparation(self, decode=parse_system_preparation)

    def check_preparation(self):
        self._guard()
        if self._offer is None:
            raise store.Refused('complete original mailbox source preparation required')
        self._guard()

    def announce_readiness(self):
        """Once publish actual unused source-call labels on original write pipe."""
        from harness_mailbox_source_channel import _announce_readiness
        _announce_readiness(self)

    def receive_dispatch(self):
        """Once receive matched publication DATA, or None on original EOF.

        No supplied bytes/channel/cut or Node permission. Caller must preserve
        actual fresh Node/source/key binding before any production use.
        """
        from harness_mailbox_source_channel import _receive_dispatch
        return _receive_dispatch(self)

    @property
    def dispatch_data(self):
        """Retained immutable labels after successful receive, including close."""
        return self._dispatch

    def check_dispatch(self):
        """Current actual source/unused call plus matched receive; no Node grant."""
        from harness_mailbox_source_channel import _check_dispatch
        _check_dispatch(self)

    def prepare_credential(self, capsule, *, profile, work, body, certificate, request):
        """Once match actual sources, then read this original header under its cut."""
        from harness_mailbox_source_credential import _prepare
        return _prepare(self, capsule, profile=profile, work=work, body=body,
                        certificate=certificate, request=request)

    def prepare_publication(self, reply):
        """Once derive publication from this actual completed call and reply owner.

        No supplied body/facts/usage/channel/cut. Publish while original inputs
        remain live, then join all consumers before finish and source exit.
        """
        from harness_mailbox_source_publication import _prepare
        return _prepare(self, reply)

    def start_parent_watch(self):
        """Once watch original parent EOF/extra/cut after actual matched dispatch."""
        from harness_mailbox_source_parent import _start
        return _start(self)

    def retained_parent_watch(self):
        """Alias actual complete watcher, including after join; never a grant."""
        from harness_mailbox_source_parent import _alias
        with self._lock:
            state = self._parent_state
            return _alias(self, state) if state is not None and state._complete else None

    def finish_parent_watch(self):
        """Stop admission and join the actual reader, even after failed start."""
        from harness_mailbox_source_parent import _finish
        _finish(self)

    def retained_publication(self):
        """Alias actual completed preparation, including after cleanup; no grant."""
        from harness_mailbox_source_publication import _alias
        with self._lock:
            state = self._publication_state
            return _alias(self, state) if state is not None and state._complete else None

    def retained_credential(self):
        """Alias actual complete state only, including after later cleanup."""
        from harness_mailbox_source_credential import _alias
        with self._lock:
            state = self._credential_state
            return _alias(self, state) if state is not None and state._complete else None

    def retained_source_call(self):
        """Alias only actual completed source-call preparation; DATA grants none."""
        from harness_mailbox_source_transport import _alias
        with self._lock:
            state = self._source_call_state
            return _alias(self, state) if state is not None and state._complete else None

    def check(self):
        with self._lock:
            if (self._stopped or self._finished or self._errors or self._pending
                    or self._header < 0 or self._control is None):
                raise store.Refused('live original mailbox source startup required')
            self._control.check()
            if control._pin(self._header, os.O_RDONLY) != self._header_pin:
                raise store.Refused('original anonymous mailbox header reader required')

    def close(self):
        """Stop admission/writes, retaining every still-borrowed read FD."""
        with self._lock:
            object.__setattr__(self, '_stopped', True)
            self._cancel.set()
            if self._finished:
                _raise_cleanup(self._errors)
                return
            if not (self._active is not None and self._active[1]):
                failures = []
                for owner in (self._publication_state, self._control):
                    if owner is not None:
                        try:
                            owner.close()
                        except BaseException as error:
                            failures.append(error)
                _raise_cleanup(failures)

    def finish(self):
        """Only at the fixed caller's exclusive joined cleanup boundary."""
        with self._finish_lock:
            with self._lock:
                if self._finished:
                    _raise_cleanup(self._errors)
                    return
                object.__setattr__(self, '_stopped', True)
                self._cancel.set()
                parent = self._parent_state
                if (self._active is not None or self._native_active is not None
                        or parent is not None and not parent._reader.closed):
                    failures = []
                    if self._native_pending is not None:
                        failures.append(self._native_pending)
                    if parent is not None and not parent._reader.closed:
                        failures.append(parent._reader.pending)
                    try:
                        self.close()
                    except BaseException as error:
                        failures.append(error)
                    raise MailboxSourceCleanupPending(self, failures)
                state = self._credential_state
                source = self._stdin_state
                publication = self._publication_state
            # Never hold root -> header-state locks: independent current checks
            # hold header-state -> root. Serialize complete cleanup separately.
            if publication is not None:
                try:
                    publication.close()
                except BaseException as error:
                    self._errors.append(error)
            if source is not None:
                try:
                    source.close()
                except BaseException as error:
                    self._errors.append(error)
            if state is not None:
                try:
                    state.close()
                except BaseException as error:
                    self._errors.append(error)
            with self._lock:
                object.__setattr__(self, '_finished', True)
                descriptors = [fd for fd in self._pending if fd >= 0]
                self._pending.clear()
                if self._header >= 0:
                    descriptors.append(self._header)
                    object.__setattr__(self, '_header', -1)
                self._errors.extend(_drain(descriptors))
                if self._control is not None:
                    try:
                        self._control.finish()
                    except BaseException as error:
                        self._errors.append(error)
                _raise_cleanup(self._errors)

    def __repr__(self):
        return '<MailboxSourceStartup private original pipes; header redacted>'
