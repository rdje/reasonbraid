"""One original system call export on its claimed startup bridge; no grant."""
import array
import os
import selectors
import socket
import time

import harness_private_store as store
from harness_provider_credentials import guard
from harness_system_broker_call import SystemBrokerCall
from harness_system_broker_inputs import _cleanup_error
from harness_system_input_capsule import _SystemOwner
from harness_system_input_wire import encode_capsule, source_pin


def _identity(channel):
    value = os.fstat(channel.fileno())
    return value.st_dev, value.st_ino


def _sources(call):
    profile, staged = call._inputs._profile, call._staged
    return (staged._work.fd, staged._body.fd, profile.fd, profile.directory.fd,
            profile.credential_directory.fd, profile.attempts.fd, profile.root.fd)


def _pins(call, descriptors):
    profile = call._inputs._profile
    pins = tuple(source_pin(fd, role, profile.root.device) for role, fd in enumerate(descriptors))
    for role, owner in ((1, call._staged._body), (2, profile)):
        pin = pins[role]
        if pin[:2] + pin[4:] != owner.stamp:
            raise store.Refused('original held system source version required')
    return pins


class SystemInputSender(_SystemOwner):
    """Borrow the actual call and its own original claimed source slot.

    No replacement bridge/FD/path/scope/sequence/deadline is accepted. The caller
    retains Call/Inputs/startup through actual consumer/VM cleanup and joins.
    This host-local binding and socket shape authenticate no original Node.
    """
    __slots__ = ('_call', '_slot', '_channel', '_identity', '_attempted', '_cut', '_closed')

    def __init__(self, call):
        if hasattr(self, '_call'):
            raise TypeError('system input sender cannot be reinitialized')
        if type(call) is not SystemBrokerCall:
            raise store.Refused('actual original system Call required')
        call.check_preparation()
        slot = call._source_slot
        channel = slot.bridge
        identity = _identity(channel)
        for name, value in (('_call', call), ('_slot', slot), ('_channel', channel),
                            ('_identity', identity), ('_attempted', False),
                            ('_cut', None), ('_closed', False)):
            object.__setattr__(self, name, value)

    def _local_check(self):
        """Under original Call/Inputs locks; never enter the Session lock."""
        call, slot = self._call, self._slot
        inputs = call._inputs
        guard(self._cut, call._cancel)
        if (self._closed or call._closed or inputs._closed
                or call._source_slot is not slot or slot._closed
                or self._channel is not slot._bridge
                or _identity(self._channel) != self._identity
                or os.get_inheritable(self._channel.fileno())
                or os.get_blocking(self._channel.fileno()) or self._channel.getblocking()
                or call._reply_reader is not slot._reply):
            raise store.Refused('current original system source export required')
        inputs._serial_startup._require_claimed_slot(slot, call._sequence)
        slot._reply.check()
        inputs._profile.check()
        call._staged.check()
        if call._staged._profile is not inputs._profile:
            raise store.Refused('original system source profile association required')
        guard(self._cut, call._cancel)

    def publish(self):
        """Consume the actual Call's export once before checks or any I/O.

        Only the first successful byte carries rights. Failure poisons the
        borrowed bridge; it closes neither original sources nor any Node loan.
        """
        call = self._call
        try:
            with call._lock:
                prior = self._attempted or call._input_export_attempted
                object.__setattr__(self, '_attempted', True)
                object.__setattr__(call, '_input_export_attempted', True)
                if prior or self._closed or call._closed:
                    raise store.Refused('one original system source export required')
                object.__setattr__(self, '_cut', min(call._inputs._deadline, time.monotonic()+5))
                call.check_preparation()  # Session state before the outer provider lock.
                with call._inputs._lock:
                    self._local_check()
                    descriptors = _sources(call)
                    pins = _pins(call, descriptors)
                    data = encode_capsule(call._inputs.offer.guest.scope_id, call._sequence, pins)
                    pending = True
                    with selectors.DefaultSelector() as selector:
                        selector.register(self._channel, selectors.EVENT_WRITE)
                        while data:
                            self._local_check()
                            if _pins(call, descriptors) != pins:
                                raise store.Refused('original system export pins changed')
                            if not selector.select(min(max(0, self._cut-time.monotonic()), .05)):
                                continue
                            self._local_check()
                            try:
                                if pending:
                                    count = self._channel.sendmsg([data], [(
                                        socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                        array.array('i', descriptors))])
                                else:
                                    count = self._channel.send(data)
                            except (BlockingIOError, InterruptedError):
                                continue
                            if count <= 0:
                                raise store.Refused('system source bridge closed')
                            pending = False
                            data = data[count:]
                    self._local_check()
                    if _pins(call, descriptors) != pins:
                        raise store.Refused('original system export pins changed')
                call.check_preparation()
                guard(self._cut, call._cancel)
                object.__setattr__(call, '_input_export_published', True)
        except BaseException as error:
            _cleanup_error(error, self.close, 'system publication and bridge shutdown failed')
            raise

    def close(self):
        """Poison only this borrowed bridge; physical close belongs to startup."""
        if self._closed:
            return
        object.__setattr__(self, '_closed', True)
        try:
            self._channel.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system input sender cannot be extended')

    def __repr__(self):
        return '<SystemInputSender private original source export>'
