"""Original guest request FIFO owner; bytes are untrusted and grant no spend.

This owner starts no thread. The trusted caller retains the original session
and joins its own broker thread; close waits for this owner's read I/O to stop.
"""
import os
import threading

import harness_inference_broker as broker
import harness_private_store as store
from harness_runtime_profile import _preparation_guard


class _Cancellation:
    def __init__(self, owner):
        self._owner = owner

    def is_set(self):
        owner = self._owner
        if owner._closed.is_set() or owner._session._closed:
            return True
        cancelled = bool(owner._cancel())
        return cancelled or owner._closed.is_set() or owner._session._closed


class GuestInferenceChannel:
    """One original noncopyable FIFO reader, not a guest/Node authority proof."""
    __slots__ = ('_lock', '_closed', '_fd', '_close_error', '_reader_thread',
                 '_session', '_profile', '_work', '_deadline', '_cancel',
                 '_maximum', '_cancellation', '_frames')

    def __init__(self, session, max_request_bytes):
        if hasattr(self, '_lock'):
            raise TypeError('guest inference channel cannot be reinitialized')
        self._lock = threading.RLock()
        self._closed = threading.Event()
        self._fd, self._close_error, self._reader_thread, self._frames = -1, None, None, 0
        from harness_guest_session import GuestSession
        try:
            if (type(session) is not GuestSession or type(max_request_bytes) is not int
                    or not 0 < max_request_bytes <= store.MAX_BYTES):
                raise store.Refused('original session and finite request bound required')
            with session._inference_lock:
                if session._closed or session._used or session._inference_claimed:
                    raise store.Refused('one untouched original inference channel required')
                session._inference_claimed = True
                self._session, self._profile, self._work = session, session._profile, session._work
                self._deadline, self._cancel = session._deadline, session._cancel
                self._maximum = max_request_bytes
                self._cancellation = _Cancellation(self)
                self._guard()
                session.check()
                self._fd = os.dup(session._fifos['inference.out'])
                os.set_inheritable(self._fd, False)
                os.set_blocking(self._fd, False)
                self._check_source()
                session._inference_channel = self
        except BaseException:
            self.close()
            raise

    def _guard(self):
        _preparation_guard(self._deadline, self._cancellation.is_set)

    def _check_source(self):
        with self._session._inference_lock:
            if (self._session._closed or self._closed.is_set() or self._fd < 0
                    or self._session._profile is not self._profile
                    or self._session._work is not self._work
                    or self._session._deadline != self._deadline
                    or self._session._cancel is not self._cancel):
                raise store.Refused('original guest request source unavailable')
            self._session.check_inference_inputs()
            held = os.fstat(self._fd)
            original = os.fstat(self._session._fifos['inference.out'])
            if (held.st_dev, held.st_ino) != (original.st_dev, original.st_ino):
                raise store.Refused('original guest FIFO descriptor changed')

    @property
    def frames_read(self):
        """Observed frame count only, never provider calls/usage or permission."""
        with self._lock:
            return self._frames

    def read_request(self):
        """Read one RBINF1 frame under the inherited cut; failure poisons it.

        Successive reads serialize. The caller validates bytes and enforces
        fresh original per-call Node admission before any producer dispatch.
        """
        with self._lock:
            if self._reader_thread is not None:
                self._closed.set()
                raise store.Refused('one original guest read scope required')
            self._reader_thread = threading.get_ident()
            try:
                self._guard()
                self._check_source()
                data = broker.read_frame(self._fd, self._maximum, self._deadline, self._cancellation)
                self._guard()
                self._check_source()
                self._guard()
                self._frames += 1
                return data
            except (ValueError, TypeError, OSError):
                self._closed.set()
                raise store.Refused('original guest inference request refused') from None
            except BaseException:
                self._closed.set()
                raise
            finally:
                self._reader_thread = None
                if self._closed.is_set():
                    self._close_fd()

    def _close_fd(self):
        if self._close_error is not None:
            raise store.Refused('guest FIFO descriptor cleanup unconfirmed') from None
        if self._fd >= 0:
            fd, self._fd = self._fd, -1  # never retry an ambiguously closed FD
            try:
                os.close(fd)
            except BaseException as error:
                self._close_error = error
                raise

    def close(self):
        self._closed.set()
        if self._reader_thread == threading.get_ident():
            return  # keep descriptor live until this read scope unwinds
        with self._lock:
            self._close_fd()

    def __enter__(self):
        try:
            with self._lock:
                self._guard()
                self._check_source()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self, *args):
        self.close()

    def __copy__(self):
        raise TypeError('guest inference channel cannot be copied')

    def __deepcopy__(self, memo):
        raise TypeError('guest inference channel cannot be copied')

    def __reduce_ex__(self, protocol):
        raise TypeError('guest inference channel cannot be serialized')

    def __init_subclass__(cls, **kwargs):
        raise TypeError('guest inference channel cannot be extended')

    def __repr__(self):
        return '<GuestInferenceChannel private original FIFO owner>'
