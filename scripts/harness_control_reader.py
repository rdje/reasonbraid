"""Sole control reader/borrow and joined cleanup; no Node or call authority."""
import socket
import threading
import time

import harness_private_store as store


def _raw_types():
    # The wire module imports worker-control constants. Resolve only after its
    # original channel factory has initialized, never through a startup cycle.
    import harness_raw_read_attempt as raw
    return raw


def only_expected(error, kind):
    """An expected cut/cancel cannot hide an additional actual native failure."""
    expected = getattr(_raw_types(), kind)
    if isinstance(error, BaseExceptionGroup):
        return all(only_expected(child, kind) for child in error.exceptions)
    return type(error) is expected and error.__cause__ is None and error.__context__ is None


class ReaderCleanupPending(RuntimeError):
    """Retain actual reader/thread/borrow/helper until cleanup is consumed."""
    def __init__(self, reader):
        super().__init__('original control reader cleanup remains owned')
        self.reader = reader

    @property
    def errors(self):
        return tuple(self.reader.errors)

    def finish_cleanup(self):
        self.reader.close()


class _Stopped:
    def __init__(self, stop, cancel):
        self.stop, self.cancel = stop, cancel

    def is_set(self):
        return self.stop.is_set() or self.cancel is not None and self.cancel.is_set()


class ControlReader:
    """Duplicate raw read custody before threads; typed pipes stay direct.

    The original channel remains its publisher's object. A writer may close it;
    its reader's duplicated descriptor stays held through the actual join and
    helper wait. This class receives raw bytes only through the fixed isolator.
    """
    def __init__(self, channel):
        from harness_worker_control import prepare_channel
        prepare_channel(channel)
        self.channel = channel
        self.borrow = (_raw_types().RawReadBorrow(channel)
                       if type(channel) is socket.socket else None)
        self.thread = None
        self.stop = None
        self.pending_read = None
        self.errors = []
        self.closed = False
        self._close_failure = None
        self._start_known_failed = False
        self._joined = False
        self._join_waiting_start = False
        self.finish_channel_later = False
        self.pending = ReaderCleanupPending(self)
        self._finish_lock = threading.Lock()

    def remember(self, error):
        if error is self.pending:
            return
        if isinstance(error, _raw_types().RawReadCleanupPending):
            for cause in error.errors:
                self.remember(cause)
            return
        if not any(prior is error for prior in self.errors):
            self.errors.append(error)

    def fileno(self):
        return self.borrow.fd if self.borrow is not None else self.channel.fileno()

    def start(self, target, *, name, stop):
        self.stop = stop
        try:
            self.thread = threading.Thread(target=target, name=name)
        except BaseException as initial:
            self._start_known_failed = True  # Constructor never starts a thread.
            self.remember(initial)
            self.close()
            self.raise_errors()
        try:
            self.thread.start()
        except BaseException as initial:
            self.remember(initial)
            stop.set()
            # A fresh standard Thread's RuntimeError before native identity is
            # a failed start. Interruptions/unknown starts retain join custody.
            self._start_known_failed = type(initial) is RuntimeError and self.thread.ident is None
            try:
                self.close()
            except ReaderCleanupPending:
                raise self.pending from initial
            self.raise_errors()
        return self.thread

    def receive(self, minimum, maximum, *, deadline, stop=None, cancel=None):
        if self.closed:
            raise store.Refused('closed original control reader')
        signal = _Stopped(stop, cancel) if stop is not None else cancel
        try:
            if self.borrow is None:
                return self.channel.recv(maximum)  # Exact typed FIFO control only.
            result = self.borrow.read(minimum, maximum, deadline=deadline, cancel=signal)
            return result.data
        except _raw_types().RawReadCleanupPending as pending:
            self.pending_read = pending
            self.remember(pending)
            raise
        except (BlockingIOError, InterruptedError):
            raise
        except BaseException as error:
            if not (only_expected(error, 'RawReadCancelled') or only_expected(error, 'RawReadExpired')):
                self.remember(error)
            raise

    def close(self):
        if self.closed:
            return
        if not self._finish_lock.acquire(blocking=False):
            raise self.pending
        try:
            if self.stop is not None:
                self.stop.set()
            if self.thread is not None and not self._start_known_failed and not self._joined:
                if self._join_waiting_start and self.thread.ident is None:
                    raise self.pending  # Unknown start; do not repeat a failed join.
                try:
                    self.thread.join()
                    if self.thread.is_alive():
                        raise store.Refused('original control reader join unconfirmed')
                    self._joined = True
                except BaseException as error:
                    self._join_waiting_start = self.thread.ident is None
                    self.remember(error)
                    raise self.pending from error
            if self.pending_read is not None:
                try:
                    self.pending_read.finish_cleanup()
                except BaseException as error:
                    self.remember(self.pending_read)
                    self.remember(error)
                    raise self.pending from error
                self.remember(self.pending_read)
                self.pending_read = None
            if self._close_failure is not None:
                raise self.pending from self._close_failure  # No native close retry.
            if self.borrow is not None:
                try:
                    self.borrow.close()
                except BaseException as error:
                    self._close_failure = error
                    self.remember(error)
                    raise self.pending from error
            if self.finish_channel_later:
                self.finish_channel_later = False  # Claim before native close.
                from harness_worker_control import finish_channel
                try:
                    finish_channel(self.channel)
                except BaseException as error:
                    self._close_failure = error
                    self.remember(error)
                    raise self.pending from error
            self.closed = True
        finally:
            self._finish_lock.release()

    def raise_errors(self):
        if len(self.errors) == 1:
            raise self.errors[0]
        if self.errors:
            raise BaseExceptionGroup('original control reader failures', list(self.errors)) from None


def finish_flow(watcher, channel, cause):
    """Preserve simultaneous causes and never finish a read end under a thread."""
    from harness_worker_control import finish_channel
    errors = []
    ready = watcher is None
    if watcher is not None:
        try:
            watcher.close()
        except BaseException as error:
            errors.append(error)
        ready = watcher.reader_closed
        if not ready:
            watcher._reader.finish_channel_later = True
    pending = pending_readers(cause)
    for owner in pending:
        if not owner.reader.closed:
            owner.reader.finish_channel_later = True
        try:
            owner.finish_cleanup()
        except BaseException as error:
            errors.append(error)
        ready = ready and owner.reader.closed
    if ready:
        try:
            finish_channel(channel)
        except BaseException as error:
            errors.append(error)
    if errors:
        if cause is not None and not any(error is cause for error in errors):
            errors.insert(0, cause)
        if len(errors) == 1:
            raise errors[0]
        raise BaseExceptionGroup('control flow and reader cleanup failures', errors) from None


def pending_readers(error, seen=None):
    seen = set() if seen is None else seen
    if error is None or id(error) in seen:
        return []
    seen.add(id(error))
    if isinstance(error, ReaderCleanupPending):
        return [error]
    values = error.exceptions if isinstance(error, BaseExceptionGroup) else ()
    result = []
    for child in (*values, error.__cause__, error.__context__):
        result.extend(pending_readers(child, seen))
    return result


def finish_before_exit(error):
    """Keep fixed-main custody through transient join/helper cleanup failures.

    Retry cleanup only. Unknown wait/start ownership remains held, never a
    success/unused/refund label or a detached reaper. An operator may have to
    resolve a permanently unavailable OS primitive; no hard bound is claimed.
    """
    for pending in pending_readers(error):
        while not pending.reader.closed:
            try:
                pending.finish_cleanup()
            except BaseException as failure:
                pending.reader.remember(failure)
                try:
                    time.sleep(.05)
                except BaseException as interrupted:
                    pending.reader.remember(interrupted)
