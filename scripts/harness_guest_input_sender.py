"""One guarded export of an original call's opened sources; no producer grant."""
import array
import os
import selectors
import socket
import time

from harness_guest_broker_call import GuestBrokerCall
from harness_guest_input_capsule import _PrivateOwner, encode_capsule, source_pin
import harness_private_store as store
from harness_provider_credentials import guard
from harness_worker_control import prepare_channel


def _identity(channel):
    metadata = os.fstat(channel.fileno())
    return metadata.st_dev, metadata.st_ino


def _sources(call):
    profile = call._inputs._profile
    staged = call._staged
    return (staged._work.fd, staged._body.fd, call._certificate.fd, profile.fd,
            profile.directory.fd, profile.credential_directory.fd,
            profile.attempts.fd, profile.root.fd)


def _pins(call, descriptors):
    profile = call._inputs._profile
    pins = tuple(source_pin(fd, role, profile.root.device)
                 for role, fd in enumerate(descriptors))
    # Never recapture a changed file as a new accepted version, including the
    # window between a source check and fstat. Compare each original held stamp.
    for role, owner in ((1, call._staged._body), (2, call._certificate), (3, profile)):
        pin = pins[role]
        if pin[:2]+pin[4:] != owner.stamp:
            raise store.Refused('original held source version required')
    return pins


class GuestInputSender(_PrivateOwner):
    """Borrow exact Call and dedicated bridge; retain both through publication.

    The trusted caller keeps Call/inputs through actual consumer cleanup. Export
    duplicates source leases only, never turn, parent-control or child authority.
    Anonymous socket shape alone authenticates no original Node-created bridge.
    """
    __slots__ = ('_call', '_channel', '_identity', '_attempted', '_cut', '_closed')

    def __init__(self, call, channel):
        if hasattr(self, '_call'):
            raise TypeError('input sender cannot be reinitialized')
        if type(call) is not GuestBrokerCall or type(channel) is not socket.socket:
            raise store.Refused('original call and dedicated source bridge required')
        call.check_preparation()
        if call._source_slot is not None and channel is not call._source_slot._bridge:
            raise store.Refused('original serial Call source bridge required')
        identity = _identity(channel)
        control = call._inputs._control_channel
        if (type(control) is socket.socket and control.fileno() >= 0
                and (channel.fileno() == control.fileno() or identity == _identity(control))):
            raise store.Refused('source bridge must differ from parent control')
        prepare_channel(channel)
        for name, value in (('_call', call), ('_channel', channel), ('_identity', identity),
                            ('_attempted', False), ('_cut', None), ('_closed', False)):
            object.__setattr__(self, name, value)

    def _local_check(self):
        """Under original Call/Inputs locks; never enter the guest Session lock."""
        call = self._call
        inputs = call._inputs
        guard(self._cut, call._cancel)
        if (self._closed or call._closed or inputs._closed
                or call._source_slot is not None and self._channel is not call._source_slot._bridge
                or _identity(self._channel) != self._identity
                or os.get_inheritable(self._channel.fileno())
                or os.get_blocking(self._channel.fileno()) or self._channel.getblocking()):
            raise store.Refused('current original source export required')
        inputs._profile.check()
        inputs._certificate.check()
        call._staged.check()
        if (call._staged._profile is not inputs._profile
                or call._certificate.work is not call._staged._work
                or call._certificate.expected != inputs._certificate.expected):
            raise store.Refused('original call source association required')
        call._certificate.check()
        guard(self._cut, call._cancel)

    def publish(self):
        """Claim the original call's sole export before checks or any bytes.

        SCM_RIGHTS accompanies only the first successful byte write. A failed or
        partial send poisons this bridge and never releases original resources.
        """
        call = self._call
        try:
            with call._lock:
                prior = self._attempted or call._input_export_attempted
                object.__setattr__(self, '_attempted', True)
                object.__setattr__(call, '_input_export_attempted', True)
                if prior or self._closed or call._closed:
                    raise store.Refused('one original source export required')
                object.__setattr__(self, '_cut', min(call._inputs._deadline,
                                                    time.monotonic()+5))
                # Check guest state before the outer resource lock, not within
                # it. Independent session closure can then be detected again
                # after publication without a nested Session/Inputs lock order.
                call.check_preparation()
                with call._inputs._lock:
                    self._local_check()
                    descriptors = _sources(call)
                    pins = _pins(call, descriptors)
                    data = encode_capsule(call._inputs.offer.guest.scope_id,
                                          call._sequence, pins)
                    rights_pending = True
                    with selectors.DefaultSelector() as selector:
                        selector.register(self._channel, selectors.EVENT_WRITE)
                        while data:
                            self._local_check()
                            if _pins(call, descriptors) != pins:
                                raise store.Refused('original export pins changed')
                            remaining = self._cut-time.monotonic()
                            if not selector.select(min(max(remaining, 0), 0.05)):
                                continue
                            self._local_check()
                            try:
                                if rights_pending:
                                    count = self._channel.sendmsg([data], [(
                                        socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                        array.array('i', descriptors))])
                                else:
                                    count = self._channel.send(data)
                            except (BlockingIOError, InterruptedError):
                                continue
                            if count <= 0:
                                raise store.Refused('source bridge closed')
                            rights_pending = False
                            data = data[count:]
                    self._local_check()
                    if _pins(call, descriptors) != pins:
                        raise store.Refused('original export pins changed')
                call.check_preparation()
                guard(self._cut, call._cancel)
                object.__setattr__(call, '_input_export_published', True)
        except BaseException:
            self.close()
            raise

    def close(self):
        # Shutdown wakes a blocked peer without closing its borrowed descriptor
        # or the Call/Inputs. No peer receipt or cleanup fact follows.
        object.__setattr__(self, '_closed', True)
        try:
            self._channel.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass

    def __init_subclass__(cls, **kwargs):
        raise TypeError('input sender cannot be extended')

    def __repr__(self):
        return '<GuestInputSender private original source export>'
