"""Startup-only source leases; no source-origin, dispatch or cleanup authority.

The future fixed launcher supplies a dedicated anonymous bridge. This library
alone authenticates neither that launcher nor its peer. Source comparison and
original Node admission remain separate prerequisites.
"""
import array
from contextlib import contextmanager
import errno
import fcntl
import json
import os
import selectors
import signal
import socket
import sys
import threading
import time
import warnings

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_credentials import guard
from harness_worker_control import IDENTIFIER, MAX_FRAME_BYTES, prepare_channel

# Protocol order, never caller-selected descriptor roles. No credential file.
ROLES = ('work', 'request', 'certificate', 'profile', 'profile_directory',
         'credential_directory', 'attempts', 'root')
FILE_LIMITS = {1: store.MAX_BYTES, 2: 4096, 3: 4096}
FIELDS = frozenset(('protocol', 'kind', 'scope_id', 'sequence', 'pins'))
INT_BYTES = array.array('i').itemsize


def _startup():
    if (threading.current_thread() is not threading.main_thread()
            or threading.active_count() != 1):
        raise store.Refused('single-threaded source adoption before exec required')


def _parse(payload):
    if type(payload) is not bytes or not 0 < len(payload) <= MAX_FRAME_BYTES:
        raise store.Refused('bounded input capsule required')
    try:
        value = strict_json(payload)
    except ValueError:
        raise store.Refused('private input capsule JSON refused') from None
    if (type(value) is not dict or set(value) != FIELDS
            or type(value['protocol']) is not int or value['protocol'] != 2
            or value['kind'] != 'guest_input_capsule'
            or type(value['scope_id']) is not str
            or not IDENTIFIER.fullmatch(value['scope_id'])
            or type(value['sequence']) is not int or not 1 <= value['sequence'] <= 2**63-1
            or type(value['pins']) is not list or len(value['pins']) != len(ROLES)):
        raise store.Refused('fixed input capsule fields required')
    pins = []
    for role, values in enumerate(value['pins']):
        if (type(values) is not list or len(values) != (7 if role in FILE_LIMITS else 4)
                or any(type(item) is not int for item in values)
                or any(not 0 <= item <= 2**64-1 for item in values[:4])):
            raise store.Refused('bounded source pins required')
        if role in FILE_LIMITS and (not 0 < values[4] <= FILE_LIMITS[role]
                or any(not -2**63 <= item <= 2**63-1 for item in values[5:])):
            raise store.Refused('bounded immutable file pin required')
        pins.append(tuple(values))
    return value['scope_id'], value['sequence'], tuple(pins)


def encode_capsule(scope_id, sequence, pins):
    """Encode bounded data only; this neither exports handles nor proves origin."""
    try:
        payload = json.dumps({'protocol': 2, 'kind': 'guest_input_capsule',
                              'scope_id': scope_id, 'sequence': sequence, 'pins': pins},
                             separators=(',', ':'), allow_nan=False).encode('ascii')
        _parse(payload)
        return len(payload).to_bytes(4, 'big') + payload
    except (ValueError, TypeError, OverflowError):
        raise store.Refused('private input capsule encoding refused') from None


def source_pin(fd, role, device):
    """Read kernel metadata, not a pathname or material bytes; no authority."""
    if type(role) is not int or not 0 <= role < len(ROLES):
        raise store.Refused('fixed source role required')
    directory = role not in FILE_LIMITS
    metadata = store.validate(fd, device, directory=directory, private=role != 7)
    if (fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY
            or os.get_inheritable(fd)):
        raise store.Refused('read-only noninheritable source lease required')
    pin = (metadata.st_dev, metadata.st_ino, metadata.st_mode, metadata.st_uid)
    if not directory:
        if not 0 < metadata.st_size <= FILE_LIMITS[role]:
            raise store.Refused('bounded source file required')
        pin += (metadata.st_size, metadata.st_mtime_ns, metadata.st_ctime_ns)
    return pin


def _drain(descriptors):
    # Claim all integers before any native close. Never retry an ambiguous close.
    failures = []
    for fd in descriptors:
        try:
            os.close(fd)
        except BaseException as error:
            failures.append(error)
    return failures


def _raise_cleanup(failures):
    if len(failures) == 1:
        raise failures[0]
    if failures:
        raise BaseExceptionGroup('input source cleanup failures', failures)


def _descriptor_snapshot(directory):
    """Kernel names from an original held directory; startup quiescence only."""
    _startup()
    result = set()
    for name in os.listdir(directory):
        if not name.isascii() or not name.isdecimal():
            raise store.Refused('kernel descriptor inventory required')
        fd = int(name)
        try:
            fcntl.fcntl(fd, fcntl.F_GETFD)
        except OSError as error:
            if error.errno == errno.EBADF:
                continue  # os.listdir's own transient duplicate has closed.
            raise
        result.add(fd)
    return result


@contextmanager
def _receive_descriptors(owned):
    """Claim the actual native FD delta before interpreting ancillary labels.

    Only the fixed startup phase is supported: one main Python thread, blocked
    signals, before any runtime, watcher, exec or other FD-mutating actor. This
    must never become a concurrent table sweep. Reserve a directory and spare
    before recvmsg; releasing our spare makes post-receive inspection possible
    even if incoming rights fill the table. Unknown reported integers confer no
    ownership. Every auxiliary close is claimed once; failures remain visible.
    """
    directory = spare = before = None
    added, failures = [], []
    try:
        _startup()
        if sys.platform not in ('darwin', 'linux'):
            raise store.Refused('source descriptor inventory host unqualified')
        directory = os.open('/dev/fd', os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
        spare = os.dup(directory)
        before = _descriptor_snapshot(directory)
        yield added
    except BaseException as error:
        failures.append(error)
    finally:
        if before is not None:
            closing, spare = spare, None
            try:
                os.close(closing)
            except BaseException as error:
                failures.append(error)
            try:
                added.extend(sorted(_descriptor_snapshot(directory)-before))
                owned.extend(added)  # Claim every actual import before any mark.
                for fd in added:
                    try:
                        os.set_inheritable(fd, False)
                    except BaseException as error:
                        failures.append(error)
            except BaseException as error:
                failures.append(error)
        closing = tuple(fd for fd in (spare, directory) if fd is not None)
        spare = directory = None
        failures.extend(_drain(closing))
        _raise_cleanup(failures)


class _PrivateOwner:
    __slots__ = ()

    def __setattr__(self, name, value):
        raise AttributeError('private source owner is read-only')

    def __delattr__(self, name):
        raise AttributeError('private source owner is read-only')

    def __copy__(self):
        raise TypeError('private source owner cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('private source owner cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('private source owner cannot be serialized')


class OpenedInputCapsule(_PrivateOwner):
    """Own eight received source leases, outer to later producer cleanup.

    Labels remain inspectable after close; they are not spending or cleanup facts.
    The trusted caller explicitly closes this owner after its consumer finishes.
    """
    __slots__ = ('_fds', '_scope', '_sequence', '_pins', '_lock')

    def __init__(self):
        raise TypeError('receive original source handles instead')

    @property
    def scope_id(self):
        return self._scope

    @property
    def sequence(self):
        return self._sequence

    def check(self):
        with self._lock:
            if not self._fds:
                raise store.Refused('closed input source leases')
            # Root identity is checked as well as the same-volume requirement.
            root = os.stat(store.ROOT, follow_symlinks=False)
            root_pin = (root.st_dev, root.st_ino, root.st_mode, root.st_uid)
            if self._pins[7] != root_pin:
                raise store.Refused('current repository root source required')
            actual = tuple(source_pin(fd, role, root.st_dev)
                           for role, fd in enumerate(self._fds))
            if actual != self._pins:
                raise store.Refused('original source pins changed')

    def match_inputs(self, *, profile, work, body, certificate, request, offer):
        """Compare actual protected inputs; return no admission/dispatch permit."""
        from harness_guest_input_match import match_inputs
        return match_inputs(self, profile=profile, work=work, body=body,
                            certificate=certificate, request=request, offer=offer)

    def close(self):
        with self._lock:
            descriptors = self._fds
            object.__setattr__(self, '_fds', ())
        _raise_cleanup(_drain(descriptors))

    def __enter__(self):
        try:
            self.check()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self, *args):
        self.close()

    def __init_subclass__(cls, **kwargs):
        raise TypeError('input source owner cannot be extended')

    def __repr__(self):
        return '<OpenedInputCapsule private source leases>'


class GuestInputReceiver(_PrivateOwner):
    """One receive attempt on a borrowed dedicated bridge, before other threads.

    Legacy receive shuts down both directions. Explicit response adoption shuts
    only the read direction after success; every failure shuts down both. The
    caller retains physical close, including detaching borrowed stdio wrappers.
    Socket shape authenticates neither creator nor peer.
    """
    __slots__ = ('_channel', '_cut', '_attempted', '_response_capsule',
                 '_identity', '_response_attempted', '_adopted_capsule')

    def __init__(self, channel, *, deadline):
        if hasattr(self, '_channel'):
            raise TypeError('input receiver cannot be reinitialized')
        _startup()
        guard(deadline, None)
        prepare_channel(channel)
        object.__setattr__(self, '_channel', channel)
        object.__setattr__(self, '_cut', min(deadline, time.monotonic()+5))
        object.__setattr__(self, '_attempted', False)
        object.__setattr__(self, '_response_capsule', None)
        object.__setattr__(self, '_adopted_capsule', None)
        held = os.fstat(channel.fileno())
        object.__setattr__(self, '_identity', (held.st_dev,held.st_ino))
        object.__setattr__(self, '_response_attempted', False)

    def prepare_response(self, session, result, *, pipe=None):
        """Freeze one original protected response before input cleanup."""
        from harness_guest_source_response import _prepare_response
        return _prepare_response(self,session,result,pipe=pipe)

    def _wait(self, selector):
        while True:
            guard(self._cut, None)
            if selector.select(min(self._cut-time.monotonic(), 0.05)):
                guard(self._cut, None)
                return

    def _piece(self, selector, count, owned):
        while True:
            self._wait(selector)
            # No thread/exec or async Python signal handler may intervene between
            # recvmsg and tracking/marking all delivered descriptors. Restore the
            # original mask even on refusal; outer cleanup already owns the FDs.
            mask = signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP}
            previous = signal.pthread_sigmask(signal.SIG_BLOCK, mask)
            try:
                prior_count = len(owned)
                try:
                    with warnings.catch_warnings(record=True) as notices:
                        warnings.simplefilter('always', RuntimeWarning)
                        with _receive_descriptors(owned) as imported:
                            data, ancillary, flags, _ = self._channel.recvmsg(
                                count, socket.CMSG_SPACE(len(ROLES)*INT_BYTES),
                                getattr(socket, 'MSG_CMSG_CLOEXEC', 0))
                except (BlockingIOError, InterruptedError) as error:
                    if len(owned) != prior_count:
                        raise store.Refused('source imports on incomplete receive') from error
                    continue
                invalid = bool(notices) or flags & ~getattr(socket, 'MSG_CMSG_CLOEXEC', 0)
                reported = []
                for level, kind, control in ancillary:
                    if level == socket.SOL_SOCKET and kind == socket.SCM_RIGHTS:
                        rights = array.array('i')
                        rights.frombytes(control[:len(control)-len(control) % INT_BYTES])
                        reported.extend(rights)
                        invalid = invalid or len(control) % INT_BYTES != 0
                    else:
                        invalid = True
                if len(reported) != len(set(reported)) or set(reported) != set(imported):
                    invalid = True
                if invalid:
                    raise store.Refused('complete source ancillary data required')
                # Numeric table order is ownership evidence, never role order.
                # Only complete reported rights may select protocol positions.
                owned[prior_count:] = reported
                return data, bool(ancillary)
            finally:
                signal.pthread_sigmask(signal.SIG_SETMASK, previous)

    def _read(self, selector, count, owned):
        result = bytearray()
        while len(result) < count:
            # Harvest/mark even forbidden later rights before refusing them.
            data, ancillary = self._piece(selector, count-len(result), owned)
            if ancillary:
                raise store.Refused('source rights belong to first byte only')
            if not data:
                raise store.Refused('incomplete source capsule')
            result.extend(data)
        return bytes(result)

    def receive(self):
        """Adopt sources once, ending both directions of the borrowed bridge."""
        return self._receive(False)

    def receive_for_response(self):
        """Adopt once and retain the original write direction for later reply.

        Exact capsule custody is retained with this receiver. This supplies no
        provider grant, response bytes, sender, usage or original Node proof.
        The caller still closes the capsule and borrowed bridge explicitly.
        """
        return self._receive(True)

    def _receive(self, keep_response):
        if self._attempted:
            raise store.Refused('input capsule receive already attempted')
        object.__setattr__(self, '_attempted', True)
        owned = []
        capsule = None
        try:
            _startup()
            guard(self._cut, None)
            if (os.get_inheritable(self._channel.fileno())
                    or os.get_blocking(self._channel.fileno())):
                raise store.Refused('private nonblocking source bridge required')
            with selectors.DefaultSelector() as selector:
                selector.register(self._channel, selectors.EVENT_READ)
                first, _ = self._piece(selector, 1, owned)
                if not first or len(owned) != len(ROLES):
                    raise store.Refused('exact source rights at first byte required')
                length = int.from_bytes(first+self._read(selector, 3, owned), 'big')
                if not 0 < length <= MAX_FRAME_BYTES:
                    raise store.Refused('bounded input capsule frame required')
                scope, sequence, pins = _parse(self._read(selector, length, owned))
            capsule = object.__new__(OpenedInputCapsule)
            for name, value in (('_fds', tuple(owned)), ('_scope', scope),
                                ('_sequence', sequence), ('_pins', pins),
                                ('_lock', threading.RLock())):
                object.__setattr__(capsule, name, value)
            capsule.check()
            guard(self._cut, None)
            # Final bridge work is still part of adoption. Keep raw ownership
            # until return, so an interrupted shutdown cannot strand the owner.
            if keep_response:
                # A failed/ambiguous half-shutdown is still failed adoption:
                # retain raw rights until this work and return both complete.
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
                raise BaseExceptionGroup('source adoption and cleanup failures',
                                         [error, *failures]) from None
            raise

    def _shutdown(self):
        # Darwin can reject SHUT_RDWR after SHUT_RD while leaving writes open.
        # End each direction explicitly; an interrupted stop still drains both.
        failures = []
        for direction in (socket.SHUT_WR,socket.SHUT_RD):
            try:
                self._channel.shutdown(direction)
            except OSError:
                pass
            except BaseException as error:
                failures.append(error)
        _raise_cleanup(failures)

    def __init_subclass__(cls, **kwargs):
        raise TypeError('input receiver cannot be extended')

    def __repr__(self):
        return '<GuestInputReceiver private startup bridge>'
