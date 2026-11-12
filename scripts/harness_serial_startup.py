"""Unselected fixed serial startup owners; no Node or admission authority.

Only this no-argument, quiescent slot0 factory imports descriptors. All active
control/reply reads use the exact existing pipe owners. The trusted fixed caller
retains this root until every consumer and the sole control reader have ended.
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
from harness_guest_reply_pipe import GuestReplyReader, _pin as reply_pin
import harness_private_store as store
from harness_provider_credentials import guard
from harness_startup_rights import _StartupRightsReader, _startup, _drain, _raise_cleanup
from harness_worker_control import IDENTIFIER, prepare_channel

BOOTSTRAP = b'RB-SERIAL-PIPES-1\n'
MAX_SLOTS = 8


class _Reader(_StartupRightsReader):
    __slots__ = ('_channel', '_cut')
    _rights_capacity = 2+2*MAX_SLOTS

    def __init__(self, channel, cut):
        self._channel, self._cut = channel, cut


def _bridge_metadata(fd):
    held = os.fstat(fd)
    if (not stat.S_ISSOCK(held.st_mode) or held.st_uid != os.geteuid()
            or os.get_inheritable(fd) or os.get_blocking(fd)):
        raise store.Refused('original nonblocking serial source socket required')
    return held.st_dev, held.st_ino, held.st_mode, held.st_uid


def _bridge_shape(channel):
    if (channel.family != socket.AF_UNIX or channel.type != socket.SOCK_STREAM
            or channel.getsockname() not in ('', b'')):
        raise store.Refused('anonymous serial source stream required')


def _bridge_pin(fd):
    """Quiescent bootstrap only, before adoption and under its blocked mask."""
    pin = _bridge_metadata(fd)
    borrowed = socket.socket(fileno=fd)
    try:
        _bridge_shape(borrowed)
    finally:
        borrowed.detach()
    return pin


def _held_bridge_pin(channel):
    """Inspect the retained native owner; never create an alias that can close it."""
    if type(channel) is not socket.socket:
        raise store.Refused('actual original serial source socket required')
    pin = _bridge_metadata(channel.fileno())
    _bridge_shape(channel)
    return pin


class SerialSourceSlot(_PrivateOwner):
    """Root-retained, once-claimed per-call endpoints, borrowed by one consumer.

    A claim allocates no work and establishes no predecessor completion. The
    later original controller/parent supplies ordering and fresh admission.
    """
    __slots__ = ('_bridge', '_pin', '_reply', '_sequence', '_lock', '_closed', '_errors')

    def __init__(self):
        raise TypeError('actual fixed serial startup required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('serial source slot cannot be extended')

    @property
    def sequence(self):
        return self._sequence

    @property
    def bridge(self):
        self.check()
        return self._bridge

    @property
    def reply_reader(self):
        self.check()
        return self._reply

    def check(self):
        with self._lock:
            if (self._closed or self._errors or self._bridge is None
                    or _held_bridge_pin(self._bridge) != self._pin
                    or self._bridge.getblocking()):
                raise store.Refused('live original serial slot required')
            self._reply.check()

    def finish(self):
        """After all slot borrows end; claim every close and retain failures."""
        with self._lock:
            if self._closed:
                _raise_cleanup(self._errors)
                return
            object.__setattr__(self, '_closed', True)
            bridge = self._bridge
            if bridge is not None:
                try:
                    fd = bridge.detach()  # No socket destructor can retry close.
                except BaseException as error:
                    self._errors.append(error)
                else:
                    object.__setattr__(self, '_bridge', None)
                    self._errors.extend(_drain((fd,)))
            if self._reply is not None:
                if self._reply._close_error is not None:
                    self._errors.append(self._reply._close_error)
                else:
                    try:
                        self._reply.close()
                    except BaseException as error:
                        self._errors.append(error)
            _raise_cleanup(self._errors)

    def __repr__(self):
        return '<SerialSourceSlot private original endpoints>'


class SerialStartup(_PrivateOwner):
    """Own all imports and typed endpoints until explicit joined cleanup.

    close() stops claims/control writes, retaining every read/slot descriptor.
    finish() requires all consumer/selector borrows and the control reader to
    have ended. Python-local types and metadata authenticate no original Node.
    """
    __slots__ = ('_pending', '_control', '_slots', '_claimed', '_lock', '_stopped',
                 '_finished', '_errors', '_started', '_preparation_attempted', '_parent_attempted',
                 '_task_input_attempted', '_task_input_binding')

    def __init__(self):
        raise TypeError('fixed serial startup factory required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('serial startup cannot be extended')

    @classmethod
    def from_stdio(cls):
        started = time.monotonic()  # Original origin, before any bootstrap wait.
        with control._claim_lock:
            if control._claimed:
                raise store.Refused('fixed control bootstrap already attempted')
            control._claimed = True  # Shared with the existing one-call factory.
        _startup()
        owner = object.__new__(cls)
        for name, value in (('_pending', []), ('_control', None), ('_slots', []),
                            ('_claimed', []), ('_lock', threading.RLock()),
                            ('_stopped', False), ('_finished', False),
                            ('_errors', []), ('_started', started),
                            ('_preparation_attempted', False), ('_parent_attempted', False),
                            ('_task_input_attempted', False), ('_task_input_binding', None)):
            object.__setattr__(owner, name, value)
        channel = saved = None
        received_eof = False
        cut, failures = started+5, []
        try:
            saved = signal.pthread_sigmask(signal.SIG_BLOCK,
                signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP})
            channel = socket.socket(fileno=0)  # Physical stdin stays borrowed.
            prepare_channel(channel)
            reader = _Reader(channel, cut)
            with selectors.DefaultSelector() as selector:
                selector.register(channel, selectors.EVENT_READ)
                first, _ = reader._piece(selector, 1, owner._pending)
                first_count = len(owner._pending)
                if not first or not 4 <= first_count <= 2+2*MAX_SLOTS:
                    raise store.Refused('serial rights on first byte required')
                if first+reader._read(selector, len(BOOTSTRAP)-1, owner._pending) != BOOTSTRAP:
                    raise store.Refused('fixed serial bootstrap prefix required')
                capacity = reader._read(selector, 1, owner._pending)[0]
                if not 1 <= capacity <= MAX_SLOTS or first_count != 2+2*capacity:
                    raise store.Refused('exact bounded serial pool required')
                trailing, ancillary = reader._piece(selector, 1, owner._pending)
                if trailing or ancillary or len(owner._pending) != first_count:
                    raise store.Refused('complete serial bootstrap EOF required')
                received_eof = True
            owner._adopt()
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
            # Keep signals blocked through failed adoption's complete drain.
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
        """Private transfer from this factory's actual import ledger only."""
        pending = self._pending
        pins = [control._pin(pending[0], os.O_RDONLY),
                control._pin(pending[1], os.O_WRONLY)]
        for index in range(2, len(pending), 2):
            pins.append(_bridge_pin(pending[index]))
            pins.append(control._pin(pending[index+1], os.O_RDONLY))
        original = os.fstat(0)
        identities = [(original.st_dev, original.st_ino), *(pin[:2] for pin in pins)]
        if len(identities) != len(set(identities)):
            raise store.Refused('known serial endpoint identity alias refused')
        # Different pins alone do not establish paired/independent origin,
        # particularly for Darwin pipe ends. Original Node owns that binding.
        typed = object.__new__(control.FixedDataControl)
        for name, value in (('_fds', []), ('_pins', tuple(pins[:2])),
                            ('_lock', threading.RLock()), ('_stopped', False),
                            ('_close_errors', []), ('_started', self._started)):
            object.__setattr__(typed, name, value)
        object.__setattr__(self, '_control', typed)
        object.__setattr__(typed, '_fds', list(pending[:2]))
        pending[0] = pending[1] = -1
        typed.check()
        for index in range(2, len(pending), 2):
            slot = object.__new__(SerialSourceSlot)
            for name, value in (('_bridge', None), ('_pin', pins[index]),
                                ('_reply', None), ('_sequence', index//2),
                                ('_lock', threading.RLock()), ('_closed', False), ('_errors', [])):
                object.__setattr__(slot, name, value)
            self._slots.append(slot)  # Retain provisional owner before transfer.
            reply = object.__new__(GuestReplyReader)
            for name, value in (('_fd', -1), ('_pin', reply_pin(pending[index+1])),
                                ('_lock', threading.RLock()), ('_close_error', None),
                                ('_receipt_attempted', False)):
                object.__setattr__(reply, name, value)
            object.__setattr__(slot, '_reply', reply)
            object.__setattr__(reply, '_fd', pending[index+1])
            pending[index+1] = -1
            bridge = socket.socket(fileno=pending[index])
            object.__setattr__(slot, '_bridge', bridge)
            pending[index] = -1
            bridge.setblocking(False)
            slot.check()
            self._claimed.append(False)
        pending.clear()

    @property
    def control(self):
        return self._control

    @property
    def capacity(self):
        return len(self._slots)

    @property
    def startup_started(self):
        return self._started

    def check(self):
        """Check live root/control custody, without inspecting used slot roles."""
        with self._lock:
            if self._stopped or self._finished or self._errors or self._pending:
                raise store.Refused('live original serial startup required')
            self._control.check()

    def _claim_preparation(self):
        """Private input-factory boundary; failed preparation never retries."""
        with self._lock:
            if self._preparation_attempted:
                raise store.Refused('serial preparation already attempted')
            object.__setattr__(self, '_preparation_attempted', True)
            self.check()
            if self._task_input_attempted:
                raise store.Refused('task startup requires its fixed task preparation')
            return self._control

    def _claim_task_input(self):
        """Exclusive startup read before any parent/preparation or slot borrow."""
        with self._lock:
            if self._task_input_attempted:
                raise store.Refused('original task input already attempted')
            object.__setattr__(self, '_task_input_attempted', True)
            self.check()
            if self._preparation_attempted or self._parent_attempted or any(self._claimed):
                raise store.Refused('task input before parent/preparation/Calls required')
            return self._control

    @property
    def _task_input(self):
        return None if self._task_input_binding is None else self._task_input_binding[1]

    @property
    def _task_input_scope(self):
        return None if self._task_input_binding is None else self._task_input_binding[0]

    def _complete_task_input(self, scope_id, data):
        with self._lock:
            self.check()
            if (not self._task_input_attempted or self._task_input is not None
                    or self._preparation_attempted or self._parent_attempted
                    or type(scope_id) is not str or not IDENTIFIER.fullmatch(scope_id)
                    or type(data) is not bytes or not 1 <= len(data) <= 32768):
                raise store.Refused('original complete task startup input required')
            object.__setattr__(self, '_task_input_binding', (scope_id,data))

    def _claim_task_preparation(self):
        """Borrow only this startup's completed data to the fixed task factory."""
        with self._lock:
            if self._preparation_attempted:
                raise store.Refused('serial preparation already attempted')
            object.__setattr__(self, '_preparation_attempted', True)
            self.check()
            if not self._task_input_attempted or self._task_input is None:
                raise store.Refused('completed original task startup required')
            return self._control, self._task_input

    def _claim_parent(self):
        """Claim the original parent before its reader/thread can exist."""
        with self._lock:
            if self._parent_attempted:
                raise store.Refused('original serial parent already attempted')
            object.__setattr__(self, '_parent_attempted', True)
            self.check()
            if (self._preparation_attempted or any(self._claimed)
                    or self._task_input_attempted and self._task_input is None):
                raise store.Refused('original parent before preparation/Calls required')
            return self._control

    def claim_slot(self, sequence):
        """Once-only resource claim; original parent still enforces order/work."""
        with self._lock:
            if (self._stopped or self._errors or type(sequence) is not int
                    or not 1 <= sequence <= len(self._slots)
                    or self._task_input_attempted and self._task_input is None):
                raise store.Refused('unused original serial slot required')
            index = sequence-1
            if self._claimed[index]:
                raise store.Refused('original serial slot already claimed')
            self._control.check()
            slot = self._slots[index]
            slot.check()  # A failed check retains the original unissued owner.
            self._claimed[index] = True
            return slot

    def _require_claimed_slot(self, slot, sequence):
        """Actual association only; a consumed socket need not remain writable."""
        with self._lock:
            self.check()
            if (type(slot) is not SerialSourceSlot or type(sequence) is not int
                    or not 1 <= sequence <= len(self._slots)
                    or self._slots[sequence-1] is not slot or not self._claimed[sequence-1]
                    or slot.sequence != sequence):
                raise store.Refused('original claimed serial slot required')

    def close(self):
        with self._lock:
            object.__setattr__(self, '_stopped', True)
            if self._control is not None:
                self._control.close()

    def finish(self):
        """Exclusive joined boundary only; no live FD census, no close retry."""
        with self._lock:
            object.__setattr__(self, '_stopped', True)
            if not self._finished:
                object.__setattr__(self, '_finished', True)
                pending = tuple(fd for fd in self._pending if fd >= 0)
                self._pending.clear()
                self._errors.extend(_drain(pending))
                for slot in self._slots:
                    try:
                        slot.finish()
                    except BaseException as error:
                        self._errors.append(error)
                if self._control is not None:
                    try:
                        self._control.finish()
                    except BaseException as error:
                        self._errors.append(error)
            _raise_cleanup(self._errors)

    def __repr__(self):
        return '<SerialStartup private original pipe and slot owners>'
