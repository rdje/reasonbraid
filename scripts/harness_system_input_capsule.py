"""Actual seven-source adoption, not Node/source-origin or producer permission."""
import os
import selectors
import socket
import threading
import time

import harness_private_store as store
from harness_provider_credentials import guard
from harness_startup_rights import _StartupRightsReader, _startup, _drain, _raise_cleanup
from harness_system_input_wire import ROLES, parse_capsule, source_pin
from harness_worker_control import MAX_FRAME_BYTES, prepare_channel


class _SystemOwner:
    __slots__ = ()

    def __setattr__(self, name, value):
        raise AttributeError('system source owner is read-only')

    def __delattr__(self, name):
        raise AttributeError('system source owner is read-only')

    def __copy__(self):
        raise TypeError('system source owner cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('system source owner cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('system source owner cannot be serialized')


class OpenedSystemInputCapsule(_SystemOwner):
    """Own seven received leases until the actual consumer finishes.

    There is no CA or key-file descriptor. Labels remain DATA after closure.
    The fixed caller must separately establish the original bridge and Node grant.
    """
    __slots__ = ('_fds', '_scope', '_sequence', '_pins', '_lock')

    def __init__(self):
        raise TypeError('receive original system source handles instead')

    @property
    def scope_id(self):
        return self._scope

    @property
    def sequence(self):
        return self._sequence

    def check(self):
        with self._lock:
            if not self._fds:
                raise store.Refused('closed system source leases')
            root = os.stat(store.ROOT, follow_symlinks=False)
            if self._pins[6] != (root.st_dev, root.st_ino, root.st_mode, root.st_uid):
                raise store.Refused('current repository root source required')
            actual = tuple(source_pin(fd, role, root.st_dev) for role, fd in enumerate(self._fds))
            if actual != self._pins:
                raise store.Refused('original system source pins changed')

    def match_inputs(self, *, profile, work, body, request, offer):
        """Compare actual opened inputs; return no execution or spending grant."""
        from harness_system_input_match import match_inputs
        return match_inputs(self, profile=profile, work=work, body=body, request=request, offer=offer)

    def close(self):
        with self._lock:
            descriptors = self._fds
            object.__setattr__(self, '_fds', ())
        _raise_cleanup(_drain(descriptors))

    def __enter__(self):
        try:
            self.check()
            return self
        except BaseException as error:
            try:
                self.close()
            except BaseException as cleanup:
                raise BaseExceptionGroup('system input check and cleanup failed', [error, cleanup]) from None
            raise

    def __exit__(self, kind, error, traceback):
        try:
            self.close()
        except BaseException as cleanup:
            if error is not None:
                raise BaseExceptionGroup('system input use and cleanup failed', [error, cleanup]) from None
            raise

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system input owner cannot be extended')

    def __repr__(self):
        return '<OpenedSystemInputCapsule private source leases>'


class SystemInputReceiver(_StartupRightsReader, _SystemOwner):
    """One quiescent receive on a borrowed dedicated bridge, before threads.

    The shared native reader claims all actual imports before interpreting
    ancillary labels. Socket shape authenticates neither its creator nor peer.
    Keep the original bridge and capsule through the actual consumer's cleanup.
    """
    _rights_capacity = len(ROLES)
    __slots__ = ('_channel', '_cut', '_attempted', '_identity',
                 '_response_capsule', '_adopted_capsule', '_response_attempted', '_response_lock')

    def __init__(self, channel, *, deadline):
        if hasattr(self, '_channel'):
            raise TypeError('system receiver cannot be reinitialized')
        _startup()
        guard(deadline, None)
        if type(channel) is not socket.socket:
            raise store.Refused('dedicated system rights socket required')
        prepare_channel(channel)
        metadata = os.fstat(channel.fileno())
        for name, value in (('_channel', channel), ('_cut', min(deadline, time.monotonic() + 5)),
                            ('_attempted', False), ('_identity', (metadata.st_dev, metadata.st_ino)),
                            ('_response_capsule', None), ('_adopted_capsule', None),
                            ('_response_attempted', False), ('_response_lock', threading.Lock())):
            object.__setattr__(self, name, value)

    def receive(self):
        """Adopt once and request both shutdowns; the caller owns physical close."""
        return self._receive(False)

    def receive_for_response(self):
        """Adopt once and retain only the original bridge's write direction."""
        return self._receive(True)

    def _receive(self, keep_response):
        if self._attempted:
            raise store.Refused('system input receive already attempted')
        object.__setattr__(self, '_attempted', True)
        owned = []
        capsule = None
        try:
            _startup()
            guard(self._cut, None)
            if (os.get_inheritable(self._channel.fileno())
                    or os.get_blocking(self._channel.fileno())):
                raise store.Refused('private nonblocking system bridge required')
            with selectors.DefaultSelector() as selector:
                selector.register(self._channel, selectors.EVENT_READ)
                first, _ = self._piece(selector, 1, owned)
                if not first or len(owned) != len(ROLES):
                    raise store.Refused('seven system rights at first byte required')
                length = int.from_bytes(first + self._read(selector, 3, owned), 'big')
                if not 0 < length <= MAX_FRAME_BYTES:
                    raise store.Refused('bounded system input frame required')
                scope, sequence, pins = parse_capsule(self._read(selector, length, owned))
            capsule = object.__new__(OpenedSystemInputCapsule)
            for name, value in (('_fds', tuple(owned)), ('_scope', scope), ('_sequence', sequence),
                                ('_pins', pins), ('_lock', threading.RLock())):
                object.__setattr__(capsule, name, value)
            capsule.check()
            guard(self._cut, None)
            if keep_response:
                self._channel.shutdown(socket.SHUT_RD)
                object.__setattr__(self, '_response_capsule', capsule)
            else:
                self._shutdown()
            object.__setattr__(self, '_adopted_capsule', capsule)
            return capsule
        except BaseException as error:
            object.__setattr__(self, '_adopted_capsule', None)
            object.__setattr__(self, '_response_capsule', None)
            if capsule is not None:
                object.__setattr__(capsule, '_fds', ())
            failures = _drain(owned)
            try:
                self._shutdown()
            except BaseException as shutdown_error:
                failures.append(shutdown_error)
            if failures:
                raise BaseExceptionGroup('system adoption and cleanup failures', [error, *failures]) from None
            raise

    def _shutdown(self):
        failures = []
        for direction in (socket.SHUT_WR, socket.SHUT_RD):
            try:
                self._channel.shutdown(direction)
            except OSError:
                pass
            except BaseException as error:
                failures.append(error)
        _raise_cleanup(failures)

    def __init_subclass__(cls, **kwargs):
        raise TypeError('system input receiver cannot be extended')

    def __repr__(self):
        return '<SystemInputReceiver private startup bridge>'
