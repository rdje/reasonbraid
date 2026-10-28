"""Fixed startup pipe-control owner for fixed source and managed worker mains.

Only quiescent slot0 adoption uses recvmsg. Active I/O uses the two owned pipes.
Shape/labels authenticate no launcher, Node, dispatch or settlement authority.
"""
import fcntl
import os
import selectors
import signal
import socket
import stat
import threading
import time

from harness_guest_input_capsule import _PrivateOwner
from harness_startup_rights import _StartupRightsReader, _startup, _drain, _raise_cleanup
import harness_private_store as store
from harness_worker_control import MAX_FRAME_BYTES, prepare_channel
from harness_provider_credentials import guard

BOOTSTRAP = b'RB-CONTROL-PIPES-1\n'
_claimed = False
_claim_lock = threading.Lock()


def _pin(fd, access):
    held = os.fstat(fd)
    if (not stat.S_ISFIFO(held.st_mode) or held.st_uid != os.geteuid()
            or fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE != access
            or os.get_inheritable(fd) or os.get_blocking(fd)):
        raise store.Refused('original nonblocking private directional pipe required')
    return held.st_dev, held.st_ino, held.st_mode, held.st_uid


class _BootstrapReader(_StartupRightsReader):
    __slots__ = ('_channel', '_cut')
    _rights_capacity = 2

    def __init__(self, channel, cut):
        self._channel, self._cut = channel, cut


class FixedDataControl(_PrivateOwner):
    """Own exact received pipes, never close a read FD while its reader lives.

    close() stops new I/O and closes the write direction once, delivering EOF.
    The owning worker joins its sole watcher before finish() drains the held
    read end. finish() requires that exclusive cleanup boundary; this library
    cannot prove another host-Python actor has ended its descriptor borrow.
    """
    __slots__ = ('_fds', '_pins', '_lock', '_stopped', '_close_errors', '_started')

    def __init__(self):
        raise TypeError('fixed startup control factory required')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('fixed data control cannot be extended')

    @classmethod
    def from_stdio(cls):
        """Attempt slot0 once, before any runtime/watcher/exec or other FD actor.

        Receive two actual Node pipe ends in fixed read/write order with one
        literal prefix and EOF. Every actual import is owned before labels are
        interpreted. Retire both socket directions, retaining physical stdin.
        """
        started = time.monotonic()
        global _claimed
        with _claim_lock:
            if _claimed:
                raise store.Refused('fixed control bootstrap already attempted')
            _claimed = True
        _startup()
        owner = object.__new__(cls)
        for name, value in (('_fds', []), ('_pins', None), ('_lock', threading.RLock()),
                            ('_stopped', False), ('_close_errors', []), ('_started', started)):
            object.__setattr__(owner, name, value)
        channel = saved = None
        cut = started+5
        received_eof = False
        failures = []
        try:
            saved = signal.pthread_sigmask(signal.SIG_BLOCK,
                signal.valid_signals()-{signal.SIGKILL, signal.SIGSTOP})
            channel = socket.socket(fileno=0)  # Borrow only; detach on every path.
            prepare_channel(channel)
            reader = _BootstrapReader(channel, cut)
            with selectors.DefaultSelector() as selector:
                selector.register(channel, selectors.EVENT_READ)
                first, _ = reader._piece(selector, 1, owner._fds)
                if not first or len(owner._fds) != 2:
                    raise store.Refused('exact control pipes on first bootstrap byte required')
                prefix = first+reader._read(selector, len(BOOTSTRAP)-1, owner._fds)
                if prefix != BOOTSTRAP:
                    raise store.Refused('fixed control bootstrap prefix required')
                trailing, ancillary = reader._piece(selector, 1, owner._fds)
                if trailing or ancillary:
                    raise store.Refused('complete control bootstrap EOF required')
                received_eof = True
            pins = tuple(_pin(fd, access) for fd, access in
                         zip(owner._fds, (os.O_RDONLY, os.O_WRONLY), strict=True))
            if pins[0][:2] == pins[1][:2]:
                raise store.Refused('known control pipe identity alias refused')
            # Different local pins do not prove independent pipes on Darwin.
            # Original Node's private paired constructor supplies that binding.
            object.__setattr__(owner, '_pins', pins)
            owner.check()
            guard(cut, None)
        except BaseException as error:
            failures.append(error)
        finally:
            if channel is not None:
                # Clean EOF already ends reads. Darwin rejects SHUT_RD there;
                # SHUT_RDWR can fail while writes stay open. Require SHUT_WR.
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
            try:
                owner.finish()
            except BaseException as error:
                failures.append(error)
            _raise_cleanup(failures)
        return owner

    @property
    def startup_started(self):
        """Original local origin before bootstrap waiting; data, never a permit."""
        return self._started

    def check(self):
        with self._lock:
            if self._stopped or self._close_errors or len(self._fds) != 2:
                raise store.Refused('live original data-control owner required')
            actual = tuple(_pin(fd, access) for fd, access in
                           zip(self._fds, (os.O_RDONLY, os.O_WRONLY), strict=True))
            if actual != self._pins:
                raise store.Refused('original data-control pipe identities required')

    def fileno(self):
        """Borrow the still-held read end for the owning reader's selector."""
        with self._lock:
            if not self._fds or self._fds[0] < 0:
                raise store.Refused('held data-control reader required')
            return self._fds[0]

    def write_fileno(self):
        """Original publisher borrows readiness until its send/close completes."""
        with self._lock:
            self.check()
            return self._fds[1]

    def recv(self, count):
        if type(count) is not int or not 0 < count <= MAX_FRAME_BYTES+5:
            raise store.Refused('bounded control read required')
        with self._lock:
            self.check()
            return os.read(self._fds[0], count)

    def send(self, data):
        if type(data) is bytes:
            size = len(data)
        elif (type(data) is memoryview and data.ndim == 1 and data.itemsize == 1
              and data.c_contiguous):
            size = data.nbytes
        else:
            raise store.Refused('byte-oriented control write required')
        if not 0 < size <= MAX_FRAME_BYTES+4:
            raise store.Refused('bounded control write required')
        with self._lock:
            self.check()
            return os.write(self._fds[1], data)

    def close(self):
        """Stop I/O; claim write close once, retaining read custody until join."""
        with self._lock:
            object.__setattr__(self, '_stopped', True)
            if len(self._fds) == 2 and self._fds[1] >= 0:
                fd, self._fds[1] = self._fds[1], -1
                self._close_errors.extend(_drain((fd,)))
            _raise_cleanup(self._close_errors)

    def finish(self):
        """Only after all reader/selector borrows end; claim/drain every owner."""
        with self._lock:
            object.__setattr__(self, '_stopped', True)
            descriptors = tuple(fd for fd in self._fds if fd >= 0)
            self._fds.clear()  # Claim all before any close or callback/error.
            self._close_errors.extend(_drain(descriptors))
            _raise_cleanup(self._close_errors)

    def __repr__(self):
        return '<FixedDataControl private original pipe owner>'
