"""Original mailbox Call's readonly source leases; no source-use grant."""
import array
import os
import selectors
import socket
import threading
import time

from harness_guest_input_capsule import _PrivateOwner, encode_capsule, source_pin
from harness_mailbox_producer_call import MailboxProducerCall
from harness_mailbox_producer_inputs import _MailboxProducerPending
from harness_mailbox_producer_inputs import _position, _closing
import harness_private_store as store
import harness_system_input_wire as system_wire


class MailboxInputExportPending(_MailboxProducerPending):
    """Actual source sender still borrows its bridge and all original file scopes."""


def _sources(call, state):
    staged, profile = call._staged, state.provider
    certificate = () if state.system else (staged._certificate.fd,)
    return (staged._work.fd, staged._body.fd, *certificate, profile.fd,
            profile.directory.fd, profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)


def _pins(call, state, descriptors):
    pin = system_wire.source_pin if state.system else source_pin
    pins = tuple(pin(fd, role, state.provider.root.device)
                 for role, fd in enumerate(descriptors))
    staged = call._staged
    certificate = () if state.system else (staged._certificate,)
    for role, owner in enumerate((staged._body, *certificate, state.provider), start=1):
        if pins[role][:2] + pins[role][4:] != owner.stamp:
            raise store.Refused('same original held mailbox source version required')
    return pins


class MailboxInputExport(_PrivateOwner):
    """Root-retained actual local lease send, not a receipt or Node grant.

    No caller channel, descriptors, role list, cut or capsule constructor. The
    receiver independently owns received leases and its later consumer cleanup.
    Keep actual original root/Call owners through every sender/consumer join.
    """
    __slots__ = ('_call', '_lock', '_channel', '_identity', '_descriptors', '_pins',
                 '_active', '_published', '_closed', '_finished', '_close_error')

    def __init__(self):
        raise TypeError('actual original mailbox Call source export required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('mailbox input export cannot be extended')

    def _state(self):
        state = self._call._state()
        if self._call._input_export is not self:
            raise store.Refused('same actual original mailbox source export required')
        return state

    def _current(self, state):
        self._call.check_preparation()
        with self._lock:
            channel = self._channel
            if (self._closed or not self._call._published or channel is None
                    or channel is not self._call._source_slot._bridge
                    or os.get_inheritable(channel.fileno()) or os.get_blocking(channel.fileno())
                    or channel.getblocking()):
                raise store.Refused('current original mailbox source export required')
            held = os.fstat(channel.fileno())
            if self._identity != (held.st_dev, held.st_ino):
                raise store.Refused('same actual original mailbox source bridge required')
        if self._descriptors is not None and _sources(self._call, state) != self._descriptors:
            raise store.Refused('same original mailbox source descriptors required')

    @property
    def published(self):
        """Completed local frame write DATA only, never receipt/use/unused proof."""
        with self._lock:
            return self._published

    def close(self):
        with _closing(self._call._staged._producer) as closed_by_root:
            if closed_by_root:
                return
            with self._lock:
                object.__setattr__(self, '_closed', True)
                if self._active:
                    raise MailboxInputExportPending(self)
                if not self._finished:
                    errors = []
                    if self._channel is not None:
                        # End each direction separately, without closing the borrowed
                        # descriptor. Root startup still owns its actual native close.
                        for how in (socket.SHUT_WR, socket.SHUT_RD):
                            try:
                                self._channel.shutdown(how)
                            except OSError:
                                pass  # Already ended/not connected, no native FD close.
                            except BaseException as error:
                                errors.append(error)
                    if errors:
                        object.__setattr__(self, '_close_error', errors[0] if len(errors) == 1 else
                                           BaseExceptionGroup('mailbox source bridge stop failures', errors))
                    object.__setattr__(self, '_finished', True)
                if self._close_error is not None:
                    raise self._close_error

    def __repr__(self):
        return '<MailboxInputExport original readonly leases; no source use permit>'


def _export(call):
    if type(call) is not MailboxProducerCall:
        raise store.Refused('actual original mailbox Call required')
    state = call._state()
    startup = state.startup()  # Actual root stays strong through all native source I/O.
    owner = object.__new__(MailboxInputExport)
    for name, value in (('_call', call), ('_lock', threading.RLock()), ('_channel', None),
                        ('_identity', None), ('_descriptors', None), ('_pins', None),
                        ('_active', False), ('_published', False), ('_closed', False),
                        ('_finished', False), ('_close_error', None)):
        object.__setattr__(owner, name, value)
    claimed, initial = False, None
    try:
        with state.lock, call._lock:
            if call._input_export is not None:
                raise store.Refused('original mailbox source export already claimed')
            claimed = True
            object.__setattr__(call, '_input_export', owner)
            object.__setattr__(owner, '_active', True)  # Before guards, pin capture or I/O.
        # Retain only the canonical original root bridge before validation, so
        # early refusal can wake its peer without trusting a changed Call field.
        slots = startup._root._slots
        index = _position(state, call._staged._producer)
        object.__setattr__(owner, '_channel', slots[index]._bridge if index < len(slots) else None)
        call.check_preparation()
        if not call._published:
            raise store.Refused('actual original Call publication required before source export')
        channel = owner._channel
        held = os.fstat(channel.fileno())
        object.__setattr__(owner, '_channel', channel)
        object.__setattr__(owner, '_identity', (held.st_dev, held.st_ino))
        owner._current(state)
        descriptors = _sources(call, state)
        object.__setattr__(owner, '_descriptors', descriptors)
        pins = _pins(call, state, descriptors)
        object.__setattr__(owner, '_pins', pins)
        encode = system_wire.encode_capsule if state.system else encode_capsule
        data = memoryview(encode(call.data.scope_id, call.data.sequence, pins))
        rights_pending = True
        with selectors.DefaultSelector() as selector:
            selector.register(channel, selectors.EVENT_WRITE)
            while data:
                owner._current(state)
                if _pins(call, state, descriptors) != pins:
                    raise store.Refused('original mailbox source pins changed')
                if not selector.select(min(.05, max(0, call._deadline - time.monotonic()))):
                    continue
                owner._current(state)
                try:
                    if rights_pending:
                        count = channel.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                                        array.array('i', descriptors))])
                    else:
                        count = channel.send(data)
                except (BlockingIOError, InterruptedError):
                    continue
                if count <= 0:
                    raise store.Refused('original mailbox source bridge closed')
                rights_pending = False  # Never resend rights after any successful byte.
                data = data[count:]
        owner._current(state)
        if _pins(call, state, descriptors) != pins or state.startup() is not startup:
            raise store.Refused('same current original mailbox source export required')
        with state.lock:
            owner._current(state)
            with owner._lock:
                if owner._closed:
                    raise store.Refused('closed original mailbox source exporter')
                object.__setattr__(owner, '_published', True)
        return owner
    except BaseException as error:
        if not claimed:
            raise
        initial = error
        call._remember_failure(state, error)
        raise
    finally:
        if claimed:
            with owner._lock:
                object.__setattr__(owner, '_active', False)
            if initial is not None:
                call._failed_cleanup(state, initial)
